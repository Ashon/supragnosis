//! Principle/invariant scenario suite - each test pins one norm from docs/principles.md,
//! docs/proposal-workflow.md, or docs/federation.md against the running system.
//!
//! Two kinds of test live here (the header of each test says which):
//! - **guard**: the norm is implemented; the test locks it against regression.
//! - **characterization**: the norm is deferred (architecture.md Section 14); the test pins the
//!   CURRENT interim behavior so the deferral stays visible, and the eventual fix is forced to
//!   touch (and rewrite) the test. A passing characterization test is a record, not an endorsement.
//!
//! Naming: `<principle-or-invariant>_<claim>` so a failure names the norm it violates.

use std::collections::BTreeMap;
use std::sync::Arc;

use supragnosis_core::{
    evaluated_tier, AssertionStore, Assertions, Entity, EntityAssertion, Hlc, KnowledgeStore,
    Observation, Provenance, SyncMeta, TrustTier, VersionVector,
};
use supragnosis_engine::{
    DefineTypeInput, Engine, EntityInput, ObserveInput, ProposeInput, RelationInput, TypeDefInput,
    TypeTarget, VerdictSurface,
};
use supragnosis_store::InMemoryStore;
use supragnosis_sync::{export_delta, version_vector, SyncNode};

const WS: &str = "ws";

fn engine() -> (Arc<InMemoryStore>, Engine) {
    let store = Arc::new(InMemoryStore::new());
    let engine = Engine::new(store.clone(), "host-a", WS);
    (store, engine)
}

fn observe(engine: &Engine, content: &str, entities: &[&str], relations: Vec<RelationInput>) {
    engine
        .observe(ObserveInput {
            content: content.into(),
            workspace: None,
            source_ref: None,
            confidence: None,
            on_behalf_of: None,
            derived_from: vec![],
            entities: entities
                .iter()
                .map(|n| EntityInput { name: (*n).into(), kind: None, description: None })
                .collect(),
            relations,
        })
        .expect("observe");
}

fn propose_merge(engine: &Engine, targets: &[&str], into: &str, principal: &str) -> String {
    engine
        .propose(ProposeInput {
            workspace: None,
            kind: "entity_merge".into(),
            targets: targets.iter().map(|s| s.to_string()).collect(),
            into: Some(into.into()),
            tier: None,
            rationale: None,
            affected_types: vec![],
            source_ref: None,
            on_behalf_of: Some(principal.into()),
        })
        .expect("propose")
}

/// Two real entities to merge. The referential-integrity check (proposal-workflow.md Section 6)
/// blocks a merge whose targets are not in the local log, so a fixture built on invented ids would
/// exercise that check instead of whatever the test is actually about.
fn mergeable_pair(engine: &Engine) -> (String, String) {
    observe(engine, "x and y", &["Ent X", "Ent Y"], vec![]);
    (Entity::make_id(WS, "Ent X"), Entity::make_id(WS, "Ent Y"))
}

fn review(engine: &Engine, proposal: &str, decision: &str, principal: &str) {
    engine
        .review_proposal(
            None,
            proposal.into(),
            decision.into(),
            None,
            Some(principal.into()),
            VerdictSurface::Console,
        )
        .expect("review");
}

/// The (node-id, edge-triple) shape of a graph - timestamps/provenance stripped, so two engines
/// built at different wall-clock moments compare equal iff they projected the same structure.
fn graph_shape(engine: &Engine) -> (Vec<String>, Vec<(String, String, String)>) {
    let g = engine.graph(Some(WS)).expect("graph");
    let mut nodes: Vec<String> = g.nodes.iter().map(|n| n.id.clone()).collect();
    nodes.sort();
    let mut edges: Vec<(String, String, String)> =
        g.edges.iter().map(|e| (e.from.clone(), e.to.clone(), e.kind.clone())).collect();
    edges.sort();
    (nodes, edges)
}

// --- P23 / I16: merge is the absorbing verdict -------------------------------------------------

/// guard (proposal-workflow.md I16, principles.md P23): once a merge verdict is in the log, no
/// later or concurrent event can retroactively cancel the promotion - a coexisting reject must
/// lose to the absorbing merge, in every arrival order. This node's review refuses a reject on a
/// merged proposal, since it would change nothing, so the reject that follows the merge arrives as
/// another node's verdict would: a row in the log.
#[test]
fn i16_merge_absorbs_over_conflicting_reject_in_any_order() {
    for reviews in [["reject", "merge"], ["merge", "reject"]] {
        let (store, engine) = engine();
        let (x, y) = mergeable_pair(&engine);
        let p = propose_merge(&engine, &[&x, &y], &y, "alice");
        for decision in reviews {
            if decision == "reject" && reviews[0] == "merge" {
                let refused = engine.review_proposal(
                    None,
                    p.clone(),
                    "reject".into(),
                    None,
                    Some("bob".into()),
                    VerdictSurface::Console,
                );
                assert!(refused.is_err(), "a reject on a merged proposal is refused here");
                store.add_observation(replicated_reject(&p)).expect("a reject arrives");
            } else {
                review(&engine, &p, decision, "bob");
            }
        }
        let props = engine.list_proposals(Some(WS)).expect("list");
        assert_eq!(props.len(), 1);
        assert_eq!(
            props[0].state, "merged",
            "merge must absorb a coexisting reject (order {reviews:?})"
        );
        assert_eq!(props[0].verdicts, 2, "both verdicts must stay counted (P3: nothing erased)");
    }
}

/// A reject verdict on `proposal` as another node's review writes it, arriving as a log row.
fn replicated_reject(proposal: &str) -> Observation {
    Observation::with_assertions(
        format!("proposal(reject) {proposal}"),
        Provenance {
            host: "host-b".into(),
            on_behalf_of: Some("bob".into()),
            workspace: WS.into(),
            source_ref: None,
            observed_at: supragnosis_core::now_millis(),
            confidence: None,
            trust_tier: TrustTier::default(),
            sync: None,
        },
        Assertions {
            proposal_events: vec![supragnosis_core::ProposalEventAssertion {
                proposal: proposal.into(),
                event: supragnosis_core::ProposalEventKind::Verdict,
                payload: r#"{"decision":"reject","note":null}"#.into(),
            }],
            ..Default::default()
        },
    )
}

// --- P16 / P6: a contradictory merge cycle -----------------------------------------------------

/// guard (P16 + P6, M3a): two merged proposals folding a<->b into each other are contradictory
/// data. The fold still resolves the cycle deterministically (hop-capped forwarding - P16), but
/// since M3a the cycle is SURFACED as a curation signal (P6 "conflict is information",
/// resolution.md Section 4.2) instead of passing silently - the remedy is a settling proposal.
/// (Formerly a characterization test pinning the silent interim.)
#[test]
fn p6_contradictory_merge_cycle_is_convergent_and_surfaced() {
    let build = |first_into: &str, second_into: &str| {
        let (_store, engine) = engine();
        observe(&engine, "alpha exists", &["alpha"], vec![]);
        observe(&engine, "beta exists", &["beta"], vec![]);
        observe(
            &engine,
            "gamma uses alpha",
            &["gamma"],
            vec![RelationInput {
                from: "gamma".into(),
                kind: "uses".into(),
                to: "alpha".into(),
                description: None,
                valid_from: None,
                valid_to: None,
            }],
        );
        let a = Entity::make_id(WS, "alpha");
        let b = Entity::make_id(WS, "beta");
        let p1 = propose_merge(&engine, &[a.as_str(), b.as_str()], first_into, "alice");
        review(&engine, &p1, "merge", "alice");
        let p2 = propose_merge(&engine, &[a.as_str(), b.as_str()], second_into, "alice");
        review(&engine, &p2, "merge", "alice");
        engine
    };
    let a = Entity::make_id(WS, "alpha");
    let b = Entity::make_id(WS, "beta");

    // Same two contradictory proposals, opened in either order.
    let e1 = build(&b, &a);
    let e2 = build(&a, &b);

    // Reproducible: repeated reads of one engine are identical (P16 reproducibility).
    assert_eq!(graph_shape(&e1), graph_shape(&e1));

    // Convergent across ingest orders (P16): NOTE - if this ever fails, the cycle resolution has
    // become arrival-order dependent, which is a real P16 violation, not a test artifact.
    assert_eq!(graph_shape(&e1), graph_shape(&e2), "cycle resolution must not depend on order");

    // Pin the current resolution shape exactly, so any change to cycle handling surfaces here.
    // Observed today: NO node collapses (all three ids survive - nothing is lost, P3), but the
    // gamma->alpha edge is rewired to beta: the hop-capped forwarding resolves the 2-cycle by
    // iteration parity, not by any principled rule. So the graph shows an edge into an entity no
    // observation ever asserted an edge to - which is why the curation signal asserted at the end
    // of this test is the thing that makes the shape reviewable rather than merely deterministic.
    let (nodes, edges) = graph_shape(&e1);
    let g = Entity::make_id(WS, "gamma");
    assert_eq!(nodes, {
        let mut v = vec![a.clone(), b.clone(), g.clone()];
        v.sort();
        v
    });
    assert_eq!(
        edges,
        vec![(g, b.clone(), "uses".to_string())],
        "the cycle rewires the edge to the parity-chosen side (deterministic, P16); if this \
         became order-dependent, that is a P16 regression"
    );

    // P6 (M3a): the contradiction is surfaced - the cycle members and the proposals that formed it
    // appear in the curation report on both engines, identically (a fold-projection, F5).
    for e in [&e1, &e2] {
        let cur = e.curation(Some(WS)).expect("curation");
        assert_eq!(cur.stats.merge_cycles, 1, "the merge cycle must be surfaced (P6)");
        let cycle = &cur.merge_cycles[0];
        let mut ids: Vec<&str> = cycle.members.iter().map(|m| m.id.as_str()).collect();
        ids.sort();
        let mut expect = vec![a.as_str(), b.as_str()];
        expect.sort();
        assert_eq!(ids, expect);
        assert_eq!(cycle.proposals.len(), 2, "both contradictory proposals are named");
    }
}

// --- P6 / M3a: kind conflicts surface as contested and mediation settles them ------------------

/// An observation asserting `name` is of `kind`, at a fixed transaction time (deterministic HLC
/// via the legacy fallback - no wall clock in the test).
fn kind_obs(name: &str, kind: &str, observed_at: u64) -> Observation {
    Observation::with_assertions(
        format!("{name} kind assertion at {observed_at}"),
        Provenance {
            host: "host-a".into(),
            on_behalf_of: None,
            workspace: WS.into(),
            source_ref: None,
            observed_at,
            confidence: None,
            trust_tier: TrustTier::default(),
            sync: None,
        },
        Assertions {
            entities: vec![EntityAssertion {
                name: name.into(),
                kind: Some(kind.into()),
                description: None,
            }],
            ..Default::default()
        },
    )
}

/// guard (resolution.md Section 4.1): two spellings of one type are one value. `Component` and
/// `component`, or `CodeUnit` and `code_unit`, contest nothing and are listed as no conflict; the
/// policy's winner keeps its spelling. A third value that differs in meaning contests as before,
/// and its competitors are one row per value, not per spelling.
#[test]
fn p6_spellings_of_one_type_do_not_contest() {
    let (store, engine) = engine();
    for (name, kind, at) in [
        ("viewer", "Component", 100),
        ("viewer", "component", 200),
        ("parser", "CodeUnit", 100),
        ("parser", "code_unit", 200),
    ] {
        store.add_observation(kind_obs(name, kind, at)).unwrap();
    }
    engine.reproject(Some(WS)).expect("reproject");
    let g = engine.graph(Some(WS)).expect("graph");
    for (name, shown) in [("viewer", "component"), ("parser", "code_unit")] {
        let n = g.nodes.iter().find(|n| n.name == name).expect("node");
        assert_eq!(n.kind, shown, "the later spelling is the one shown (R2)");
        assert!(!n.contested, "{name}: two spellings contest");
        assert!(n.competitors.is_empty(), "{name}: a spelling is a competitor");
    }
    assert_eq!(engine.curation(Some(WS)).expect("curation").stats.contradictions, 0);

    // A value that differs in meaning still contests, against one row for both spellings.
    store.add_observation(kind_obs("viewer", "Feature", 300)).unwrap();
    engine.reproject(Some(WS)).expect("reproject");
    let g = engine.graph(Some(WS)).expect("graph");
    let n = g.nodes.iter().find(|n| n.name == "viewer").expect("node");
    assert_eq!(n.kind, "Feature");
    assert!(n.contested, "a different type at the same tier must contest (R6)");
    let values: Vec<&str> = n.competitors.iter().map(|c| c.value.as_str()).collect();
    assert_eq!(values.len(), 1, "one competitor per value, not per spelling: {values:?}");
    assert!(values[0].eq_ignore_ascii_case("component"));
}

/// guard (resolution.md Sections 4-6, R5-R8; principles.md P6/P18): a tier-tied kind conflict
/// surfaces as contested (recency alone picked the winner), and a console confirmation - a gated
/// claim_promotion verdict, never an edit - settles it by trust. The losing value stays queryable
/// (R7), and the node's representative tier is the effective tier including the grant.
#[test]
fn p6_kind_conflict_surfaces_contested_and_console_confirm_settles_it() {
    let (store, engine) = engine();
    let o1 = kind_obs("cozo", "Tool", 100);
    let id1 = o1.id.clone();
    let o2 = kind_obs("cozo", "Library", 200);
    let id2 = o2.id.clone();
    store.add_observation(o1).unwrap();
    store.add_observation(o2).unwrap();
    engine.reproject(Some(WS)).expect("reproject");

    let g = engine.graph(Some(WS)).expect("graph");
    let n = g.nodes.iter().find(|n| n.name == "cozo").expect("node");
    assert_eq!(n.kind, "Library", "within a tied tier band, the later HLC wins (R2)");
    assert!(n.contested, "tier-tied distinct values must flag contested (R6)");
    assert_eq!(n.competitors.len(), 1);
    assert_eq!(n.competitors[0].value, "Tool");
    assert_eq!(
        n.kind_source.as_deref(),
        Some(id2.as_str()),
        "the winner's asserting observation is the mediation handle"
    );
    let cur = engine.curation(Some(WS)).expect("curation");
    assert_eq!(
        cur.stats.contradictions, 1,
        "the conflict must appear in the P6 introspection list"
    );
    assert!(cur.contradictions[0].contested);

    // Mediation: confirm "Tool" from the console. Promotion is a gated verdict (P23), and the
    // console surface is what permits human_confirmed (a human's direct act, P18).
    let pid = engine
        .propose(ProposeInput {
            workspace: None,
            kind: "claim_promotion".into(),
            targets: vec![id1.clone()],
            into: None,
            tier: Some("human_confirmed".into()),
            rationale: Some("the human confirms Tool".into()),
            affected_types: vec![],
            source_ref: None,
            on_behalf_of: None,
        })
        .expect("propose");
    engine
        .review_proposal(None, pid, "merge".into(), None, None, VerdictSurface::Console)
        .expect("console verdict");

    let g = engine.graph(Some(WS)).expect("graph after mediation");
    let n = g.nodes.iter().find(|n| n.name == "cozo").expect("node");
    assert_eq!(n.kind, "Tool", "the confirmed side must win by tier (R5)");
    assert!(!n.contested, "trust decided - no longer contested (R6)");
    assert_eq!(
        n.trust_tier,
        TrustTier::HumanConfirmed,
        "the node tier is the effective tier incl. the grant"
    );
    assert_eq!(n.competitors.len(), 1, "the losing value stays queryable (R7)");
    assert_eq!(n.competitors[0].value, "Library");
    let cur = engine.curation(Some(WS)).expect("curation after mediation");
    assert_eq!(cur.stats.contradictions, 1, "resolved-by-trust conflicts stay listed (R7)");
    assert!(!cur.contradictions[0].contested, "but no longer invite mediation");
}

/// guard (resolution.md Section 6, R8): the same promotion merged through the AGENT surface grants
/// at most host_signed - an agent cannot mint a human's direct act (P18). The grant still settles
/// the tie (host_signed beats agent_extracted), but the tier stops below human_confirmed.
#[test]
fn p18_agent_surface_promotion_caps_at_host_signed() {
    let (store, engine) = engine();
    let o1 = kind_obs("cozo", "Tool", 100);
    let id1 = o1.id.clone();
    store.add_observation(o1).unwrap();
    store.add_observation(kind_obs("cozo", "Library", 200)).unwrap();
    engine.reproject(Some(WS)).expect("reproject");

    let pid = engine
        .propose(ProposeInput {
            workspace: None,
            kind: "claim_promotion".into(),
            targets: vec![id1],
            into: None,
            tier: Some("human_confirmed".into()),
            rationale: None,
            affected_types: vec![],
            source_ref: None,
            on_behalf_of: Some("some-agent".into()),
        })
        .expect("propose");
    engine
        .review_proposal(None, pid, "merge".into(), None, None, VerdictSurface::Agent)
        .expect("agent verdict");

    let g = engine.graph(Some(WS)).expect("graph");
    let n = g.nodes.iter().find(|n| n.name == "cozo").expect("node");
    assert_eq!(n.kind, "Tool", "the promoted side still wins the tie");
    assert!(!n.contested);
    assert_eq!(
        n.trust_tier,
        TrustTier::HostSigned,
        "an agent-surface grant must cap at host_signed - never human_confirmed (R8)"
    );
}

/// guard (resolution.md Section 6, proposal-workflow.md 7.1): a gate grant takes the highest
/// ceiling among a promotion's merge verdicts. A person's console merge cast after an agent's
/// raises the promotion - the grant is monotonic in the verdicts, like the decision rule (I16),
/// rather than fixed by whichever verdict represents the proposal.
#[test]
fn p18_a_console_merge_after_an_agent_merge_raises_the_grant() {
    let (store, engine) = engine();
    let o1 = kind_obs("cozo", "Tool", 100);
    let id1 = o1.id.clone();
    store.add_observation(o1).unwrap();
    engine.reproject(Some(WS)).expect("reproject");
    let tier_of = |engine: &Engine| {
        let g = engine.graph(Some(WS)).expect("graph");
        g.nodes.iter().find(|n| n.name == "cozo").expect("node").trust_tier
    };

    let pid = engine
        .propose(ProposeInput {
            workspace: None,
            kind: "claim_promotion".into(),
            targets: vec![id1],
            into: None,
            tier: Some("human_confirmed".into()),
            rationale: None,
            affected_types: vec![],
            source_ref: None,
            on_behalf_of: Some("some-agent".into()),
        })
        .expect("propose");
    engine
        .review_proposal(None, pid.clone(), "merge".into(), None, None, VerdictSurface::Agent)
        .expect("agent verdict");
    assert_eq!(tier_of(&engine), TrustTier::HostSigned, "the agent's merge caps at host_signed");

    engine
        .review_proposal(None, pid, "merge".into(), None, None, VerdictSurface::Console)
        .expect("console verdict");
    assert_eq!(
        tier_of(&engine),
        TrustTier::HumanConfirmed,
        "a person's console merge on the same promotion must raise it, not be outranked by the \
         earlier agent verdict (resolution.md Section 6)"
    );
}

/// guard (resolution.md Section 6, proposal-workflow.md 7.1 (d)): a console verdict of its own -
/// a different note, so a different row from the agent's - cast after the promotion merged still
/// raises the grant. It changes no state; (d) decides what can merge a proposal, not what can
/// confirm it once merged.
#[test]
fn p18_a_console_verdict_of_its_own_after_the_merge_raises_the_grant() {
    let (store, engine) = engine();
    let o1 = kind_obs("cozo", "Tool", 100);
    let id1 = o1.id.clone();
    store.add_observation(o1).unwrap();
    engine.reproject(Some(WS)).expect("reproject");
    let tier_of = |engine: &Engine| {
        let g = engine.graph(Some(WS)).expect("graph");
        g.nodes.iter().find(|n| n.name == "cozo").expect("node").trust_tier
    };
    let pid = engine
        .propose(ProposeInput {
            workspace: None,
            kind: "claim_promotion".into(),
            targets: vec![id1],
            into: None,
            tier: Some("human_confirmed".into()),
            rationale: None,
            affected_types: vec![],
            source_ref: None,
            on_behalf_of: Some("some-agent".into()),
        })
        .expect("propose");
    let review = |note: &str, surface| {
        engine
            .review_proposal(None, pid.clone(), "merge".into(), Some(note.into()), None, surface)
            .expect("verdict")
    };
    let agent_row = review("routine", VerdictSurface::Agent);
    assert_eq!(tier_of(&engine), TrustTier::HostSigned);
    let console_row = review("checked by hand", VerdictSurface::Console);
    assert_ne!(agent_row, console_row, "a different note is a verdict of its own");
    assert_eq!(
        engine.get_proposal(None, &pid).expect("get").expect("proposal").state,
        "merged",
        "the later verdict changes no state"
    );
    assert_eq!(
        tier_of(&engine),
        TrustTier::HumanConfirmed,
        "a console verdict after the merge must still raise the grant (resolution.md Section 6)"
    );
}

/// guard (resolution.md Section 6, R8): the verdict-surface markers ride source_ref, and the
/// ceiling fold trusts a log-borne marker to be engine-stamped. That trust holds only if every
/// LOCAL ingest door refuses the namespace - review_proposal stamps its own marker and accepts no
/// source_ref, so it is the only local author. Without this, an ordinary observation could park
/// "surface:console" in the log and hand any future marker-reading fold a forged human act.
#[test]
fn p18_reserved_surface_namespace_is_refused_at_every_ingest_door() {
    let (_store, engine) = engine();
    let observe_with = |source_ref: Option<&str>, content: &str| {
        engine.observe(ObserveInput {
            content: content.into(),
            workspace: None,
            source_ref: source_ref.map(String::from),
            confidence: None,
            on_behalf_of: None,
            derived_from: vec![],
            entities: vec![],
            relations: vec![],
        })
    };

    let err = match observe_with(Some("surface:console"), "innocent text") {
        Ok(_) => panic!("observe must refuse the reserved namespace"),
        Err(e) => e,
    };
    assert!(err.to_string().contains("reserved"), "the refusal must say why: {err}");

    let err = engine
        .define_type(DefineTypeInput {
            workspace: None,
            source_ref: Some("surface:agent".into()),
            on_behalf_of: None,
            defs: vec![TypeDefInput {
                target: TypeTarget::Entity,
                name: "Widget".into(),
                description: "a thing".into(),
            }],
        })
        .expect_err("define_type must refuse the reserved namespace");
    assert!(err.to_string().contains("reserved"), "{err}");

    // propose, with an otherwise fully valid gate proposal - the refusal must not depend on the
    // rest of the input being broken.
    let target = observe_with(None, "a fact worth promoting").expect("observe").observation_id;
    let err = engine
        .propose(ProposeInput {
            workspace: None,
            kind: "claim_promotion".into(),
            targets: vec![target],
            into: None,
            tier: Some("host_signed".into()),
            rationale: None,
            affected_types: vec![],
            source_ref: Some("surface:web".into()),
            on_behalf_of: None,
        })
        .expect_err("propose must refuse the reserved namespace");
    assert!(err.to_string().contains("reserved"), "{err}");

    // The namespace is reserved, not source_ref itself - an ordinary reference stays welcome.
    observe_with(Some("file:///notes.md"), "sourced text").expect("a normal source_ref must pass");
}

/// guard (Principle 18, mandatory lineage): `derived_from` is how a derived record is traced back
/// to its source, and the log keeps whatever it is given for good. A 12-character prefix, the way an
/// agent once copied ids out of a review packet, names nothing a lineage walk can reach, so observe
/// refuses it with the entry named and the log unchanged. Only the shape is checked: a full id is
/// kept as given, whether or not this node holds the parent.
#[test]
fn p18_observe_refuses_a_lineage_entry_that_is_not_a_full_id() {
    let (store, engine) = engine();
    let observe_from = |derived_from: Vec<String>| {
        engine.observe(ObserveInput {
            content: "built on an earlier record".into(),
            workspace: None,
            source_ref: None,
            confidence: None,
            on_behalf_of: None,
            derived_from,
            entities: vec![],
            relations: vec![],
        })
    };
    let parent = engine
        .observe(ObserveInput {
            content: "the earlier record".into(),
            workspace: None,
            source_ref: None,
            confidence: None,
            on_behalf_of: None,
            derived_from: vec![],
            entities: vec![],
            relations: vec![],
        })
        .expect("observe")
        .observation_id;
    let count = || store.all_observations(Some(WS)).expect("log").len();
    let before = count();

    for bad in [parent[..12].to_string(), parent.to_uppercase(), format!("{parent}0")] {
        let Err(err) = observe_from(vec![parent.clone(), bad.clone()]) else {
            panic!("a lineage entry that is not a full id must be refused: {bad}");
        };
        let said = err.to_string();
        assert!(said.contains(&bad) && said.contains("full id"), "{said}");
    }
    assert_eq!(count(), before, "a refused observe appends nothing");

    let unheld = "0".repeat(64);
    let kept = observe_from(vec![parent.clone(), unheld.clone()]).expect("full ids are taken");
    let mut lineage = store
        .get_observation(&kept.observation_id)
        .expect("read")
        .expect("stored")
        .derived_from;
    lineage.sort();
    assert_eq!(lineage, vec![unheld, parent], "the lineage is kept as given");
}

/// guard (resolution.md R5, proposal-workflow.md Section 9 fast-path): a merged demotion pushes
/// the target BELOW its base evaluation - the gate overrides in both directions, so demoting the
/// recency winner flips the belief to the surviving side.
#[test]
fn p23_demotion_overrides_below_base() {
    let (store, engine) = engine();
    store.add_observation(kind_obs("cozo", "Tool", 100)).unwrap();
    let o2 = kind_obs("cozo", "Library", 200);
    let id2 = o2.id.clone();
    store.add_observation(o2).unwrap();
    engine.reproject(Some(WS)).expect("reproject");

    let pid = engine
        .propose(ProposeInput {
            workspace: None,
            kind: "claim_demotion".into(),
            targets: vec![id2],
            into: None,
            tier: Some("unverified".into()),
            rationale: Some("wrong extraction".into()),
            affected_types: vec![],
            source_ref: None,
            on_behalf_of: None,
        })
        .expect("propose");
    engine
        .review_proposal(None, pid, "merge".into(), None, None, VerdictSurface::Console)
        .expect("verdict");

    let g = engine.graph(Some(WS)).expect("graph");
    let n = g.nodes.iter().find(|n| n.name == "cozo").expect("node");
    assert_eq!(n.kind, "Tool", "demoting the recency winner must flip the belief (R5)");
    assert!(!n.contested, "tiers differ now - not contested");
}

/// The effective tier the log browser reports for one observation (resolution.md Section 3).
fn tier_of(engine: &Engine, id: &str) -> TrustTier {
    engine
        .observation_log(Some(WS), None, None)
        .expect("log")
        .into_iter()
        .find(|o| o.id == id)
        .expect("in the log")
        .effective_tier
}

/// An engine whose every act lands 10 ms after the last, so two verdicts never share the
/// millisecond a local observation is ordered by (the tie [`ScriptedClock`] exists to avoid).
fn stepped_engine() -> (Arc<InMemoryStore>, Engine) {
    let store = Arc::new(InMemoryStore::new());
    let engine = Engine::new(store.clone(), "host-a", WS)
        .with_clock(Arc::new(ScriptedClock::new(1_000, 10)));
    (store, engine)
}

/// Opens a gate proposal on one target and merges it from `surface`; returns the proposal id.
fn gate(engine: &Engine, kind: &str, target: &str, tier: &str, surface: VerdictSurface) -> String {
    let pid = engine
        .propose(ProposeInput {
            workspace: None,
            kind: kind.into(),
            targets: vec![target.into()],
            into: None,
            tier: Some(tier.into()),
            rationale: Some(format!("{kind} to {tier} from {surface:?}")),
            affected_types: vec![],
            source_ref: None,
            on_behalf_of: None,
        })
        .expect("propose");
    engine
        .review_proposal(None, pid.clone(), "merge".into(), None, None, surface)
        .expect("verdict");
    pid
}

/// guard (R5 revised, docs/dreaming.md 5.7; P18 - trust rises only explicitly): a merged
/// claim_demotion that requests a higher tier than its target holds leaves the target where it was.
/// It used to promote it - from the console up to human_confirmed, from the agent surface up to
/// host_signed - because a grant had no direction and the latest gate event governed both ways.
#[test]
fn p18_a_merged_demotion_never_raises_its_target() {
    let (store, engine) = stepped_engine();
    let o = kind_obs("cozo", "Tool", 100);
    let id = o.id.clone();
    store.add_observation(o).unwrap();
    engine.reproject(Some(WS)).expect("reproject");
    assert_eq!(tier_of(&engine, &id), TrustTier::AgentExtracted);

    gate(&engine, "claim_demotion", &id, "human_confirmed", VerdictSurface::Console);
    assert_eq!(tier_of(&engine, &id), TrustTier::AgentExtracted, "a demotion raised its target");
    gate(&engine, "claim_demotion", &id, "host_signed", VerdictSurface::Agent);
    assert_eq!(tier_of(&engine, &id), TrustTier::AgentExtracted, "a demotion raised its target");
}

/// guard (P18, resolution.md Section 4.2): a merged promotion rewrites the entity rows it changes
/// when it is cast. The tier it grants decides which spelling the fold picks, and `get_entity` and
/// the graph read the stored row's name, which used to wait for the next reproject.
#[test]
fn p18_a_merged_promotion_rewrites_the_rows_it_changes() {
    let (store, engine) = stepped_engine();
    let said = |spelling: &str| {
        engine
            .observe(ObserveInput {
                content: format!("the database is {spelling}"),
                workspace: None,
                source_ref: None,
                confidence: None,
                on_behalf_of: None,
                derived_from: vec![],
                entities: vec![EntityInput {
                    name: spelling.into(),
                    kind: None,
                    description: None,
                }],
                relations: vec![],
            })
            .expect("observe")
            .observation_id
    };
    let first = said("Postgres");
    said("postgres");
    let id = Entity::make_id(WS, "postgres");
    let name = || store.get_entity(&id).unwrap().expect("a row").canonical_name;
    assert_eq!(name(), "postgres", "the later spelling wins at one tier");

    gate(&engine, "claim_promotion", &first, "host_signed", VerdictSurface::Agent);
    assert_eq!(name(), "Postgres", "the promoted spelling waited for a reproject");
    assert_eq!(
        engine.get_entity(&id).unwrap().expect("a view").entity.canonical_name,
        "Postgres"
    );
    engine.reproject(Some(WS)).expect("reproject");
    assert_eq!(name(), "Postgres", "the verdict's rows differ from a replay's");
}

/// guard (R5 revised): a merged claim_promotion that requests a lower tier than its target holds
/// leaves the target where it was - a promotion is not a way to demote.
#[test]
fn p18_a_merged_promotion_never_lowers_its_target() {
    let (store, engine) = stepped_engine();
    let o = kind_obs("cozo", "Tool", 100);
    let id = o.id.clone();
    store.add_observation(o).unwrap();
    engine.reproject(Some(WS)).expect("reproject");

    gate(&engine, "claim_promotion", &id, "human_confirmed", VerdictSurface::Console);
    assert_eq!(tier_of(&engine, &id), TrustTier::HumanConfirmed);
    gate(&engine, "claim_promotion", &id, "unverified", VerdictSurface::Console);
    assert_eq!(
        tier_of(&engine, &id),
        TrustTier::HumanConfirmed,
        "a promotion lowered its target"
    );
}

/// guard (proposal-workflow.md I5, P23): a rejected assertion keeps its original tier. A reject
/// grants and demotes nothing - a rejected promotion leaves the target where it was, a rejected
/// demotion does not lower it, and neither undoes a tier an earlier merge granted - from the
/// console or the agent surface alike. Today a reject only records; this holds the line for the
/// day the reject path grows its first effect (the Section 13 resubmission cooldown).
#[test]
fn p23_a_rejected_tier_change_keeps_the_tier() {
    let (store, engine) = stepped_engine();
    let o = kind_obs("cozo", "Tool", 100);
    let id = o.id.clone();
    store.add_observation(o).unwrap();
    engine.reproject(Some(WS)).expect("reproject");
    let rejected = |kind: &str, tier: &str, surface: VerdictSurface| {
        let pid = engine
            .propose(ProposeInput {
                workspace: None,
                kind: kind.into(),
                targets: vec![id.clone()],
                into: None,
                tier: Some(tier.into()),
                rationale: Some(format!("{kind} to {tier}, rejected from {surface:?}")),
                affected_types: vec![],
                source_ref: None,
                on_behalf_of: None,
            })
            .expect("propose");
        engine
            .review_proposal(None, pid.clone(), "reject".into(), None, None, surface)
            .expect("reject");
        assert_eq!(engine.get_proposal(None, &pid).unwrap().unwrap().state, "rejected");
    };

    for surface in [VerdictSurface::Console, VerdictSurface::Agent] {
        rejected("claim_promotion", "human_confirmed", surface);
        assert_eq!(tier_of(&engine, &id), TrustTier::AgentExtracted, "a rejected promotion");
        rejected("claim_demotion", "unverified", surface);
        assert_eq!(tier_of(&engine, &id), TrustTier::AgentExtracted, "a rejected demotion");
    }
    gate(&engine, "claim_promotion", &id, "human_confirmed", VerdictSurface::Console);
    assert_eq!(tier_of(&engine, &id), TrustTier::HumanConfirmed);
    rejected("claim_demotion", "unverified", VerdictSurface::Console);
    assert_eq!(
        tier_of(&engine, &id),
        TrustTier::HumanConfirmed,
        "a rejected demotion does not undo a granted tier"
    );
}

/// guard (R5 revised; P16): merged gate events on one target apply in the order of their
/// representative merge verdicts, each from the tier the previous left; a demotion still pushes
/// below base (the fast-path); and a store fed the same log in the opposite order agrees.
#[test]
fn p16_gate_events_apply_in_verdict_order_from_the_tier_each_left() {
    let (store, engine) = stepped_engine();
    let o = kind_obs("cozo", "Tool", 100);
    let id = o.id.clone();
    store.add_observation(o).unwrap();
    engine.reproject(Some(WS)).expect("reproject");

    gate(&engine, "claim_promotion", &id, "human_confirmed", VerdictSurface::Console);
    gate(&engine, "claim_demotion", &id, "host_signed", VerdictSurface::Console);
    assert_eq!(
        tier_of(&engine, &id),
        TrustTier::HostSigned,
        "min(human_confirmed, host_signed)"
    );
    gate(&engine, "claim_promotion", &id, "agent_extracted", VerdictSurface::Console);
    assert_eq!(
        tier_of(&engine, &id),
        TrustTier::HostSigned,
        "max(host_signed, agent_extracted)"
    );
    gate(&engine, "claim_demotion", &id, "unverified", VerdictSurface::Console);
    assert_eq!(tier_of(&engine, &id), TrustTier::Unverified, "a demotion still goes below base");

    let mut rows = store.all_observations(None).expect("log");
    rows.reverse();
    let replayed = Arc::new(InMemoryStore::new());
    for r in rows {
        replayed.add_observation(r).unwrap();
    }
    let other = Engine::new(replayed, "host-a", WS);
    other.reproject(Some(WS)).expect("reproject");
    assert_eq!(
        tier_of(&other, &id),
        TrustTier::Unverified,
        "the order is the verdicts', not arrival's"
    );
}

/// guard (R5 revised; P23 - no merge without a diff that says what it does): the belief diff of an
/// open gate proposal shows the tier the fold would grant, not the tier it requests - a demotion
/// that asks to raise its target shows no change.
#[test]
fn p23_the_belief_diff_shows_what_the_merge_will_grant() {
    let (store, engine) = stepped_engine();
    let o = kind_obs("cozo", "Tool", 100);
    let id = o.id.clone();
    store.add_observation(o).unwrap();
    engine.reproject(Some(WS)).expect("reproject");
    let open = |tier: &str| {
        engine
            .propose(ProposeInput {
                workspace: None,
                kind: "claim_demotion".into(),
                targets: vec![id.clone()],
                into: None,
                tier: Some(tier.into()),
                rationale: Some(format!("demote to {tier}")),
                affected_types: vec![],
                source_ref: None,
                on_behalf_of: None,
            })
            .expect("propose")
    };
    let raising = open("human_confirmed");
    let diff = engine.get_proposal(None, &raising).unwrap().unwrap().belief_diff.unwrap();
    assert!(
        diff.tier_changes.is_empty(),
        "a demotion that would raise shows no change: {:?}",
        diff.tier_changes.iter().map(|c| (c.from, c.to)).collect::<Vec<_>>()
    );
    let lowering = open("unverified");
    let diff = engine.get_proposal(None, &lowering).unwrap().unwrap().belief_diff.unwrap();
    assert_eq!(diff.tier_changes.len(), 1);
    assert_eq!(
        (diff.tier_changes[0].from, diff.tier_changes[0].to),
        (TrustTier::AgentExtracted, TrustTier::Unverified)
    );
}

/// guard (resolution.md Section 2.2; the architecture.md Section 14 latent condition): the
/// representative spelling is the policy's choice over the log, not first-write-wins by arrival -
/// two stores fed the same observations in opposite orders re-materialize the same canonical_name.
#[test]
fn p16_canonical_name_selection_is_arrival_order_free() {
    let name_obs = |spelling: &str, observed_at: u64| {
        Observation::with_assertions(
            format!("mentions {spelling} at {observed_at}"),
            Provenance {
                host: "host-a".into(),
                on_behalf_of: None,
                workspace: WS.into(),
                source_ref: None,
                observed_at,
                confidence: None,
                trust_tier: TrustTier::default(),
                sync: None,
            },
            Assertions {
                entities: vec![EntityAssertion {
                    name: spelling.into(),
                    kind: None,
                    description: None,
                }],
                ..Default::default()
            },
        )
    };
    let build = |order: [&Observation; 2]| {
        let store = Arc::new(InMemoryStore::new());
        let engine = Engine::new(store.clone(), "host-a", WS);
        for o in order {
            store.add_observation(o.clone()).unwrap();
        }
        engine.reproject(Some(WS)).expect("reproject");
        store
            .get_entity(&Entity::make_id(WS, "driver"))
            .unwrap()
            .expect("entity")
            .canonical_name
    };
    let a = name_obs("driver", 100);
    let b = name_obs("Driver", 200);
    let n1 = build([&a, &b]);
    let n2 = build([&b, &a]);
    assert_eq!(n1, n2, "spelling selection must be arrival-order independent (P16)");
    assert_eq!(n1, "Driver", "the policy picks the tier/HLC winner, not the first arrival");
}

// --- P23 / I9: self-approval and the self-attested marker --------------------------------------

/// characterization (proposal-workflow.md I9, architecture.md Section 14 deferral): the fold
/// hardcodes `self_attested: true` on every proposal view, even when the reviewing principal
/// differs from the proposer, and self-approval is not prohibited. This is the documented solo-
/// mode interim. When I9 lands, this test MUST be rewritten: the marker must be computed from the
/// proposer/reviewer delegation chains (alice-proposed + bob-merged => self_attested false), and
/// alice-proposed + alice-merged must be blocked for non-demotion kinds in shared workspaces.
#[test]
fn i9_self_attested_is_blanket_true_until_principal_check_lands() {
    let (_store, engine) = engine();
    let (x, y) = mergeable_pair(&engine);
    let p = propose_merge(&engine, &[&x, &y], &y, "alice");
    review(&engine, &p, "merge", "bob"); // distinct principal reviews...
    let props = engine.list_proposals(Some(WS)).expect("list");
    assert_eq!(props[0].state, "merged");
    assert!(
        props[0].self_attested,
        "current interim: the marker is a blanket true; if this fails, I9 has landed - \
         rewrite this test to assert the computed marker semantics"
    );
}

// --- P18 / F13: claimed tier - verbatim in the log, evaluated on read --------------------------

/// guard of the LOG layer (F13, resolution.md Section 3): a peer's self-declared tier crosses the
/// wire and is stored VERBATIM - since M3a this is by design (the claim is log data, kept for
/// audit; rewriting it would violate P3). What changed in M3a is the READ path: every surface
/// consumes the receiver's EVALUATION, which caps a wire claim at host_signed - see the sibling
/// guard below. Phase 5 adds canon-policy-based evaluation on top; the stored claim never changes.
#[test]
fn f13_sync_apply_stores_senders_self_declared_tier_verbatim() {
    let store_a = InMemoryStore::new();
    let node_a = SyncNode::new(supragnosis_core::NodeIdentity::from_secret_bytes([7u8; 32]));

    // The "malicious peer" self-declares the highest tier on its own observation.
    let obs = Observation::with_assertions(
        "peer-asserted claim".into(),
        Provenance {
            host: "peer-host".into(),
            on_behalf_of: Some("mallory".into()),
            workspace: WS.into(),
            source_ref: None,
            observed_at: 100,
            confidence: None,
            trust_tier: TrustTier::HumanConfirmed, // self-declared, unverified by the receiver
            sync: None,
        },
        Assertions::default(),
    );
    let id = obs.id.clone();
    store_a.add_observation(obs).expect("add");
    node_a.backfill(&store_a, WS).expect("backfill");
    let events =
        export_delta(&store_a, WS, &VersionVector::default(), &[WS.to_string()]).expect("export");
    assert_eq!(events.len(), 1);

    let store_b = InMemoryStore::new();
    let node_b = SyncNode::new(supragnosis_core::NodeIdentity::from_secret_bytes([8u8; 32]));
    let keys: BTreeMap<String, String> =
        [(node_a.node_id().to_string(), node_a.public_key_hex())].into();
    let mut vv = VersionVector::default();
    let report = node_b.apply(&store_b, WS, events, &keys, &mut vv).expect("apply");
    assert_eq!(report.accepted, 1, "the signed event itself is valid and lands");

    let got = store_b.get_observation(&id).expect("get").expect("present");
    assert_eq!(
        got.provenance[0].trust_tier,
        TrustTier::HumanConfirmed,
        "the sender's claim is log data and stays verbatim (audit, F13) - evaluation is read-time"
    );
}

/// guard (resolution.md Section 3, R4; the read-path repayment of architecture.md Section 14
/// overdue entry condition 2): the same self-declared human_confirmed claim, read through the
/// engine's projections, evaluates to at most host_signed - a signature proves origin, never a
/// human act, so a wire claim cannot raise the displayed/believed tier on the receiver.
#[test]
fn f13_read_path_evaluates_remote_claim_at_host_signed() {
    let store_a = InMemoryStore::new();
    let node_a = SyncNode::new(supragnosis_core::NodeIdentity::from_secret_bytes([7u8; 32]));
    let obs = Observation::with_assertions(
        "peer-asserted claim".into(),
        Provenance {
            host: "peer-host".into(),
            on_behalf_of: Some("mallory".into()),
            workspace: WS.into(),
            source_ref: None,
            observed_at: 100,
            confidence: None,
            trust_tier: TrustTier::HumanConfirmed, // self-declared
            sync: None,
        },
        Assertions {
            entities: vec![EntityAssertion {
                name: "claimed-node".into(),
                kind: None,
                description: None,
            }],
            ..Default::default()
        },
    );
    store_a.add_observation(obs).expect("add");
    node_a.backfill(&store_a, WS).expect("backfill");
    let events =
        export_delta(&store_a, WS, &VersionVector::default(), &[WS.to_string()]).expect("export");

    let store_b = Arc::new(InMemoryStore::new());
    let node_b = SyncNode::new(supragnosis_core::NodeIdentity::from_secret_bytes([8u8; 32]));
    let keys: BTreeMap<String, String> =
        [(node_a.node_id().to_string(), node_a.public_key_hex())].into();
    let mut vv = VersionVector::default();
    node_b.apply(store_b.as_ref(), WS, events, &keys, &mut vv).expect("apply");

    let engine_b = Engine::new(store_b, "host-b", WS);
    engine_b.reproject(Some(WS)).expect("reproject");
    let g = engine_b.graph(Some(WS)).expect("graph");
    let n = g.nodes.iter().find(|n| n.name == "claimed-node").expect("node");
    assert_eq!(
        n.trust_tier,
        TrustTier::HostSigned,
        "a remote human_confirmed claim must evaluate to host_signed on the receiver (R4)"
    );
}

// --- P16 / F5 / F7: partitioned + duplicated delivery converges --------------------------------

/// guard (principles.md P16, federation.md F5/F7 and Prop A/C): the same authored event set,
/// delivered whole to one node and in reversed partitions WITH a duplicated batch to another,
/// must yield the identical version vector, the identical log, and the identical re-materialized
/// graph. This extends the existing exchange-order test with partition/duplication injection
/// (the partition half of the P16 property-test obligation).
#[test]
fn p16_partitioned_and_duplicated_delivery_converges() {
    // Author four observations on node A through the real ingest path.
    let store_a = Arc::new(InMemoryStore::new());
    let engine_a = Engine::new(store_a.clone(), "host-a", WS);
    observe(&engine_a, "fact one", &["kernel", "driver"], vec![]);
    observe(
        &engine_a,
        "fact two",
        &["driver"],
        vec![RelationInput {
            from: "driver".into(),
            kind: "depends_on".into(),
            to: "kernel".into(),
            description: None,
            valid_from: None,
            valid_to: None,
        }],
    );
    observe(&engine_a, "fact three", &["scheduler"], vec![]);
    observe(&engine_a, "fact four", &["kernel", "scheduler"], vec![]);

    let node_a = SyncNode::new(supragnosis_core::NodeIdentity::from_secret_bytes([1u8; 32]));
    node_a.backfill(&*store_a, WS).expect("backfill");
    let all =
        export_delta(&*store_a, WS, &VersionVector::default(), &[WS.to_string()]).expect("export");
    assert_eq!(all.len(), 4);
    let keys: BTreeMap<String, String> =
        [(node_a.node_id().to_string(), node_a.public_key_hex())].into();

    // Node B: everything in one batch.
    let store_b = Arc::new(InMemoryStore::new());
    let node_b = SyncNode::new(supragnosis_core::NodeIdentity::from_secret_bytes([2u8; 32]));
    let mut vv_b = VersionVector::default();
    node_b.apply(&*store_b, WS, all.clone(), &keys, &mut vv_b).expect("apply b");

    // Node C: second half first, then the second half AGAIN (relay duplicate), then the first.
    let store_c = Arc::new(InMemoryStore::new());
    let node_c = SyncNode::new(supragnosis_core::NodeIdentity::from_secret_bytes([3u8; 32]));
    let mut vv_c = VersionVector::default();
    let (first, second) = all.split_at(2);
    node_c
        .apply(&*store_c, WS, second.to_vec(), &keys, &mut vv_c)
        .expect("apply c1");
    node_c
        .apply(&*store_c, WS, second.to_vec(), &keys, &mut vv_c)
        .expect("apply c2 dup");
    node_c.apply(&*store_c, WS, first.to_vec(), &keys, &mut vv_c).expect("apply c3");

    // Identical version vectors (F7) - both as advanced and as re-derived from the store.
    assert_eq!(version_vector(&*store_b, WS).unwrap(), version_vector(&*store_c, WS).unwrap());

    // Identical logs: same ids, same attestation counts (P3: the duplicate deduped, nothing lost).
    let shape = |s: &InMemoryStore| -> Vec<(String, usize)> {
        let mut v: Vec<(String, usize)> = s
            .all_observations(Some(WS))
            .unwrap()
            .into_iter()
            .map(|o| (o.id, o.provenance.len()))
            .collect();
        v.sort();
        v
    };
    assert_eq!(shape(&store_b), shape(&store_c), "same log regardless of partitioning");

    // Identical re-materialized graphs (F5 / Prop C). Compared WHOLE, not by shape: node ids and
    // edge triples agreeing says nothing about the belief values, contested flags, effective tiers,
    // aliases or edge metadata carried on them, and those are the parts a fold actually decides.
    // Shape-level comparison is what let an order-dependent duplicate-edge pick sit in `graph` while
    // the P16 suite was green. Serializing closes the "batch-partitioned delivery only checks graph
    // shape" sliver that architecture.md Section 14 recorded.
    let engine_b = Engine::new(store_b.clone(), "host-b", WS);
    let engine_c = Engine::new(store_c.clone(), "host-c", WS);
    engine_b.reproject(Some(WS)).expect("reproject b");
    engine_c.reproject(Some(WS)).expect("reproject c");
    assert_eq!(graph_shape(&engine_b), graph_shape(&engine_c), "same graph regardless of path");
    assert_eq!(
        serde_json::to_string(&engine_b.graph(Some(WS)).unwrap()).unwrap(),
        serde_json::to_string(&engine_c.graph(Some(WS)).unwrap()).unwrap(),
        "partitioned delivery must converge on the whole graph, not merely its shape"
    );
}

// --- P3 / P24: a re-materialization does not interleave with a write ----------------------------

/// A view of a store with two faults to inject into its projection writes. Armed, the next one first
/// runs a write on another thread and waits up to a moment for it - the window between a
/// re-materialization reading the log and writing what it computed from it. Failing, every one
/// fails, as a full disk does, while the log still takes appends.
#[derive(Default)]
struct InterposedStore {
    inner: Arc<InMemoryStore>,
    armed: std::sync::Mutex<Option<ConcurrentWrite>>,
    failing: std::sync::atomic::AtomicBool,
}

impl InterposedStore {
    fn refuse(&self) -> Result<(), supragnosis_core::StoreError> {
        if self.failing.load(std::sync::atomic::Ordering::SeqCst) {
            return Err(supragnosis_core::StoreError::Backend("no space left on device".into()));
        }
        Ok(())
    }
}

/// Starts a write on another thread; the receiver hears when it has finished.
type ConcurrentWrite = Box<dyn FnOnce() -> std::sync::mpsc::Receiver<()> + Send>;

impl supragnosis_core::AssertionStore for InterposedStore {
    fn all_observations(
        &self,
        ws: Option<&str>,
    ) -> Result<Vec<supragnosis_core::Observation>, supragnosis_core::StoreError> {
        self.inner.all_observations(ws)
    }
    fn all_entities(
        &self,
        ws: Option<&str>,
    ) -> Result<Vec<supragnosis_core::Entity>, supragnosis_core::StoreError> {
        self.inner.all_entities(ws)
    }
    fn all_relations(
        &self,
        ws: Option<&str>,
    ) -> Result<Vec<supragnosis_core::Relation>, supragnosis_core::StoreError> {
        self.inner.all_relations(ws)
    }
    fn add_observation(
        &self,
        o: supragnosis_core::Observation,
    ) -> Result<(), supragnosis_core::StoreError> {
        self.inner.add_observation(o)
    }
    fn get_observation(
        &self,
        id: &str,
    ) -> Result<Option<supragnosis_core::Observation>, supragnosis_core::StoreError> {
        self.inner.get_observation(id)
    }
    fn get_entity(
        &self,
        id: &str,
    ) -> Result<Option<supragnosis_core::Entity>, supragnosis_core::StoreError> {
        self.inner.get_entity(id)
    }
    fn relations_of(
        &self,
        id: &str,
    ) -> Result<Vec<supragnosis_core::Relation>, supragnosis_core::StoreError> {
        self.inner.relations_of(id)
    }
    fn search(
        &self,
        q: &str,
        ws: Option<&str>,
        n: usize,
    ) -> Result<Vec<supragnosis_core::SearchHit>, supragnosis_core::StoreError> {
        self.inner.search(q, ws, n)
    }
    fn traverse(
        &self,
        id: &str,
        d: usize,
        n: usize,
    ) -> Result<Vec<supragnosis_core::TraverseHit>, supragnosis_core::StoreError> {
        self.inner.traverse(id, d, n)
    }
}

impl supragnosis_core::KnowledgeStore for InterposedStore {
    fn put_entity(&self, e: supragnosis_core::Entity) -> Result<(), supragnosis_core::StoreError> {
        let armed = self.armed.lock().unwrap().take();
        if let Some(write) = armed {
            let done = write();
            let _ = done.recv_timeout(std::time::Duration::from_millis(300));
        }
        self.refuse()?;
        self.inner.put_entity(e)
    }
    fn add_relation(
        &self,
        r: supragnosis_core::Relation,
    ) -> Result<(), supragnosis_core::StoreError> {
        self.refuse()?;
        self.inner.add_relation(r)
    }
    fn owed_projections(&self) -> Result<Vec<(String, String)>, supragnosis_core::StoreError> {
        self.inner.owed_projections()
    }
    fn clear_owed(&self, ids: &[String]) -> Result<(), supragnosis_core::StoreError> {
        self.inner.clear_owed(ids)
    }
    fn commit_projected(
        &self,
        obs: supragnosis_core::Observation,
        entities: Vec<supragnosis_core::Entity>,
        relations: Vec<supragnosis_core::Relation>,
    ) -> Result<(), supragnosis_core::StoreError> {
        // A refusal fails the whole commit, as one transaction would.
        self.refuse()?;
        self.inner.commit_projected(obs, entities, relations)
    }
    fn attach_observation_embeddings(
        &self,
        vectors: &[(String, Vec<f32>)],
    ) -> Result<usize, supragnosis_core::StoreError> {
        self.inner.attach_observation_embeddings(vectors)
    }
    fn record_attestation_app(
        &self,
        key: &str,
        app: &str,
    ) -> Result<(), supragnosis_core::StoreError> {
        self.inner.record_attestation_app(key, app)
    }
    fn attestation_apps(
        &self,
        keys: &[String],
    ) -> Result<BTreeMap<String, String>, supragnosis_core::StoreError> {
        self.inner.attestation_apps(keys)
    }
}

/// guard (P3, P24; architecture.md Section 14): a re-materialization concurrent with an observe
/// cannot interleave. The store pauses `reproject` after it has read the log and before it writes
/// the first projected row, and in that window another thread observes the same entity again on
/// the same engine. Unserialized, the observe would finish inside the window and the reproject would write
/// its earlier snapshot over it - the graph behind its log with nothing owed. Serialized, the
/// observe waits for the reproject and lands after it. Either way the graph must equal a fresh
/// re-materialization of the same log, and nothing must be owed.
#[test]
fn p3_a_reproject_and_an_observe_do_not_interleave() {
    let inner = Arc::new(InMemoryStore::new());
    let store = Arc::new(InterposedStore { inner: inner.clone(), ..Default::default() });
    let engine = Arc::new(Engine::new(store.clone(), "host-a", WS));
    observe(&engine, "kernel, as first said", &["kernel"], vec![]);

    let writer = engine.clone();
    let handle: Arc<std::sync::Mutex<Option<std::thread::JoinHandle<()>>>> = Arc::default();
    let joined = handle.clone();
    *store.armed.lock().unwrap() = Some(Box::new(move || {
        let (tx, rx) = std::sync::mpsc::channel();
        *joined.lock().unwrap() = Some(std::thread::spawn(move || {
            observe(
                &writer,
                "kernel, said again by another agent",
                &["kernel", "driver"],
                vec![RelationInput {
                    from: "driver".into(),
                    kind: "depends_on".into(),
                    to: "kernel".into(),
                    description: Some("loads into it".into()),
                    valid_from: None,
                    valid_to: None,
                }],
            );
            let _ = tx.send(());
        }));
        rx
    }));
    engine.reproject(Some(WS)).expect("reproject");
    handle.lock().unwrap().take().expect("the write ran").join().expect("observe");

    // Read what this engine's projection holds before anything else writes to it.
    let sources = |e: &Engine| {
        e.graph(Some(WS))
            .unwrap()
            .nodes
            .iter()
            .find(|n| n.name == "kernel")
            .map(|n| n.sources)
    };
    let (held, held_shape) = (sources(&engine), graph_shape(&engine));
    // A fresh re-materialization of the same log, on a store of its own so it repairs nothing here.
    let copy = Arc::new(InMemoryStore::new());
    for o in inner.all_observations(None).unwrap() {
        copy.add_observation(o).unwrap();
    }
    let fresh = Engine::new(copy, "host-b", WS);
    fresh.reproject(Some(WS)).expect("fresh");
    assert_eq!(sources(&fresh), Some(2), "the log holds both sayings");
    assert_eq!(held, sources(&fresh), "the projection lost the concurrent observe");
    assert_eq!(
        held_shape,
        graph_shape(&fresh),
        "and its relation, which a second log read projects"
    );
    assert_eq!(held_shape.1.len(), 1, "the relation the concurrent observe asserted is there");
    use supragnosis_core::KnowledgeStore;
    assert!(inner.owed_projections().unwrap().is_empty(), "nothing owed");
}

/// An embedder whose first batch, once armed, first runs a probe and records what it answered.
struct ProbingEmbedder {
    inner: supragnosis_embed::HashingEmbedder,
    probe: std::sync::Mutex<Option<Box<dyn FnOnce() -> bool + Send>>>,
    answered: std::sync::Mutex<Option<bool>>,
}

impl supragnosis_core::EmbeddingProvider for ProbingEmbedder {
    fn dimensions(&self) -> usize {
        self.inner.dimensions()
    }
    fn id(&self) -> String {
        self.inner.id()
    }
    fn embed(&self, texts: &[&str]) -> Result<Vec<Vec<f32>>, supragnosis_core::EmbedError> {
        let probe = self.probe.lock().unwrap().take();
        if let Some(probe) = probe {
            *self.answered.lock().unwrap() = Some(probe());
        }
        self.inner.embed(texts)
    }
}

/// guard (semantic-retrieval.md SR7, architecture.md Section 14): a reproject computes the vectors
/// it needs before it takes the write lock, so a write waits for the projection and not for the
/// model. Rows appended without a projection need vectors; while the reproject's first batch is
/// being embedded, another thread observes on the same engine - and must finish, which it could
/// not if the batch ran under the lock. The rows end up with their vectors all the same.
#[test]
fn sr7_a_reproject_embeds_before_it_takes_the_write_lock() {
    let store = Arc::new(InMemoryStore::new());
    let embedder = Arc::new(ProbingEmbedder {
        inner: supragnosis_embed::HashingEmbedder::default(),
        probe: Default::default(),
        answered: Default::default(),
    });
    let engine = Arc::new(Engine::new(store.clone(), "host-a", WS).with_embedder(embedder.clone()));
    for name in ["alpha", "beta"] {
        store.add_observation(kind_obs(name, "Service", 100)).unwrap();
    }

    let writer = engine.clone();
    *embedder.probe.lock().unwrap() = Some(Box::new(move || {
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            observe(&writer, "gamma joined while the model ran", &["gamma"], vec![]);
            let _ = tx.send(());
        });
        rx.recv_timeout(std::time::Duration::from_secs(2)).is_ok()
    }));
    engine.reproject(Some(WS)).expect("reproject");

    assert_eq!(
        *embedder.answered.lock().unwrap(),
        Some(true),
        "the observe finished while the reproject was embedding"
    );
    for name in ["alpha", "beta", "gamma"] {
        let row = store.get_entity(&Entity::make_id(WS, name)).unwrap().expect("projected");
        assert!(row.embedding.is_some(), "{name} carries its vector");
    }
}

/// guard (P3, architecture.md Section 14): a relation accumulates its attestations the way an
/// entity does, and that changes nothing about how far the edge is trusted. One agent asserts an
/// edge, and the same observation is said again later; another, on another host, asserts the edge
/// twice in one observation. The edge carries every attestation, credited once per observation, and
/// the graph counts them as `sources` - while its confidence is still the HLC-latest asserting
/// observation's. A fresh replay of the same log writes the same rows (IR3).
#[test]
fn p3_a_relation_accumulates_its_attestations() {
    let store = Arc::new(InMemoryStore::new());
    let a = Engine::new(store.clone(), "host-a", WS)
        .with_clock(Arc::new(ScriptedClock::new(1_000, 10)));
    let b = Engine::new(store.clone(), "host-b", WS)
        .with_clock(Arc::new(ScriptedClock::new(5_000, 10)));
    let edge = |description: &str| RelationInput {
        from: "driver".into(),
        kind: "depends_on".into(),
        to: "kernel".into(),
        description: Some(description.into()),
        valid_from: None,
        valid_to: None,
    };
    let say = |e: &Engine, content: &str, confidence: f32, relations: Vec<RelationInput>| {
        e.observe(ObserveInput {
            content: content.into(),
            workspace: None,
            source_ref: None,
            confidence: Some(confidence),
            on_behalf_of: None,
            derived_from: vec![],
            entities: vec![],
            relations,
        })
        .expect("observe");
    };
    say(&a, "the driver needs the kernel", 0.9, vec![edge("loads into it")]);
    say(&a, "the driver needs the kernel", 0.9, vec![edge("loads into it")]);
    say(
        &b,
        "kernel first, then the driver",
        0.4,
        vec![edge("loads into it"), edge("loads into it")],
    );

    let id = supragnosis_core::Relation::make_id(
        &Entity::make_id(WS, "driver"),
        "depends_on",
        &Entity::make_id(WS, "kernel"),
    );
    let row = store.all_relations(Some(WS)).unwrap().into_iter().find(|r| r.id == id).unwrap();
    let hosts: Vec<&str> = row.attestations.iter().map(|p| p.host.as_str()).collect();
    assert_eq!(hosts, ["host-a", "host-a", "host-b"], "every attestation, once per observation");
    assert_eq!(row.provenance.host, "host-b", "the HLC-latest asserting observation's");

    let edge_of = |e: &Engine| {
        let g = e.graph(Some(WS)).unwrap();
        let x = g.edges.iter().find(|x| x.kind == "depends_on").unwrap();
        (x.sources, x.confidence, x.trust_tier)
    };
    let (sources, confidence, tier) = edge_of(&a);
    assert_eq!(sources, 3, "the graph counts the edge's support");
    assert_eq!(
        confidence,
        Some(0.4),
        "trust still comes from the latest assertion, not the most"
    );
    assert_eq!(tier, TrustTier::AgentExtracted);

    let fresh = Engine::new(store.clone(), "host-c", WS);
    let before = serde_json::to_string(&a.graph(Some(WS)).unwrap()).unwrap();
    fresh.reproject(Some(WS)).expect("replay");
    assert_eq!(serde_json::to_string(&fresh.graph(Some(WS)).unwrap()).unwrap(), before);
    let replayed = store.all_relations(Some(WS)).unwrap().into_iter().find(|r| r.id == id).unwrap();
    let json = |r: &supragnosis_core::Relation| serde_json::to_string(&r.attestations).unwrap();
    assert_eq!(json(&replayed), json(&row), "incremental write equals replay (IR3)");
}

/// guard (P3, P15; architecture.md Section 14): a merge that collapses two edges onto one counts the
/// support of both, as a merged node counts its members'. `api -> db` is said three times and
/// `svc -> db` once; once `svc` is merged into `api`, the one edge left counts four.
#[test]
fn p3_a_merged_edge_counts_the_support_of_every_row() {
    let store = Arc::new(InMemoryStore::new());
    let engine =
        Engine::new(store, "host-a", WS).with_clock(Arc::new(ScriptedClock::new(1_000, 10)));
    let uses = |from: &str| RelationInput {
        from: from.into(),
        kind: "uses".into(),
        to: "db".into(),
        description: None,
        valid_from: None,
        valid_to: None,
    };
    for n in 1..=3 {
        observe(
            &engine,
            &format!("api uses the db, said {n}"),
            &["api", "db"],
            vec![uses("api")],
        );
    }
    observe(&engine, "svc uses the db", &["svc", "db"], vec![uses("svc")]);
    let (api, svc) = (Entity::make_id(WS, "api"), Entity::make_id(WS, "svc"));
    let merge = propose_merge(&engine, &[&api, &svc], &api, "ashon");
    review(&engine, &merge, "merge", "reviewer");

    let g = engine.graph(Some(WS)).unwrap();
    let edges: Vec<_> = g.edges.iter().filter(|e| e.kind == "uses").collect();
    assert_eq!(edges.len(), 1, "the merge collapsed the two edges onto one");
    assert_eq!(edges[0].sources, 4, "and the one counts the support of both");
}

// --- P16 (4th revision): read-path reproducibility with ties -----------------------------------

/// guard (principles.md P16 "query responses must be deterministic too"): keyword hits that tie
/// on score must be ordered by the stable key (id), and the whole response must be identical on
/// repeat - the iteration order of an internal map must never leak into the response.
#[test]
fn p16_search_ties_break_by_id_and_repeat_identically() {
    let (_store, engine) = engine();
    observe(&engine, "note one", &["tie alpha"], vec![]);
    observe(&engine, "note two", &["tie beta"], vec![]);
    observe(&engine, "note three", &["tie gamma"], vec![]);

    let run = || {
        engine
            .search("tie", Some(WS), 10)
            .expect("search")
            .hits
            .into_iter()
            .map(|h| (h.id, h.score))
            .collect::<Vec<_>>()
    };
    let first = run();
    assert!(first.len() >= 3, "all three tied entities recalled: {first:?}");
    assert_eq!(first, run(), "identical response on repeat (reproducibility)");

    // Among equal scores, ids must be ascending (the pinned tie-break).
    for w in first.windows(2) {
        if (w[0].1 - w[1].1).abs() < f32::EPSILON {
            assert!(w[0].0 < w[1].0, "tied hits must be id-ordered: {first:?}");
        }
    }
}

// --- P8 / P3: a description is never erased by omission ----------------------------------------

/// guard (principles.md P8 capture, P3 no destructive overwrite; resolution.md Section 2.2): a
/// re-observation that omits a description must not erase the one already captured, for an entity
/// and for a relation alike, and a blank description is an omission - agents send `""` for "none".
/// A supplied kind updates (LWW among suppliers), an omitted kind leaves the previous one.
#[test]
fn p8_description_survives_reobservation_without_one() {
    let (_store, engine) = engine();
    let observe =
        |content: &str, kind: Option<&str>, entity_d: Option<&str>, rel_d: Option<&str>| {
            engine
                .observe(ObserveInput {
                    content: content.into(),
                    workspace: None,
                    source_ref: None,
                    confidence: None,
                    on_behalf_of: None,
                    derived_from: vec![],
                    entities: vec![EntityInput {
                        name: "gizmo".into(),
                        kind: kind.map(Into::into),
                        description: entity_d.map(Into::into),
                    }],
                    relations: vec![RelationInput {
                        from: "gizmo".into(),
                        kind: "depends_on".into(),
                        to: "kernel".into(),
                        description: rel_d.map(Into::into),
                        valid_from: None,
                        valid_to: None,
                    }],
                })
                .expect("observe");
        };
    observe(
        "gizmo is the daemon",
        None,
        Some("the background daemon"),
        Some("it loads a module"),
    );
    observe("gizmo restarted", Some("Tool"), None, None);
    observe("gizmo restarted again", None, Some(""), Some(""));
    observe("gizmo restarted once more", None, Some("  "), Some("\n"));

    let view = engine
        .get_entity(&Entity::make_id(WS, "gizmo"))
        .expect("lookup")
        .expect("present");
    assert_eq!(
        view.entity.description.as_deref(),
        Some("the background daemon"),
        "neither an omission nor a blank may erase a captured entity description"
    );
    assert_eq!(view.entity.kind, "Tool", "a supplied kind updates, an omitted one stays");
    assert_eq!(view.entity.provenance.len(), 4, "every observation attested (P2/P3)");
    let g = engine.graph(Some(WS)).expect("graph");
    let edge = g.edges.iter().find(|e| e.kind == "depends_on").expect("the relation");
    assert_eq!(
        edge.description.as_deref(),
        Some("it loads a module"),
        "nor a captured relation description"
    );
}

// --- P5: absence is unknown, not an error ------------------------------------------------------

/// guard (principles.md P5 open world): looking up an id nothing was ever asserted about is a
/// well-formed answer (None), not a store failure.
#[test]
fn p5_absent_entity_is_none_not_error() {
    let (_store, engine) = engine();
    let got = engine.get_entity("no-such-id").expect("absence must not be an Err");
    assert!(got.is_none(), "absence is None (unknown), never fabricated");
}

// --- P15 / P11: hyperedge management - forwarding hygiene and the reify promotion path ---------

/// guard (Principle 15/14; the engine:hypergraph forwarding follow-up, now landed): hyperedge
/// membership resolves through accepted entity-merges - two co-occurrence sets that differ only
/// by a merged-away spelling collapse into ONE hyperedge (member set = identity), their sources
/// accumulate (P3), and the merged-away row leaves the node set.
#[test]
fn p15_hypergraph_membership_forwards_accepted_merges() {
    let (_store, engine) = engine();
    observe(&engine, "cozo with rust", &["cozo", "rust"], vec![]);
    observe(&engine, "cozodb with rust", &["cozodb", "rust"], vec![]);
    let a = Entity::make_id(WS, "cozodb");
    let b = Entity::make_id(WS, "cozo");
    let before = engine.hypergraph(Some(WS)).expect("hypergraph");
    assert_eq!(before.hyperedges.len(), 2, "distinct spellings start as distinct contexts");

    let p = propose_merge(&engine, &[a.as_str(), b.as_str()], &b, "alice");
    review(&engine, &p, "merge", "alice");

    let after = engine.hypergraph(Some(WS)).expect("hypergraph after merge");
    assert_eq!(
        after.hyperedges.len(),
        1,
        "canonicalized member sets must union into one hyperedge"
    );
    assert_eq!(after.hyperedges[0].sources, 2, "both co-assertions accumulate (P3)");
    assert!(
        after.hyperedges[0].members.contains(&b),
        "membership forwards to the canonical id"
    );
    assert!(
        !after.nodes.iter().any(|n| n.id == a),
        "the merged-away row leaves the node set"
    );
    // The curation grab-bag path shares the projection, so it sees the same canon (no re-check
    // needed here) - and the graph and hypergraph node sets now agree.
    let g = engine.graph(Some(WS)).expect("graph");
    let mut gn: Vec<&str> = g.nodes.iter().map(|n| n.id.as_str()).collect();
    let mut hn: Vec<&str> = after.nodes.iter().map(|n| n.id.as_str()).collect();
    gn.sort();
    hn.sort();
    assert_eq!(gn, hn, "graph and hypergraph node sets must agree after forwarding");
}

/// guard (Principle 15): the agent's reads follow an accepted merge as the graph draws it. An
/// entity read by its canonical id or by a merged-away one carries every member's relations,
/// forwarded, and a traverse from either leaves by any member's edges. They used to read only the
/// canonical row's own edges, so a merge hid what the merged-away entity was connected to.
#[test]
fn p15_get_entity_and_traverse_follow_an_accepted_merge() {
    let (_store, engine) = engine();
    let uses = |from: &str, to: &str| RelationInput {
        from: from.into(),
        kind: "uses".into(),
        to: to.into(),
        description: None,
        valid_from: None,
        valid_to: None,
    };
    observe(&engine, "cozo is a database", &["cozo"], vec![]);
    observe(
        &engine,
        "cozodb uses rocksdb",
        &["cozodb", "rocksdb"],
        vec![uses("cozodb", "rocksdb")],
    );
    let (cozo, cozodb, rocksdb) = (
        Entity::make_id(WS, "cozo"),
        Entity::make_id(WS, "cozodb"),
        Entity::make_id(WS, "rocksdb"),
    );
    let p = propose_merge(&engine, &[cozodb.as_str(), cozo.as_str()], &cozo, "alice");
    review(&engine, &p, "merge", "alice");

    for id in [&cozo, &cozodb] {
        let view = engine.get_entity(id).expect("read").expect("an entity");
        assert_eq!(view.entity.id, cozo, "{id} does not forward to the canonical entity");
        let edges: Vec<(&str, &str, &str)> = view
            .relations
            .iter()
            .map(|r| (r.from.as_str(), r.kind.as_str(), r.to.as_str()))
            .collect();
        assert_eq!(edges, vec![(cozo.as_str(), "uses", rocksdb.as_str())], "read by {id}");
        let hits: Vec<(String, usize)> = engine
            .traverse(id, 2, 10)
            .expect("traverse")
            .into_iter()
            .map(|h| (h.id, h.depth))
            .collect();
        assert_eq!(hits, vec![(rocksdb.clone(), 1)], "traverse from {id}");
    }
    // The walk ends where the graph does, however deep it was asked to go.
    assert_eq!(engine.traverse(&cozo, usize::MAX, 10).expect("traverse").len(), 1);
}

/// guard (Principle 11 promotion path, P18 lineage): reifying a hyperedge asserts a group entity
/// plus member_of relations as an ordinary observation whose derived_from names every
/// co-asserting observation - the grouping becomes first-class (managed like any edge) while the
/// hyperedge stays a derived view. The reified claim enters at the default tier (promotion is a
/// separate, gated act).
#[test]
fn p11_reify_asserts_group_with_lineage() {
    let (_store, engine) = engine();
    let o1 = engine
        .observe(ObserveInput {
            content: "kernel loads driver".into(),
            workspace: None,
            source_ref: None,
            confidence: None,
            on_behalf_of: None,
            derived_from: vec![],
            entities: vec![
                EntityInput { name: "kernel".into(), kind: None, description: None },
                EntityInput { name: "driver".into(), kind: None, description: None },
            ],
            relations: vec![],
        })
        .expect("observe")
        .observation_id;
    let o2 = engine
        .observe(ObserveInput {
            content: "driver runs in kernel space".into(),
            workspace: None,
            source_ref: None,
            confidence: None,
            on_behalf_of: None,
            derived_from: vec![],
            entities: vec![
                EntityInput { name: "kernel".into(), kind: None, description: None },
                EntityInput { name: "driver".into(), kind: None, description: None },
            ],
            relations: vec![],
        })
        .expect("observe")
        .observation_id;
    let hg = engine.hypergraph(Some(WS)).expect("hypergraph");
    assert_eq!(hg.hyperedges.len(), 1);
    assert_eq!(hg.hyperedges[0].sources, 2);
    let hid = hg.hyperedges[0].id.clone();

    let out = engine
        .reify_hyperedge(supragnosis_engine::ReifyInput {
            workspace: None,
            hyperedge: hid,
            name: Some("boot stack".into()),
            kind: None,
            source_ref: None,
            on_behalf_of: Some("ashon".into()),
        })
        .expect("reify");
    // Lineage: the reified assertion derives from BOTH co-asserting observations (P18).
    let reified = engine.get_observation(&out.observation_id).expect("get").expect("present");
    let mut lineage = reified.derived_from.clone();
    lineage.sort();
    let mut expect = vec![o1, o2];
    expect.sort();
    assert_eq!(lineage, expect, "derived_from must name every co-asserting observation");
    // The grouping is now first-class: a Context node + member_of edges in the graph.
    let g = engine.graph(Some(WS)).expect("graph");
    let group = g.nodes.iter().find(|n| n.name == "boot stack").expect("group node");
    assert_eq!(group.kind, "Context");
    let member_edges: Vec<_> =
        g.edges.iter().filter(|e| e.kind == "member_of" && e.to == group.id).collect();
    assert_eq!(member_edges.len(), 2, "each member gains a member_of edge into the group");
    // Default tier: reified knowledge starts unprivileged; promotion is a separate gated act.
    assert_eq!(group.trust_tier, TrustTier::AgentExtracted);
    // An unknown hyperedge id is a self-correctable error, not a silent no-op (P21).
    assert!(engine
        .reify_hyperedge(supragnosis_engine::ReifyInput {
            workspace: None,
            hyperedge: "nope".into(),
            name: None,
            kind: None,
            source_ref: None,
            on_behalf_of: None,
        })
        .is_err());
}

// --- M3b / Principle 3/16: alias accumulation, IR3 (incremental == replay), IR4 -----------------

/// An observe of a single named entity with a given spelling, kind, and no relations.
fn observe_named(engine: &Engine, content: &str, name: &str) {
    engine
        .observe(ObserveInput {
            content: content.into(),
            workspace: None,
            source_ref: None,
            confidence: None,
            on_behalf_of: None,
            derived_from: vec![],
            entities: vec![EntityInput { name: name.into(), kind: None, description: None }],
            relations: vec![],
        })
        .expect("observe");
}

/// A clock that hands out a stated sequence of transaction times, so a test says what order the
/// assertions arrived in instead of sleeping until the machine agrees. `step` of 0 makes every
/// ingest land in the same millisecond - the tie that sends resolution to its final tiebreak.
struct ScriptedClock {
    start: supragnosis_core::Timestamp,
    step: supragnosis_core::Timestamp,
    calls: std::sync::atomic::AtomicU64,
}

impl ScriptedClock {
    fn new(start: u64, step: u64) -> Self {
        Self { start, step, calls: std::sync::atomic::AtomicU64::new(0) }
    }
}

impl supragnosis_core::Clock for ScriptedClock {
    fn now_millis(&self) -> supragnosis_core::Timestamp {
        let n = self.calls.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        self.start + n * self.step
    }
}

/// guard (resolution-identity.md Section 2, IR1): distinct asserted spellings of one entity (they
/// share an id under case/trim normalization) accumulate as aliases minus the representative, the
/// set never drops a spelling, and it is arrival-order independent.
///
/// The transaction time is injected rather than slept for. This test used to sleep 2ms between
/// ingests so the three observations would not share a millisecond, which is the wall-clock
/// dependence the P16 guards are otherwise free of - and before the sleep it failed roughly 1 run in
/// 8. Worse, the sleep bought determinism by steering around the tied-HLC branch, so the id tiebreak
/// this policy falls back to went untested. Both orderings are now stated outright, tie included.
#[test]
fn aliases_accumulate_and_converge() {
    // Content is derived from the SPELLING, not from the position, so the three observations are one
    // set that two nodes can see in different orders. With `mention {i}` they were three different
    // observations per order - two different logs - and P16 promises nothing about those.
    let build = |order: [&str; 3], step: u64| {
        let store = Arc::new(InMemoryStore::new());
        let engine = Engine::new(store.clone(), "host-a", WS)
            .with_clock(Arc::new(ScriptedClock::new(1_000, step)));
        for sp in order {
            observe_named(&engine, &format!("a mention of {sp}"), sp);
        }
        let e = store.get_entity(&Entity::make_id(WS, "driver")).unwrap().expect("entity");
        let mut spellings = e.aliases.clone();
        spellings.push(e.canonical_name.clone());
        spellings.sort();
        (e.canonical_name, spellings)
    };
    let a = build(["Driver", "driver", "DRIVER"], 2);
    let b = build(["DRIVER", "Driver", "driver"], 2);

    // Order-independent, and the actual IR1/P3 guarantee: the union of spellings. Nothing is dropped
    // and which spellings survive never depends on the order they arrived in.
    assert_eq!(a.1, b.1, "the set of spellings kept must not depend on arrival order");
    assert_eq!(a.1, vec!["DRIVER", "Driver", "driver"], "every spelling is kept");

    // Order-DEPENDENT by policy, and deliberately asserted as such: `TierWeighted` selects the latest
    // ordering HLC within the top tier band, so the representative tracks the last spelling seen.
    // These two builds are two DIFFERENT logs (the content differs per position), and P16 promises
    // convergence over the same observation set - not invariance to the order one node happened to
    // see things in. Two nodes that each saw one of these orders converge once they exchange logs,
    // because they then hold the same six observations and the HLCs travel with them.
    assert_eq!(a.0, "DRIVER", "order a ends on DRIVER, so recency selects it");
    assert_eq!(b.0, "driver", "order b ends on driver, so recency selects it");

    // The branch the sleep used to hide. With every ingest inside one millisecond the ordering HLCs
    // tie, recency cannot choose, and selection falls to the stable id tiebreak (R2's final step).
    // Here the two orders really are one log - same content, same assertions, same timestamps, so
    // the same three content addresses - which makes this a P16 convergence claim rather than a
    // comparison of two different histories.
    let tied_a = build(["Driver", "driver", "DRIVER"], 0);
    let tied_b = build(["DRIVER", "Driver", "driver"], 0);
    assert_eq!(tied_a.1, tied_b.1, "the spelling union is the same under a tie");
    assert_eq!(tied_a.1, vec!["DRIVER", "Driver", "driver"], "a tie drops no spelling either");
    assert_eq!(
        tied_a.0, tied_b.0,
        "with the HLCs tied the representative cannot depend on arrival order (P16): {} vs {}",
        tied_a.0, tied_b.0
    );

    // Which rule decided it, stated rather than assumed. Order-independence alone is satisfied by
    // any stable iteration order, so comparing the two orders to each other cannot tell the declared
    // tiebreak from an accident of how the fold happens to walk its candidates - removing
    // `Reverse(observation)` from TierWeighted leaves both assertions above passing. R2's last step
    // is the LOWEST observation id, so the test computes the three content addresses and names the
    // spelling that must win.
    let lowest_id_spelling = ["Driver", "driver", "DRIVER"]
        .into_iter()
        .min_by_key(|sp| {
            supragnosis_core::observation_content_id(
                WS,
                &format!("a mention of {sp}"),
                &Assertions {
                    entities: vec![EntityAssertion {
                        name: (*sp).into(),
                        kind: None,
                        description: None,
                    }],
                    ..Default::default()
                },
            )
        })
        .expect("three spellings");
    assert_eq!(
        tied_a.0, lowest_id_spelling,
        "a tie must resolve to the lowest observation id (resolution.md R2, final step)"
    );

    // And the tie is genuinely a different branch from recency: recency answered differently for
    // these two orders above, so one shared answer here cannot be "the last spelling seen".
    assert_ne!(a.0, b.0, "the recency cases must disagree, or the tie case proves nothing");
}

/// guard (P17 / excision.md Section 8 step 2): the curation report finds credential-shaped text
/// ALREADY in the log, reports where without repeating it, and commits nothing.
///
/// The ingest door keeps new ones out. This is for what predates the door, arrived while it was off,
/// or matches a pattern added since - the honest intermediate state while the removal path does not
/// exist. Not being able to delete it is not a reason to leave the operator unaware of it.
///
/// The door and the scan walk ONE field list. Two would drift, and the drift is silent in the worst
/// direction: a field the door checks and the scan does not is a secret reported as absent.
#[test]
fn p17_the_log_is_scanned_for_secrets_that_predate_the_door() {
    let store = Arc::new(InMemoryStore::new());
    // Written with the scan off - exactly the shape of a row that predates the hook.
    let unguarded = Engine::new(store.clone(), "host-a", WS).with_secret_scan(false);
    unguarded
        .observe(ObserveInput {
            content: "deploy notes: AKIAIOSFODNN7EXAMPLE".into(),
            workspace: None,
            source_ref: None,
            confidence: None,
            on_behalf_of: None,
            derived_from: vec![],
            entities: vec![EntityInput {
                name: "prod".into(),
                kind: None,
                description: Some("reached at postgres://admin:hunter2@db/app".into()),
            }],
            relations: vec![],
        })
        .expect("the scan is off, so it lands");

    let engine = Engine::new(store.clone(), "host-a", WS);
    let before = store.all_observations(Some(WS)).expect("log").len();
    let report = engine.curation(Some(WS)).expect("curation");

    assert_eq!(
        report.secrets.len(),
        2,
        "both fields are found: {:?}",
        report.secrets.iter().map(|f| (f.field, f.pattern)).collect::<Vec<_>>()
    );
    let shapes: Vec<(&str, &str)> = report.secrets.iter().map(|f| (f.field, f.pattern)).collect();
    assert!(shapes.contains(&("content", "aws-access-key-id")), "{shapes:?}");
    assert!(shapes.contains(&("entity description", "url-inline-credentials")), "{shapes:?}");

    // The report names the shape and the place, never the value - it travels into logs and
    // screenshots, so quoting the secret would copy it everywhere the report goes.
    let rendered = serde_json::to_string(&report.secrets).expect("serialize");
    assert!(
        !rendered.contains("AKIAIOSFODNN7EXAMPLE"),
        "the report quoted a secret: {rendered}"
    );
    assert!(!rendered.contains("hunter2"), "the report quoted a secret: {rendered}");

    // A signal generates; it commits nothing (P7/I18).
    assert_eq!(store.all_observations(Some(WS)).expect("log").len(), before);

    // And a workspace with nothing credential-shaped reports nothing, rather than reporting noise.
    let clean = Engine::new(store.clone(), "host-a", "ws-clean");
    clean
        .observe(ObserveInput {
            content: "the deploy reads its key from the environment".into(),
            workspace: Some("ws-clean".into()),
            source_ref: None,
            confidence: None,
            on_behalf_of: None,
            derived_from: vec![],
            entities: vec![],
            relations: vec![],
        })
        .expect("observe");
    assert!(clean.curation(Some("ws-clean")).expect("curation").secrets.is_empty());
}

/// guard (P17, "provide a secret-redaction hook at ingest"): a credential-shaped observation is
/// refused before the log, and the refusal does not repeat the secret.
///
/// Refused, not rewritten. P1 forbids transforming an assertion before it reaches the log, and
/// rewriting would change the content and therefore the content address (P14) - so the hook declines
/// the write and tells the caller how to observe the knowledge without the secret (P21).
///
/// This is the moment that matters: the log is append-only, its only removal path is the destruction
/// exception (unbuilt - excision.md), and a shared workspace replicates. Nothing later is cheap.
#[test]
fn p17_a_credential_is_refused_at_ingest_without_being_echoed() {
    let store = Arc::new(InMemoryStore::new());
    let engine = Engine::new(store.clone(), "host-a", WS);
    let secret = "AKIAIOSFODNN7EXAMPLE";

    let err = engine
        .observe(ObserveInput {
            content: format!("the deploy uses {secret} for S3"),
            workspace: None,
            source_ref: None,
            confidence: None,
            on_behalf_of: None,
            derived_from: vec![],
            entities: vec![],
            relations: vec![],
        })
        .err()
        .expect("a credential must not reach the log");
    let msg = err.to_string();
    assert!(msg.contains("aws-access-key-id"), "names the shape: {msg}");
    assert!(msg.contains("content"), "names the field: {msg}");
    assert!(!msg.contains(secret), "the refusal must not repeat the secret: {msg}");
    assert!(
        store.all_observations(Some(WS)).expect("log").is_empty(),
        "nothing was written - the check runs before the append, which is the only moment it can"
    );

    // It reaches the assertion fields too, not just the free text.
    assert!(engine
        .observe(ObserveInput {
            content: "a deploy note".into(),
            workspace: None,
            source_ref: None,
            confidence: None,
            on_behalf_of: None,
            derived_from: vec![],
            entities: vec![EntityInput {
                name: "prod-db".into(),
                kind: None,
                description: Some("postgres://admin:hunter2@db.internal/app".into()),
            }],
            relations: vec![],
        })
        .is_err());

    // The same knowledge, said without the secret, goes in.
    engine
        .observe(ObserveInput {
            content: "the deploy reads its S3 key from the environment".into(),
            workspace: None,
            source_ref: None,
            confidence: None,
            on_behalf_of: None,
            derived_from: vec![],
            entities: vec![EntityInput { name: "deploy".into(), kind: None, description: None }],
            relations: vec![],
        })
        .expect("knowledge about a credential is not a credential");
    assert_eq!(store.all_observations(Some(WS)).expect("log").len(), 1);

    // Opt-out is explicit, so a corpus that trips the patterns is a decision rather than a workaround.
    let unguarded = Engine::new(store.clone(), "host-a", WS).with_secret_scan(false);
    unguarded
        .observe(ObserveInput {
            content: format!("the deploy uses {secret} for S3"),
            workspace: None,
            source_ref: None,
            confidence: None,
            on_behalf_of: None,
            derived_from: vec![],
            entities: vec![],
            relations: vec![],
        })
        .expect("the operator turned the scan off");
    assert_eq!(store.all_observations(Some(WS)).expect("log").len(), 2);
}

/// guard (P11, "the scope of the T-Box is the workspace"): an all-workspaces read is the UNION of
/// per-workspace glossaries, never one merged glossary.
///
/// The fold keyed definitions by (target, name) and not by workspace, so two workspaces that both
/// defined `Widget` collapsed into one row: one description won, the other was reported as a
/// `contested` competitor, and the sources count summed across them. Every part of that is wrong
/// under P11 - there is no global domain T-Box, so those are two different types, and the only thing
/// that connects types across a workspace boundary is an explicit alignment assertion.
///
/// It was invisible from a scoped read, which only ever holds one workspace. Only the all-view could
/// show it, and that is the view the console offers.
#[test]
fn p11_the_all_workspaces_glossary_does_not_merge_across_workspaces() {
    let store = Arc::new(InMemoryStore::new());
    let engine = Engine::new(store.clone(), "host-a", "ws-a");
    for (ws, desc) in [("ws-a", "a thing in A"), ("ws-b", "a DIFFERENT thing in B")] {
        engine
            .define_type(DefineTypeInput {
                workspace: Some(ws.into()),
                source_ref: None,
                on_behalf_of: None,
                defs: vec![TypeDefInput {
                    target: TypeTarget::Entity,
                    name: "Widget".into(),
                    description: desc.into(),
                }],
            })
            .expect("define_type");
    }

    let all = engine.types(None).expect("all-workspaces glossary");
    let widgets: Vec<_> = all.iter().filter(|t| t.name == "Widget").collect();
    assert_eq!(
        widgets.len(),
        2,
        "two workspaces defining the same name are two types, not one: {:?}",
        all.iter().map(|t| (&t.workspace, &t.name, &t.description)).collect::<Vec<_>>()
    );
    for t in &widgets {
        assert_eq!(t.sources, 1, "a definition is corroborated within its workspace, not across");
        assert!(!t.contested, "unrelated workspaces do not put a type in conflict with itself");
    }
    let mut seen: Vec<(&str, &str)> =
        widgets.iter().map(|t| (t.workspace.as_str(), t.description.as_str())).collect();
    seen.sort_unstable();
    assert_eq!(
        seen,
        vec![("ws-a", "a thing in A"), ("ws-b", "a DIFFERENT thing in B")],
        "each workspace keeps its own definition"
    );

    // And the scoped reads, which never showed the bug, must still answer as they did.
    for (ws, desc) in [("ws-a", "a thing in A"), ("ws-b", "a DIFFERENT thing in B")] {
        let scoped = engine.types(Some(ws)).expect("scoped glossary");
        assert_eq!(scoped.len(), 1);
        assert_eq!((scoped[0].workspace.as_str(), scoped[0].description.as_str()), (ws, desc));
    }
}

/// guard (P1, "the graph is a projection: re-deriving it from the log reproduces it exactly"): the
/// EDGE half of that claim, which its sibling above does not reach.
///
/// The sibling checks entities - kind, canonical_name, aliases, provenance count - and the clause it
/// stands for says "the graph". Relations were the half nobody looked at, and they diverged: observe
/// stamped an edge with the attestation of the call that wrote it, reproject with the authoring
/// attestation of the HLC-latest observation asserting it. Identical for a fresh single-attestation
/// row, different the moment one absorbs a second attestation - so a reproject could move an edge's
/// tier and confidence with no change in the log at all.
///
/// The absorb is what makes the two rules disagree, so the fixture has to contain one: the same
/// content observed twice under different attestations is one row (P3) whose authoring attestation is
/// the earlier of them, while the second observe's own attestation is the later.
#[test]
fn incremental_write_equals_replay_for_relations() {
    let store = Arc::new(InMemoryStore::new());
    let engine = Engine::new(store.clone(), "host-a", WS);

    let observe = |host: &str| {
        Engine::new(store.clone(), host, WS)
            .observe(ObserveInput {
                content: "alpha depends on beta".into(),
                workspace: None,
                source_ref: None,
                confidence: None,
                on_behalf_of: None,
                derived_from: vec![],
                entities: vec![],
                relations: vec![RelationInput {
                    from: "Alpha".into(),
                    kind: "depends_on".into(),
                    to: "Beta".into(),
                    description: None,
                    valid_from: None,
                    valid_to: None,
                }],
            })
            .expect("observe")
    };

    // Same content, two hosts: one content address, two attestations (P3 absorb).
    observe("host-a");
    let out = observe("host-b");
    let edge_id = out.relations.first().cloned().expect("the observe named an edge");

    let after_incremental = store
        .all_relations(Some(WS))
        .expect("relations")
        .into_iter()
        .find(|r| r.id == edge_id)
        .expect("the edge is projected");

    engine.reproject(Some(WS)).expect("reproject");
    let after_replay = store
        .all_relations(Some(WS))
        .expect("relations")
        .into_iter()
        .find(|r| r.id == edge_id)
        .expect("the edge survives the replay");

    assert_eq!(
        (after_incremental.provenance.host.as_str(), after_incremental.provenance.observed_at),
        (after_replay.provenance.host.as_str(), after_replay.provenance.observed_at),
        "a replay must not restamp an edge the log did not change - incremental {:?} vs replay {:?}",
        after_incremental.provenance,
        after_replay.provenance,
    );
    assert_eq!(after_incremental.provenance.trust_tier, after_replay.provenance.trust_tier);
    assert_eq!(after_incremental.provenance.confidence, after_replay.provenance.confidence);
}

/// guard (resolution-identity.md Section 4, IR3): the incremental projection of the last write
/// equals what a fresh reproject would produce - the two paths run the same fold, so interleaved
/// observes and a full replay agree on kind, canonical_name, aliases, and provenance count.
#[test]
fn incremental_write_equals_replay() {
    let (store, engine) = engine();
    // A mix: kind conflict, spelling variants, a relation endpoint, a re-observation.
    observe(&engine, "a", &["Kernel"], vec![]);
    engine
        .observe(ObserveInput {
            content: "kernel is a component".into(),
            workspace: None,
            source_ref: None,
            confidence: None,
            on_behalf_of: None,
            derived_from: vec![],
            entities: vec![EntityInput {
                name: "kernel".into(),
                kind: Some("Component".into()),
                description: None,
            }],
            relations: vec![],
        })
        .unwrap();
    observe(
        &engine,
        "driver runs on kernel",
        &["Driver"],
        vec![RelationInput {
            from: "Driver".into(),
            kind: "runs_on".into(),
            to: "Kernel".into(),
            description: None,
            valid_from: None,
            valid_to: None,
        }],
    );
    let snapshot = |store: &InMemoryStore| {
        let mut rows: Vec<(String, String, String, Vec<String>, usize)> = store
            .all_entities(Some(WS))
            .unwrap()
            .into_iter()
            .map(|e| {
                let mut al = e.aliases.clone();
                al.sort();
                (e.id, e.canonical_name, e.kind, al, e.provenance.len())
            })
            .collect();
        rows.sort();
        rows
    };
    let incremental = snapshot(&store);
    engine.reproject(Some(WS)).expect("reproject");
    let replayed = snapshot(&store);
    assert_eq!(incremental, replayed, "incremental write must equal a fresh replay (IR3)");
}

/// guard (resolution-identity.md Section 5, IR4): the stored entity embedding always corresponds to
/// the current embedding text (canonical_name + aliases) - never silently stale. Checked directly:
/// the stored vector equals a fresh embed of the row's current name+aliases text, after each write.
#[test]
fn embedding_recomputed_on_alias_change() {
    use supragnosis_core::EmbeddingProvider;
    use supragnosis_embed::HashingEmbedder;
    let embedder = HashingEmbedder::default();
    let store = Arc::new(InMemoryStore::new());
    let engine = Engine::new(store.clone(), "host-a", WS)
        .with_embedder(Arc::new(HashingEmbedder::default()));
    // The embedding text is canonical_name + aliases (the engine's entity_text), joined by spaces.
    let text_of = |e: &supragnosis_core::Entity| {
        if e.aliases.is_empty() {
            e.canonical_name.clone()
        } else {
            format!("{} {}", e.canonical_name, e.aliases.join(" "))
        }
    };
    let corresponds = |store: &InMemoryStore| {
        let e = store.get_entity(&Entity::make_id(WS, "driver")).unwrap().unwrap();
        let stored = e.embedding.clone().expect("embedded");
        let fresh = embedder.embed_one(&text_of(&e)).unwrap();
        assert_eq!(
            stored, fresh,
            "the stored embedding must match the current name+aliases text (IR4)"
        );
    };
    observe_named(&engine, "one", "driver");
    corresponds(&store);
    // A new spelling accumulates as an alias, changing the row's text; the embedding must still
    // correspond (recomputed, not stale).
    observe_named(&engine, "two", "DRIVER-X"); // distinct id, keep "driver" separate
    observe_named(&engine, "three", "Driver");
    corresponds(&store);
}

/// guard (Principle 14): a merged-away entity id keeps forwarding - get_entity by the old id
/// dereferences to the surviving canonical entity, whose alias set now includes the merged name.
#[test]
fn get_entity_forwards_a_merged_id() {
    let (_store, engine) = engine();
    observe_named(&engine, "one", "cozo");
    observe_named(&engine, "two", "cozodb");
    let a = Entity::make_id(WS, "cozodb");
    let b = Entity::make_id(WS, "cozo");
    let p = propose_merge(&engine, &[a.as_str(), b.as_str()], &b, "alice");
    review(&engine, &p, "merge", "alice");
    // Look up the merged-away id -> the canonical entity, with the merged name among its aliases.
    let view = engine.get_entity(&a).unwrap().expect("forwards to canonical");
    assert_eq!(view.entity.id, b, "the merged-away id dereferences to the canonical id (P14)");
    assert!(
        view.entity.aliases.iter().any(|al| al == "cozodb"),
        "the merged-away name surfaces as an alias: {:?}",
        view.entity.aliases
    );
}

// --- M3b / Principle 15/19: the conservative merge band generates, never commits (IR2) ---------

/// guard (resolution-identity.md Section 3, IR2): embedding-near distinct-name entities surface as
/// merge SUGGESTIONS (a node-local retrieval aid) - but a suggestion commits nothing: no proposal, no
/// verdict, the rows are untouched. An open entity_merge for the pair suppresses it (in flight).
#[test]
fn merge_suggestions_never_commit() {
    use supragnosis_embed::HashingEmbedder;
    let store = Arc::new(InMemoryStore::new());
    let engine = Engine::new(store.clone(), "host-a", WS)
        .with_embedder(Arc::new(HashingEmbedder::default()));
    let prov = || Provenance {
        host: "host-a".into(),
        on_behalf_of: None,
        workspace: WS.into(),
        source_ref: None,
        observed_at: 1,
        confidence: None,
        trust_tier: TrustTier::default(),
        sync: None,
    };
    let ent = |name: &str, emb: Vec<f32>| supragnosis_core::Entity {
        id: Entity::make_id(WS, name),
        kind: "Concept".into(),
        canonical_name: name.into(),
        aliases: vec![],
        description: None,
        properties: serde_json::Value::Null,
        provenance: vec![prov()],
        embedding: Some(emb),
    };
    // Two distinct entities with identical embeddings -> cosine 1.0 -> a candidate; a third,
    // orthogonal -> below the band.
    store.put_entity(ent("cozo", vec![1.0, 0.0, 0.0])).unwrap();
    store.put_entity(ent("cozodb", vec![1.0, 0.0, 0.0])).unwrap();
    store.put_entity(ent("kernel", vec![0.0, 1.0, 0.0])).unwrap();

    let rep = engine.curation(Some(WS)).unwrap();
    assert_eq!(
        rep.stats.merge_suggestions, 1,
        "the near pair is suggested, the orthogonal one is not"
    );
    let s = &rep.merge_suggestions[0];
    assert!((s.similarity - 1.0).abs() < 1e-6, "similarity carried for ranking");
    let mut names = vec![s.a_name.clone(), s.b_name.clone()];
    names.sort();
    assert_eq!(names, vec!["cozo".to_string(), "cozodb".to_string()]);

    // IR2: a suggestion is not a commit - no proposal exists and the entities are untouched.
    assert!(
        engine.list_proposals(Some(WS)).unwrap().is_empty(),
        "a suggestion is not a proposal"
    );
    assert!(store.get_entity(&Entity::make_id(WS, "cozo")).unwrap().is_some());
    assert!(store.get_entity(&Entity::make_id(WS, "cozodb")).unwrap().is_some());

    // Opening an entity_merge for the pair takes it out of the band (it is now under review).
    let a = Entity::make_id(WS, "cozo");
    let b = Entity::make_id(WS, "cozodb");
    engine
        .propose(ProposeInput {
            workspace: None,
            kind: "entity_merge".into(),
            targets: vec![a, b.clone()],
            into: Some(b),
            tier: None,
            rationale: None,
            affected_types: vec![],
            source_ref: None,
            on_behalf_of: Some("alice".into()),
        })
        .unwrap();
    let rep2 = engine.curation(Some(WS)).unwrap();
    assert_eq!(
        rep2.stats.merge_suggestions, 0,
        "an open entity_merge suppresses the suggestion"
    );
}

// --- M3b / Principle 9 vs 6: T-Box conflict surfacing (IR5) + axis collision --------------------

/// A type-definition observation (target/name = definition) at a fixed transaction time.
fn typedef_obs(
    target: supragnosis_core::TypeTarget,
    name: &str,
    desc: &str,
    observed_at: u64,
) -> Observation {
    Observation::with_assertions(
        format!("type {name} = {desc} @ {observed_at}"),
        Provenance {
            host: "host-a".into(),
            on_behalf_of: None,
            workspace: WS.into(),
            source_ref: None,
            observed_at,
            confidence: None,
            trust_tier: TrustTier::default(),
            sync: None,
        },
        Assertions {
            type_defs: vec![supragnosis_core::TypeDefAssertion {
                target,
                name: name.into(),
                description: desc.into(),
            }],
            ..Default::default()
        },
    )
}

/// guard (resolution-identity.md Section 6, IR5): distinct definitions of one type at a tied top
/// effective tier surface as contested on the glossary - the SAME contested/competitor shape as an
/// entity kind - and a console promotion of the chosen definition settles it by trust.
#[test]
fn type_def_conflict_surfaces_contested() {
    use supragnosis_core::TypeTarget;
    let (store, engine) = engine();
    store
        .add_observation(typedef_obs(TypeTarget::Entity, "Driver", "a kernel module", 100))
        .unwrap();
    store
        .add_observation(typedef_obs(TypeTarget::Entity, "Driver", "a person who drives", 200))
        .unwrap();

    let types = engine.types(Some(WS)).unwrap();
    let d = types.iter().find(|t| t.name == "Driver").expect("type present");
    assert!(d.contested, "distinct definitions at a tied tier must be contested (IR5)");
    assert_eq!(d.description, "a person who drives", "recency wins within the tied tier (R2)");
    assert_eq!(d.competitors.len(), 1);
    assert_eq!(d.competitors[0].value, "a kernel module");
    assert!(
        d.def_source.is_some(),
        "the winning definition's observation is the mediation handle"
    );

    // Mediation: confirm the kernel-module definition (promote its observation, console surface).
    let target = d.competitors[0].observation.clone();
    let pid = engine
        .propose(ProposeInput {
            workspace: None,
            kind: "claim_promotion".into(),
            targets: vec![target],
            into: None,
            tier: Some("human_confirmed".into()),
            rationale: None,
            affected_types: vec![],
            source_ref: None,
            on_behalf_of: None,
        })
        .unwrap();
    engine
        .review_proposal(None, pid, "merge".into(), None, None, VerdictSurface::Console)
        .unwrap();

    let d2 = engine
        .types(Some(WS))
        .unwrap()
        .into_iter()
        .find(|t| t.name == "Driver")
        .unwrap();
    assert_eq!(d2.description, "a kernel module", "the confirmed definition wins by tier (R5)");
    assert!(!d2.contested, "trust decided - no longer contested");
    assert_eq!(
        d2.trust_tier,
        TrustTier::HumanConfirmed,
        "the glossary tier is the effective tier"
    );
}

/// guard (resolution-identity.md Section 6, Principle 9 minimal): a name defined on both the entity
/// and the relation axis surfaces as a curation signal (informative, not blocking).
#[test]
fn type_axis_collision_is_a_signal() {
    use supragnosis_core::TypeTarget;
    let (store, engine) = engine();
    store
        .add_observation(typedef_obs(TypeTarget::Entity, "member_of", "a membership entity", 100))
        .unwrap();
    store
        .add_observation(typedef_obs(TypeTarget::Relation, "member_of", "belongs to a group", 100))
        .unwrap();
    store
        .add_observation(typedef_obs(TypeTarget::Entity, "Driver", "a kernel module", 100))
        .unwrap();

    let rep = engine.curation(Some(WS)).unwrap();
    assert_eq!(
        rep.type_axis_collisions,
        vec!["member_of".to_string()],
        "a name on both axes is flagged; a single-axis name is not"
    );
    assert_eq!(rep.stats.type_axis_collisions, 1);
}

/// Guard (Principle 1 / resolution.md): explain_entity is an explanation OF the projection, not a
/// second computation. Its winning name/kind equal get_entity's and the graph node's; the
/// non-winning kind surfaces as a competitor; a contested kind (two distinct kinds tie at the top
/// tier) is reported contested. observation_log's entity filter is the same evidence set.
#[test]
fn explain_matches_projection_and_surfaces_competitors() {
    let (_store, engine) = engine();
    let obs = |content: &str, name: &str, kind: &str| {
        engine
            .observe(ObserveInput {
                content: content.into(),
                workspace: None,
                source_ref: None,
                confidence: None,
                on_behalf_of: None,
                derived_from: vec![],
                entities: vec![EntityInput {
                    name: name.into(),
                    kind: Some(kind.into()),
                    description: None,
                }],
                relations: vec![],
            })
            .expect("observe");
    };
    // Same entity id ("Firefox"/"firefox" normalize together): two conflicting kinds + a case-variant
    // spelling - all AgentExtracted, so the kinds tie at the top tier (contested).
    obs("firefox is a browser", "Firefox", "Browser");
    obs("firefox the application", "firefox", "Application");

    let id = Entity::make_id(WS, "Firefox");
    let view = engine.get_entity(&id).expect("get_entity").expect("entity exists");
    let ex = engine.explain_entity(&id).expect("explain_entity").expect("entity exists");

    assert_eq!(ex.id, view.entity.id);
    // The graph node agrees with get_entity (both are the projection).
    let node_kind = engine
        .graph(Some(WS))
        .expect("graph")
        .nodes
        .into_iter()
        .find(|n| n.id == id)
        .expect("node present")
        .kind;
    assert_eq!(node_kind, view.entity.kind, "graph node kind == get_entity kind");

    let kind_field = ex.fields.iter().find(|f| f.field == "kind").expect("kind field");
    assert_eq!(kind_field.winner, view.entity.kind, "explain winner == projected kind");
    assert!(kind_field.contested, "two distinct kinds tie at the top tier -> contested");
    let winners: Vec<&str> = kind_field
        .candidates
        .iter()
        .filter(|c| c.role == "winner")
        .map(|c| c.value.as_str())
        .collect();
    let competitors: Vec<&str> = kind_field
        .candidates
        .iter()
        .filter(|c| c.role == "competitor")
        .map(|c| c.value.as_str())
        .collect();
    assert_eq!(
        winners,
        vec![view.entity.kind.as_str()],
        "exactly the projected kind is the winner row"
    );
    assert_eq!(competitors.len(), 1, "the other kind is a competitor");
    assert_ne!(competitors[0], view.entity.kind, "the competitor is not the winner");

    // canonical_name winner is the projected name; the case-variant spelling is an alias.
    let name_field = ex.fields.iter().find(|f| f.field == "canonical_name").expect("name field");
    assert_eq!(name_field.winner, view.entity.canonical_name);
    assert!(
        name_field.candidates.iter().any(|c| c.role == "alias"),
        "the case-variant spelling is an alias"
    );

    // Supporting log = exactly the observations touching this entity (both), newest-first.
    assert_eq!(ex.supporting.len(), 2, "both observations back this entity");
    assert!(ex.supporting[0].hlc >= ex.supporting[1].hlc, "supporting log is newest-first");

    // observation_log entity filter narrows to the same set; unfiltered returns everything.
    assert_eq!(
        engine.observation_log(Some(WS), Some(&id), None).expect("log filtered").len(),
        2
    );
    assert_eq!(engine.observation_log(Some(WS), None, None).expect("log all").len(), 2);
}

// --- P8 / P2: the refusals themselves, on both the local and the wire path ---------------------

/// guard (principles.md P8, architecture.md Section 14 "define_type **rejects** a type with no
/// description"): the clause that gives P8 teeth is a refusal, and a refusal is only guaranteed by
/// a test that tries to get past it. Passing-path tests cannot see this one - delete the validation
/// block and every other test in this suite still goes green.
///
/// Both entry points are checked, because `check_event` claims they agree: the local `define_type`
/// refuses before the log, and `Observation::check_well_formed` refuses the same shape arriving
/// signed over the wire. A signature proves origin, not well-formedness (P18), so a gap between the
/// two would be a way to put a meaningless type into canon from a peer.
#[test]
fn p8_a_type_definition_without_a_description_is_refused_on_both_paths() {
    use supragnosis_core::{TypeDefAssertion, TypeTarget};
    use supragnosis_engine::{DefineTypeInput, TypeDefInput};

    let (_store, engine) = engine();
    let define = |defs: Vec<TypeDefInput>| {
        engine.define_type(DefineTypeInput {
            workspace: None,
            defs,
            source_ref: None,
            on_behalf_of: None,
        })
    };
    let def = |name: &str, description: &str| TypeDefInput {
        target: TypeTarget::Entity,
        name: name.into(),
        description: description.into(),
    };

    // Local path. Each refusal must also say what to do instead (P21: written for self-correction).
    for (label, defs, hint) in [
        ("no definitions at all", vec![], "at least one"),
        ("empty name", vec![def("", "a deployable part")], "name the type"),
        ("empty description", vec![def("Component", "")], "describe it"),
        ("whitespace description", vec![def("Component", "   ")], "describe it"),
    ] {
        let err = define(defs).err().unwrap_or_else(|| panic!("{label} must be refused"));
        assert!(
            err.to_string().contains(hint),
            "{label}: the refusal must tell the caller how to correct it, got: {err}"
        );
    }

    // Wire path: the same shape, signed and arriving as an observation, is refused by the core
    // well-formedness check rather than landing in the log.
    let typedef_event = |name: &str, description: &str| {
        Observation::with_assertions(
            "a type definition from a peer".into(),
            Provenance {
                host: "peer-host".into(),
                on_behalf_of: None,
                workspace: WS.into(),
                source_ref: None,
                observed_at: 100,
                confidence: None,
                trust_tier: TrustTier::default(),
                sync: None,
            },
            Assertions {
                type_defs: vec![TypeDefAssertion {
                    target: TypeTarget::Entity,
                    name: name.into(),
                    description: description.into(),
                }],
                ..Default::default()
            },
        )
    };
    assert!(
        typedef_event("Component", "").check_well_formed().is_err(),
        "an empty description must be refused on the wire path too, or a peer can put a \
         meaningless type into canon that define_type would have rejected locally"
    );
    assert!(
        typedef_event("", "a deployable part").check_well_formed().is_err(),
        "an empty name must be refused on the wire path too"
    );

    // Positive control: a well-formed definition is accepted and reaches the glossary. A validator
    // that refuses everything would satisfy the assertions above and be entirely broken.
    define(vec![def("Component", "a deployable part")]).expect("a well-formed definition is fine");
    assert!(
        typedef_event("Component", "a deployable part").check_well_formed().is_ok(),
        "the wire path must accept what the local path accepts"
    );
    let types = engine.types(Some(WS)).expect("glossary");
    assert_eq!(types.len(), 1);
    assert_eq!(types[0].name, "Component");
    assert_eq!(types[0].description, "a deployable part");
}

/// guard (principles.md P10: the core ontology is fixed, the domain ontology extends it): the
/// meta-level names are not domain types. Defining `Observation` used to succeed and show up in the
/// glossary beside the meaning the whole model gives the word. The refusal names the rule and how
/// to proceed, and is a match on the whole name: a domain type built from one is fine.
#[test]
fn p10_define_type_refuses_a_core_meta_type_name() {
    use supragnosis_core::TypeTarget;
    use supragnosis_engine::{DefineTypeInput, TypeDefInput};

    let (_store, engine) = engine();
    let define = |target: TypeTarget, name: &str| {
        engine.define_type(DefineTypeInput {
            workspace: None,
            defs: vec![TypeDefInput { target, name: name.into(), description: "a meaning".into() }],
            source_ref: None,
            on_behalf_of: None,
        })
    };
    for name in ["Observation", "provenance", " Workspace "] {
        for target in [TypeTarget::Entity, TypeTarget::Relation] {
            let err = define(target, name).expect_err("a core meta-type name is refused");
            assert!(err.to_string().contains("the core is fixed"), "{name}: {err}");
        }
    }
    assert!(engine.types(Some(WS)).unwrap().is_empty(), "nothing reached the glossary");
    define(TypeTarget::Entity, "ObservationNote").expect("a domain type built from one is fine");
}

/// guard (principles.md P2 "an observation without provenance is rejected at the ingest stage
/// (schema-level enforcement)"; architecture.md Section 14 entry condition 1): the constructors take
/// one attestation by value, but `provenance` is a list and a literal can leave it empty. The
/// ingest check refuses that shape - it used to pass vacuously, since the check only looped over
/// the list - and the store port refuses it too (`an_unattested_observation_is_refused`), so no
/// door can persist knowledge without provenance however the value was built.
#[test]
fn p2_an_observation_without_an_attestation_is_refused_at_ingest() {
    let unattested = Observation {
        id: "synthetic".into(),
        content: "a claim nobody attested".into(),
        provenance: vec![],
        assertions: Assertions::default(),
        derived_from: vec![],
        embedding: None,
    };
    let err = unattested.check_well_formed().expect_err("no attestation is not well-formed");
    assert!(err.contains("no attestation"), "{err}");
}

// --- P23 / P21: the gate surface refuses what it cannot honestly record ------------------------

/// guard (proposal-workflow.md Section 3, principles.md P23/P21): `propose` and `review_proposal`
/// are the write surface of the canon gate, and every refusal below keeps a proposal that could
/// never be folded coherently out of the permanent log. Only one of these branches had a test, so
/// the rest could have been deleted without a single failure.
///
/// P21 is asserted alongside P23 on purpose: these errors are read by an LLM that must correct
/// itself without a human, so each one has to name the fix, not merely say no.
#[test]
fn p23_the_gate_surface_refuses_a_malformed_proposal() {
    let (_store, engine) = engine();
    let (x, y) = mergeable_pair(&engine);
    // A real observation id, so gate-kind referential integrity passes and the cases below fail on
    // the branch each one is aiming at. Asserted rather than assumed: if the fixture grows another
    // observation, this must say so instead of silently pointing at a different one.
    let log = engine.observation_log(Some(WS), None, None).expect("log");
    assert_eq!(log.len(), 1, "the fixture asserts exactly one observation");
    let obs_id = log[0].id.clone();

    let propose = |kind: &str, targets: Vec<String>, into: Option<String>, tier: Option<String>| {
        engine.propose(ProposeInput {
            workspace: None,
            kind: kind.into(),
            targets,
            into,
            tier,
            rationale: None,
            affected_types: vec![],
            source_ref: None,
            on_behalf_of: Some("alice".into()),
        })
    };
    let pair = || vec![x.clone(), y.clone()];

    for (label, kind, targets, into, tier, hint) in [
        // Was `entity_split` until that became a real kind (unmerge.md). The name the author
        // reached for as an obviously-absent example is a fair marker of how long it was owed.
        ("unknown kind", "entity_dissolve", pair(), None, None, "unknown proposal kind"),
        (
            "no targets",
            "entity_merge",
            vec![],
            None,
            None,
            "at least one non-empty target",
        ),
        (
            "blank target",
            "entity_merge",
            vec![x.clone(), "  ".into()],
            None,
            None,
            "non-empty target",
        ),
        (
            "merge of one",
            "entity_merge",
            vec![x.clone()],
            Some(x.clone()),
            None,
            "at least 2 target",
        ),
        ("merge without into", "entity_merge", pair(), None, None, "needs `into`"),
        (
            "into outside targets",
            "entity_merge",
            pair(),
            Some("other".into()),
            None,
            "must be one of the targets",
        ),
        (
            "gate kind without tier",
            "claim_promotion",
            vec![obs_id.clone()],
            None,
            None,
            "needs `tier`",
        ),
        (
            "unknown tier",
            "claim_promotion",
            vec![obs_id.clone()],
            None,
            Some("archangel".into()),
            "unknown tier",
        ),
        (
            "promote what is not here",
            "claim_promotion",
            vec!["no-such-observation".into()],
            None,
            Some("host_signed".into()),
            "not in the local log",
        ),
        (
            "tier on a non-gate kind",
            "entity_merge",
            pair(),
            Some(y.clone()),
            Some("host_signed".into()),
            "only applies to claim_promotion",
        ),
    ] {
        let err = propose(kind, targets, into, tier)
            .err()
            .unwrap_or_else(|| panic!("{label} must be refused"));
        assert!(
            err.to_string().contains(hint),
            "{label}: the refusal must name the fix (P21), got: {err}"
        );
    }
    assert!(
        engine.list_proposals(Some(WS)).expect("list").is_empty(),
        "not one refused proposal may reach the log - the refusal is before the write (P3: what \
         lands is permanent)"
    );

    // The verdict surface refuses on the same terms.
    let good = propose("entity_merge", pair(), Some(y.clone()), None).expect("well-formed");
    for (label, id, decision, hint) in [
        ("unknown decision", good.clone(), "approve", "unknown decision"),
        ("empty proposal id", "  ".to_string(), "merge", "proposal id is required"),
    ] {
        let err = engine
            .review_proposal(
                None,
                id,
                decision.into(),
                None,
                Some("bob".into()),
                VerdictSurface::Console,
            )
            .err()
            .unwrap_or_else(|| panic!("{label} must be refused"));
        assert!(
            err.to_string().contains(hint),
            "{label}: the refusal must name the fix (P21), got: {err}"
        );
    }
    assert_eq!(
        engine.get_proposal(Some(WS), &good).expect("get").expect("proposal").state,
        "open",
        "a refused verdict must leave the proposal exactly where it was"
    );
}

// --- M3.5b: blocking-check monotonicity -------------------------------------------------------

/// guard (proposal-workflow.md Section 6 monotonicity note, Section 13 open decisions; P16/I8):
/// the blocking gate's conclusion must be a function of the event SET, not of the order or
/// partitioning in which the events arrived. The spec asks for this to be verified continuously by
/// a property test rather than argued, because the failure it guards against is silent: a merge
/// that counted as valid on one node and not on another would make canon node-dependent.
///
/// It also pins the direction of change. A proposal whose targets have not arrived yet is `blocked`,
/// and becomes `merged` once they do - fail to pass. The reverse, a merge that later stops counting,
/// is what would break I16, and nothing here can produce it: entities are never removed.
#[test]
fn i8_blocking_check_conclusion_is_arrival_order_independent() {
    // Node A authors the whole story through the real ingest path: the entities, the proposal, the
    // verdict.
    let store_a = Arc::new(InMemoryStore::new());
    let engine_a = Engine::new(store_a.clone(), "host-a", WS);
    let (x, y) = mergeable_pair(&engine_a);
    let p = propose_merge(&engine_a, &[&x, &y], &y, "alice");
    review(&engine_a, &p, "merge", "bob");
    assert_eq!(
        engine_a.get_proposal(Some(WS), &p).unwrap().unwrap().state,
        "merged",
        "the authoring node must see a valid merge"
    );

    let node_a = SyncNode::new(supragnosis_core::NodeIdentity::from_secret_bytes([1u8; 32]));
    node_a.backfill(&*store_a, WS).expect("backfill");
    let all =
        export_delta(&*store_a, WS, &VersionVector::default(), &[WS.to_string()]).expect("export");
    let keys: BTreeMap<String, String> =
        [(node_a.node_id().to_string(), node_a.public_key_hex())].into();

    // Deliver the same set to fresh nodes under different orders and partitions.
    let deliver = |batches: Vec<Vec<_>>, label: &str| -> String {
        let store = Arc::new(InMemoryStore::new());
        let node = SyncNode::new(supragnosis_core::NodeIdentity::from_secret_bytes([9u8; 32]));
        let mut vv = VersionVector::default();
        for b in batches {
            node.apply(&*store, WS, b, &keys, &mut vv)
                .unwrap_or_else(|e| panic!("{label}: {e}"));
        }
        Engine::new(store, "host-x", WS)
            .get_proposal(Some(WS), &p)
            .expect("get")
            .expect("proposal replicated")
            .state
    };

    let mut reversed = all.clone();
    reversed.reverse();
    let one_at_a_time: Vec<Vec<_>> = reversed.iter().map(|e| vec![e.clone()]).collect();

    let whole = deliver(vec![all.clone()], "one batch");
    let backwards = deliver(vec![reversed.clone()], "reversed batch");
    let dribbled = deliver(one_at_a_time, "reversed, one event per batch");

    assert_eq!(whole, "merged", "the full event set is a valid merge");
    assert_eq!(
        (whole.as_str(), backwards.as_str(), dribbled.as_str()),
        ("merged", "merged", "merged"),
        "the conclusion must not depend on arrival order or partitioning"
    );

    // Direction: with the entity observation withheld the targets do not exist, so the same verdict
    // does NOT commit - and the fold says blocked rather than merged. This is the state a partially
    // synced node is in, and it is the safe direction (it can only later become merged).
    let without_entities: Vec<_> =
        all.iter().filter(|e| e.assertions.entities.is_empty()).cloned().collect();
    assert_eq!(
        without_entities.len(),
        all.len() - 1,
        "exactly the entity observation is withheld"
    );
    assert_eq!(
        deliver(vec![without_entities], "targets withheld"),
        "blocked",
        "a merge whose targets are not in the local log must not count as merged"
    );
}

// --- P14 / P3: a re-keyed row is one act, not two ----------------------------------------------

/// guard (P14 one content counts once; P10 a core change comes with a migration path; P3 nothing
/// is deleted): `migrate_legacy_ids` re-creates a pre-formula row under the current id so it can
/// sync again. The predecessor stays, and the live set folds the pair to one act - otherwise an
/// entity's supporting-attestation count doubles, which the corroboration rules read as extra
/// independent support (P2/P18). The successor names its predecessor, a second run changes
/// nothing, and the row now crosses the wire, which the legacy row never does.
///
/// A legacy row carrying proposal events is left as it is. Its id is the proposal's id and the
/// verdict rows name it, so re-keying the opening row reopened a merged proposal with no verdict
/// (P23: a decided proposal stays decided).
#[test]
fn p14_migration_rekeys_an_act_without_duplicating_it() {
    let (store, engine) = engine();
    let prov = |observed_at| Provenance {
        host: "host-a".into(),
        on_behalf_of: Some("ashon".into()),
        workspace: WS.into(),
        source_ref: None,
        observed_at,
        confidence: None,
        trust_tier: TrustTier::default(),
        sync: None,
    };
    // Pre-formula rows: one asserting an entity, and a decided proposal - its opening row and its
    // merge verdict. Simulating the id era is what `migrate` itself keys on: a stored id that no
    // longer matches the current formula.
    let legacy = |id: &str, content: &str, observed_at, assertions| {
        let mut row = Observation::with_assertions(content.into(), prov(observed_at), assertions);
        row.id = id.into();
        store.add_observation(row).unwrap();
    };
    let event = |proposal: &str, event, payload: &str| Assertions {
        proposal_events: vec![supragnosis_core::ProposalEventAssertion {
            proposal: proposal.into(),
            event,
            payload: payload.into(),
        }],
        ..Default::default()
    };
    legacy(
        "legacy-era-entity-id",
        "cozo is the store",
        10,
        Assertions {
            entities: vec![EntityAssertion {
                name: "Cozo".into(),
                kind: Some("Tool".into()),
                description: None,
            }],
            ..Default::default()
        },
    );
    legacy(
        "legacy-era-proposal-id",
        "propose: promote the store note",
        20,
        event(
            "",
            supragnosis_core::ProposalEventKind::Opened,
            r#"{"kind":"claim_promotion","targets":["legacy-era-entity-id"],"tier":"host_signed"}"#,
        ),
    );
    legacy(
        "legacy-era-verdict-id",
        "proposal(merge) legacy-era-proposal-id",
        30,
        event(
            "legacy-era-proposal-id",
            supragnosis_core::ProposalEventKind::Verdict,
            r#"{"decision":"merge","note":null}"#,
        ),
    );
    engine.reproject(Some(WS)).unwrap();

    let state = |e: &Engine| {
        let proposals = e.list_proposals(Some(WS)).unwrap();
        let node = e.graph(Some(WS)).unwrap().nodes.into_iter().find(|n| n.name == "Cozo");
        let p = proposals.iter().map(|p| (p.id.clone(), p.state.clone(), p.verdicts));
        (p.collect::<Vec<_>>(), node.expect("the entity projects").sources)
    };
    let before = state(&engine);
    assert_eq!(
        before,
        (vec![("legacy-era-proposal-id".to_string(), "merged".to_string(), 1)], 1),
        "one merged proposal and one supporting attestation to start with"
    );

    let rep = engine.migrate_legacy_ids(WS).unwrap();
    assert_eq!(
        (rep.migrated, rep.skipped_proposal_events, rep.promotions_left_behind),
        (1, 2, 1)
    );
    engine.reproject(Some(WS)).unwrap();
    assert_eq!(
        state(&engine),
        before,
        "migrating must not turn one act into two, nor reopen a decided proposal - a doubled \
         attestation count reads as independent corroboration (P14, P2/P18)"
    );
    let successor = store
        .all_observations(Some(WS))
        .unwrap()
        .into_iter()
        .find(|o| o.derived_from.contains(&"legacy-era-entity-id".to_string()))
        .expect("the entity row is re-created under the current id, naming its predecessor");
    assert!(
        store.get_observation("legacy-era-entity-id").unwrap().is_some(),
        "the predecessor stays - the successor supersedes it, nothing erases it (P3)"
    );
    assert_eq!(
        engine.migrate_legacy_ids(WS).unwrap().migrated,
        0,
        "a second run changes nothing"
    );

    let node = SyncNode::new(supragnosis_core::NodeIdentity::from_secret_bytes([7u8; 32]));
    node.backfill(store.as_ref(), WS).unwrap();
    let delta = export_delta(store.as_ref(), WS, &VersionVector::default(), &[WS.to_string()])
        .expect("export");
    assert_eq!(
        delta.iter().map(|e| e.content.as_str()).collect::<Vec<_>>(),
        vec![successor.content.as_str()],
        "the successor crosses the wire; the legacy rows never do"
    );
}

// --- P2 / P4: a workspace re-key preserves provenance, a re-ingest would not -------------------

/// guard (principles.md P2 provenance first-class, P4 transaction time, P3 nothing is deleted):
/// `rekey_workspace` re-creates a workspace's knowledge under another name with every attestation
/// copied verbatim - acting host, `on_behalf_of`, `observed_at`, confidence. (The claimed tier is
/// the one exception: it is carried as its pre-strip evaluation, lowered to a merged demotion's
/// grant, not verbatim - see the P18 guards below.)
///
/// The distinction this pins is the whole reason the operation exists. Pushing the same text back
/// through `observe` would look equivalent and is not: the engine stamps its own clock and host, so
/// a "move" done that way rewrites who observed the knowledge and when, and flattens the HLC order
/// that last-write-wins fields are decided by. The re-key is modelled on `migrate_legacy_ids`
/// instead, which re-keys across a change of id formula rather than of workspace.
#[test]
fn p2_a_workspace_rekey_carries_provenance_that_a_reingest_would_restamp() {
    let (store, engine) = engine();
    // Ingest through the real door, then rewrite the stored attestation to an older, other-host act -
    // the state a re-key has to carry rather than overwrite.
    observe(&engine, "the driver depends on the kernel", &["Driver"], vec![]);
    let original = store.all_observations(Some(WS)).unwrap().pop().expect("one row");
    let mut aged = original.clone();
    aged.provenance = vec![Provenance {
        host: "host-b".into(),
        on_behalf_of: Some("ashon".into()),
        workspace: WS.into(),
        source_ref: Some("docs/design.md".into()),
        observed_at: 1_700_000_000_000,
        confidence: Some(0.9),
        trust_tier: TrustTier::default(),
        sync: None,
    }];
    store.add_observation(aged.clone()).unwrap();

    let dry = engine.rekey_workspace(WS, "archive", true).expect("dry run");
    assert_eq!(dry.moved, 1, "the dry run counts the knowledge row");
    assert!(
        store.all_observations(Some("archive")).unwrap().is_empty(),
        "a dry run must write nothing"
    );

    let rep = engine.rekey_workspace(WS, "archive", false).expect("rekey");
    assert_eq!(rep.moved, 1);

    let moved = store.all_observations(Some("archive")).unwrap().pop().expect("re-keyed row");
    assert_eq!(
        moved.content, original.content,
        "content is unchanged - this is a re-key, not an edit"
    );
    assert_ne!(
        moved.id, original.id,
        "the workspace is inside the content address, so the id must differ"
    );
    // The whole attestation SET is carried, not a representative: re-observing the same content
    // absorbed a second attestation onto the row, and a re-key that kept only one would be losing
    // provenance just as surely as a re-ingest does (P3's union, P2's first-class provenance).
    // Found by identity rather than by index - indexing passed only while the fixture host happened
    // to sort first, which is a property of the alphabet, not of the code under test.
    assert_eq!(
        moved.provenance.len(),
        2,
        "both attestations of the source row are carried over"
    );
    assert!(
        moved.provenance.iter().all(|p| p.workspace == "archive"),
        "every carried attestation names the new workspace"
    );
    let p = moved
        .provenance
        .iter()
        .find(|p| p.host == "host-b")
        .expect("the aged attestation is among them");
    assert_eq!(
        (p.host.as_str(), p.on_behalf_of.as_deref(), p.observed_at, p.confidence),
        ("host-b", Some("ashon"), 1_700_000_000_000, Some(0.9)),
        "acting host, principal, transaction time and confidence survive verbatim (P2/P4) - \
         a re-ingest through observe would have stamped this engine's host and clock instead"
    );
    assert!(moved.derived_from.contains(&aged.id), "lineage records where it came from");

    // P3: the original is still there. A re-key adds, it never moves anything away.
    assert!(
        store.get_observation(&aged.id).unwrap().is_some(),
        "the source row must survive - the log is append-only"
    );
    // Idempotent, and the same act is not counted twice in the live set.
    assert_eq!(
        engine.rekey_workspace(WS, "archive", false).unwrap().moved,
        0,
        "a second run moves nothing"
    );
    assert_eq!(
        engine.rekey_workspace(WS, "archive", false).unwrap().already,
        1,
        "it recognises what it already re-keyed"
    );
}

// --- P18: dropping the sync stamp must not raise what a claim evaluates to ----------------------

/// guard (P18 the tier is the receiver's evaluation; resolution.md Section 3): `evaluated_tier`
/// trusts a stamp-less claim at face value on the premise that every stamp-less producer holds the
/// line - the local observe door forces the default tier. Re-key and migration both strip the sync
/// stamp (it signs the old content id and cannot follow), so each must clamp the carried claim to
/// its pre-strip evaluation. Without the clamp, a peer-asserted human_confirmed - correctly
/// evaluating HostSigned while stamped (the sibling guard above) - evaluates HumanConfirmed after
/// one operator CLI act, and from there wins belief selection outright.
#[test]
fn p18_rekey_and_migration_clamp_a_synced_claim_to_its_evaluation() {
    let (store, engine) = engine();
    let stamped_claim = || Provenance {
        host: "peer-host".into(),
        on_behalf_of: Some("mallory".into()),
        workspace: WS.into(),
        source_ref: None,
        observed_at: 100,
        confidence: None,
        trust_tier: TrustTier::HumanConfirmed, // self-declared; stored verbatim per F13
        sync: Some(SyncMeta {
            origin_node: "peer-node".into(),
            origin_seq: 1,
            hlc: Hlc { wall: 100, counter: 0, node: "peer-node".into() },
            signature: "not-verified-here".into(),
            lineage: vec![],
        }),
    };

    // Re-key path.
    let synced = Observation::with_assertions(
        "peer-asserted claim".into(),
        stamped_claim(),
        Assertions::default(),
    );
    store.add_observation(synced).unwrap();
    let rep = engine.rekey_workspace(WS, "archive", false).expect("rekey");
    assert_eq!(rep.moved, 1);
    let moved = store.all_observations(Some("archive")).unwrap().pop().expect("re-keyed row");
    let p = &moved.provenance[0];
    assert!(p.sync.is_none(), "the stamp signs the old content id and cannot follow");
    assert_eq!(
        evaluated_tier(p),
        TrustTier::HostSigned,
        "the claim must evaluate after the re-key exactly as it evaluated before it - \
         dropping the stamp is not a tier promotion"
    );

    // Migration path: the same stamped claim under a fabricated pre-formula id.
    let mut legacy = Observation::with_assertions(
        "legacy stamped claim".into(),
        stamped_claim(),
        Assertions::default(),
    );
    legacy.id = "legacy-era-stamped-id".into();
    store.add_observation(legacy).unwrap();
    assert_eq!(engine.migrate_legacy_ids(WS).unwrap().migrated, 1);
    let migrated = store
        .all_observations(Some(WS))
        .unwrap()
        .into_iter()
        .find(|o| o.derived_from.contains(&"legacy-era-stamped-id".to_string()))
        .expect("migrated row");
    let p = &migrated.provenance[0];
    assert!(p.sync.is_none());
    assert_eq!(
        evaluated_tier(p),
        TrustTier::HostSigned,
        "the migration path holds the same line as the re-key path"
    );
}

/// guard (P18; resolution.md Section 3): a re-key and a migration both re-create a row under a new
/// id, and the gate events do not follow it - a re-key leaves them in the source workspace, and a
/// migrated row's gates name its legacy id. So a grant travels as the clamp or not at all. A merged
/// demotion travels: a row quarantined at Unverified must not evaluate at its claimed tier again
/// because an operator re-keyed it. A promotion does not, and the report counts it: it was a
/// person's act on the old row.
#[test]
fn p18_a_rekey_or_a_migration_carries_a_demotion_not_a_promotion() {
    let gate = |engine: &Engine, kind: &str, target: &str, tier: &str| {
        let pid = engine
            .propose(ProposeInput {
                workspace: None,
                kind: kind.into(),
                targets: vec![target.into()],
                into: None,
                tier: Some(tier.into()),
                rationale: None,
                affected_types: vec![],
                source_ref: None,
                on_behalf_of: None,
            })
            .expect("propose");
        engine
            .review_proposal(None, pid, "merge".into(), None, None, VerdictSurface::Console)
            .expect("console verdict");
    };
    let tier_of = |engine: &Engine, ws: &str, name: &str| {
        let g = engine.graph(Some(ws)).expect("graph");
        g.nodes.iter().find(|n| n.name == name).expect("node").trust_tier
    };
    // Two rows, `cozo` demoted and `redb` promoted, under the given ids; then the tiers they show.
    let fixture = |ids: Option<(&str, &str)>| {
        let (store, engine) = engine();
        let (mut demoted, mut promoted) =
            (kind_obs("cozo", "Tool", 100), kind_obs("redb", "Store", 200));
        if let Some((d, p)) = ids {
            (demoted.id, promoted.id) = (d.into(), p.into()); // a pre-formula id
        }
        let (d, p) = (demoted.id.clone(), promoted.id.clone());
        store.add_observation(demoted).unwrap();
        store.add_observation(promoted).unwrap();
        engine.reproject(Some(WS)).expect("reproject");
        gate(&engine, "claim_demotion", &d, "unverified");
        gate(&engine, "claim_promotion", &p, "human_confirmed");
        assert_eq!(tier_of(&engine, WS, "cozo"), TrustTier::Unverified);
        assert_eq!(tier_of(&engine, WS, "redb"), TrustTier::HumanConfirmed);
        engine
    };
    let after = |engine: &Engine, ws: &str| {
        engine.reproject(Some(ws)).expect("reproject");
        (tier_of(engine, ws, "cozo"), tier_of(engine, ws, "redb"))
    };
    let carried = (TrustTier::Unverified, TrustTier::AgentExtracted);

    let engine = fixture(None);
    let rep = engine.rekey_workspace(WS, "archive", false).expect("rekey");
    assert_eq!((rep.moved, rep.promotions_left_behind), (2, 1));
    assert_eq!(
        after(&engine, "archive"),
        carried,
        "the quarantine follows the row, and the promotion stays with its record in the source"
    );

    let engine = fixture(Some(("legacy-era-cozo", "legacy-era-redb")));
    let rep = engine.migrate_legacy_ids(WS).expect("migrate");
    assert_eq!((rep.migrated, rep.promotions_left_behind), (2, 1));
    assert_eq!(after(&engine, WS), carried, "the migration path holds the same line");
}

/// guard (P3 nothing is hidden, P16 scoped and unscoped reads agree): the live-set door supersedes
/// a re-keyed predecessor only within one workspace (a migration). A re-keyed pair spans two
/// workspaces, and dropping the source row from the workspace=None fold would show the source
/// workspace's entities without the support its own scoped view reports - the unscoped view must
/// be the union of the scoped ones.
#[test]
fn p3_a_rekey_keeps_the_source_row_live_in_the_unscoped_view() {
    let (_store, engine) = engine();
    observe(&engine, "the driver depends on the kernel", &["Driver"], vec![]);
    engine.rekey_workspace(WS, "archive", false).expect("rekey");
    assert_eq!(engine.observation_log(Some(WS), None, None).unwrap().len(), 1);
    assert_eq!(engine.observation_log(Some("archive"), None, None).unwrap().len(), 1);
    assert_eq!(
        engine.observation_log(None, None, None).unwrap().len(),
        2,
        "the unscoped log is the union of the scoped ones - a re-key must not hide the source \
         row from the all-workspaces view while its own workspace still shows it"
    );
}

/// guard (P2 provenance first-class - attribution follows the author): after an absorb the
/// provenance vec is union-sorted by host, so `first()` names whichever host sorts first, and a
/// max over `observed_at` moves forward as attestations accumulate. The proposal view must name
/// the authoring attestation (earliest effective HLC) - the same rule the verdict surface marker
/// and relation provenance already follow.
#[test]
fn p2_proposal_attribution_names_the_authoring_attestation() {
    let (store, engine) = engine();
    let (x, y) = mergeable_pair(&engine);
    let p = propose_merge(&engine, &[&x, &y], &y, "alice");
    let before = engine.list_proposals(Some(WS)).unwrap().pop().expect("one proposal");
    // A second attestation of the same proposal row arrives by absorb: a host that sorts BEFORE
    // the author's, observed LATER. Neither first() nor max(observed_at) may follow it.
    let stored = store.get_observation(&p).unwrap().expect("proposal row");
    let mut copy = stored.clone();
    copy.provenance = vec![Provenance {
        host: "aaa-relay".into(),
        on_behalf_of: Some("mallory".into()),
        workspace: WS.into(),
        source_ref: None,
        observed_at: before.opened_at + 60_000,
        confidence: None,
        trust_tier: TrustTier::default(),
        sync: None,
    }];
    store.add_observation(copy).unwrap();
    let after = engine.list_proposals(Some(WS)).unwrap().pop().expect("still one proposal");
    assert_eq!(
        after.proposer, before.proposer,
        "the proposer is the authoring attestation's principal, not the sort-first host's"
    );
    assert_eq!(
        after.opened_at, before.opened_at,
        "opened_at is the authoring attestation's time and does not move as attestations accumulate"
    );
}

/// guard: a re-key leaves proposal events behind on purpose. Their payloads name SOURCE-workspace
/// entity ids, which cannot exist in the target, so carrying them over would import proposals that
/// are permanently blocked on referential integrity - importing the disease, not the cure.
#[test]
fn p23_a_rekey_does_not_carry_proposal_events_into_the_new_workspace() {
    let (_store, engine) = engine();
    observe(&engine, "one", &["Postgres"], vec![]);
    observe(&engine, "two", &["PostgreSQL"], vec![]);
    let (a, b) = (Entity::make_id(WS, "postgres"), Entity::make_id(WS, "postgresql"));
    engine
        .propose(ProposeInput {
            workspace: None,
            kind: "entity_merge".into(),
            targets: vec![a, b.clone()],
            into: Some(b),
            tier: None,
            rationale: Some("duplicate".into()),
            affected_types: vec![],
            source_ref: None,
            on_behalf_of: Some("ashon".into()),
        })
        .expect("propose");

    let rep = engine.rekey_workspace(WS, "archive", false).expect("rekey");
    assert_eq!(rep.moved, 2, "both knowledge rows move");
    assert_eq!(rep.skipped_proposal_events, 1, "the proposal event stays behind");
    assert!(
        engine.list_proposals(Some("archive")).unwrap().is_empty(),
        "no proposal may arrive in the target - one that did would be blocked forever"
    );
    assert_eq!(
        engine.list_proposals(Some(WS)).unwrap().len(),
        1,
        "and the source keeps its gate history"
    );
}

// --- Principles 3/15: un-merge, the other half of the third gated intent (unmerge.md) -----------

fn propose_merge_because(
    engine: &Engine,
    targets: &[&str],
    into: &str,
    principal: &str,
    why: &str,
) -> String {
    engine
        .propose(ProposeInput {
            workspace: None,
            kind: "entity_merge".into(),
            targets: targets.iter().map(|s| s.to_string()).collect(),
            into: Some(into.into()),
            tier: None,
            rationale: Some(why.into()),
            affected_types: vec![],
            source_ref: None,
            on_behalf_of: Some(principal.into()),
        })
        .expect("propose")
}

fn propose_split(engine: &Engine, merge: &str, principal: &str) -> String {
    engine
        .propose(ProposeInput {
            workspace: None,
            kind: "entity_split".into(),
            targets: vec![merge.into()],
            into: None,
            tier: None,
            rationale: None,
            affected_types: vec![],
            source_ref: None,
            on_behalf_of: Some(principal.into()),
        })
        .expect("propose split")
}

/// guard (Principle 3, unmerge.md Section 3): "un-merge must be possible". A merged entity_merge
/// forwards the folded id onto the canonical one; a merged entity_split stops that edge being
/// contributed, and the two entities are separate again. Nothing is deleted to make that happen -
/// the row was never removed, only filtered - so what comes back is what was there.
#[test]
fn p3_a_merged_split_reverses_the_merge_it_names() {
    let (_store, engine) = engine();
    let (x, y) = mergeable_pair(&engine);

    let before = graph_shape(&engine);
    let merge = propose_merge(&engine, &[&x, &y], &x, "ashon");
    review(&engine, &merge, "merge", "reviewer");

    let merged = engine.graph(Some(WS)).expect("graph");
    assert!(
        !merged.nodes.iter().any(|n| n.id == y),
        "the folded id is gone from the graph while the merge stands"
    );

    let split = propose_split(&engine, &merge, "ashon");
    review(&engine, &split, "merge", "reviewer");

    assert_eq!(
        graph_shape(&engine),
        before,
        "after the split the graph is exactly what it was before the merge - the separated row was \
         filtered, never deleted, so reversing the filter restores it"
    );
}

/// guard (unmerge.md Section 5): the failure this feature could most easily ship with. "Already
/// merged" is derived from the forwarding map, so removing the edge makes the pair a fresh
/// high-similarity candidate and the console would propose re-merging what a human just pulled
/// apart. A split suppresses the SUGGESTION - permanently, and derived from the log so every node
/// with the same log suppresses it.
#[test]
fn p19_a_split_pair_is_never_suggested_again() {
    let (_store, engine) = engine();
    let (x, y) = mergeable_pair(&engine);
    let pair_offered = |e: &Engine| {
        let r = e.curation(Some(WS)).expect("curation");
        r.merge_suggestions
            .iter()
            .any(|s| (s.a == x && s.b == y) || (s.a == y && s.b == x))
            || r.name_variants
                .iter()
                .any(|g| g.members.iter().any(|m| m.id == x) && g.members.iter().any(|m| m.id == y))
    };

    let merge = propose_merge(&engine, &[&x, &y], &x, "ashon");
    review(&engine, &merge, "merge", "reviewer");
    assert!(!pair_offered(&engine), "a merged pair is not a candidate");

    let split = propose_split(&engine, &merge, "ashon");
    review(&engine, &split, "merge", "reviewer");

    assert!(
        !pair_offered(&engine),
        "the pair must stay unsuggested after the split - re-offering it asks the operator to undo \
         the decision they just made, every time they look at the console"
    );
}

/// A clock the test sets before each act, so "authored in the same millisecond" is stated rather
/// than slept for.
struct SetClock(std::sync::atomic::AtomicU64);

impl SetClock {
    fn at(&self, millis: u64) {
        self.0.store(millis, std::sync::atomic::Ordering::SeqCst);
    }
}

impl supragnosis_core::Clock for SetClock {
    fn now_millis(&self) -> supragnosis_core::Timestamp {
        self.0.load(std::sync::atomic::Ordering::SeqCst)
    }
}

/// guard (unmerge.md S5, design-system.md Section 29.23, Principle 16): "Suppression is derived from
/// the log, so nodes with equal logs suppress equally." The split pair and the person's no are folds
/// over the log on every read, with no flag stored, so the claim is about convergence, and the P16
/// suite compared graphs only.
///
/// One log holds six alike-named pairs: one merged then split; one left alone; one a person rejected
/// from the console; one rejected in the same millisecond that named it; one rejected and then
/// observed again later, which lifts the no; and one rejected from the console of a second node.
/// The name ladder carries every one of them - the merge band needs an embedder these nodes lack.
/// The author's report must not change when it stamps its log (a tie keeps the no, so a stamp's
/// counter cannot lift it), and after the second node's reject comes back the whole report must be
/// the same on the author and on fresh nodes given the log whole, reversed, one event at a time,
/// and partitioned with a duplicated batch. A node holding only the entity observations offers
/// every pair, so the equality is not two empty lists agreeing.
#[test]
fn p16_equal_logs_suppress_suggestions_equally() {
    let id = |name: &str| Entity::make_id(WS, name);
    let pair = |a: &str, b: &str| (id(a), id(b));
    let (split_pair, left_alone, rejected) =
        (pair("TrustTier", "Trust Tier"), pair("Port", "Ports"), pair("Graph", "Graphs"));
    let (tied, lifted, remote_no) =
        (pair("Lamp", "Lamps"), pair("Edge", "Edges"), pair("Node", "Nodes"));

    let store_a = Arc::new(InMemoryStore::new());
    let clock_a = Arc::new(SetClock(1_000.into()));
    let engine_a = Engine::new(store_a.clone(), "host-a", WS).with_clock(clock_a.clone());
    for (a, b) in [("TrustTier", "Trust Tier"), ("Port", "Ports"), ("Graph", "Graphs")] {
        observe(&engine_a, &format!("{a} and {b}"), &[a, b], vec![]);
    }
    for (a, b) in [("Edge", "Edges"), ("Node", "Nodes")] {
        observe(&engine_a, &format!("{a} and {b}"), &[a, b], vec![]);
    }
    clock_a.at(1_100);
    let merge = propose_merge(&engine_a, &[&split_pair.0, &split_pair.1], &split_pair.0, "ashon");
    let no = propose_merge(&engine_a, &[&rejected.0, &rejected.1], &rejected.0, "ashon");
    let no_then_news = propose_merge(&engine_a, &[&lifted.0, &lifted.1], &lifted.0, "ashon");
    let theirs = propose_merge(&engine_a, &[&remote_no.0, &remote_no.1], &remote_no.0, "ashon");
    clock_a.at(1_200);
    review(&engine_a, &merge, "merge", "reviewer");
    clock_a.at(1_300);
    let split = propose_split(&engine_a, &merge, "ashon");
    clock_a.at(1_400);
    review(&engine_a, &split, "merge", "reviewer");
    review(&engine_a, &no, "reject", "reviewer");
    review(&engine_a, &no_then_news, "reject", "reviewer");
    // Named, proposed and rejected in one millisecond: the observation is not news after the no.
    clock_a.at(2_000);
    observe(&engine_a, "Lamp and Lamps", &["Lamp", "Lamps"], vec![]);
    let same_ms = propose_merge(&engine_a, &[&tied.0, &tied.1], &tied.0, "ashon");
    review(&engine_a, &same_ms, "reject", "reviewer");
    // Later knowledge about one target is.
    clock_a.at(2_500);
    observe(&engine_a, "edges carry a kind", &["Edge"], vec![]);

    // The ladder is the generator here; the band reports itself unavailable on every node.
    let offered =
        |e: &Engine, (a, b): &(String, String)| {
            e.curation(Some(WS)).expect("curation").name_variants.iter().any(|g| {
                g.members.iter().any(|m| &m.id == a) && g.members.iter().any(|m| &m.id == b)
            })
        };
    let offers = |e: &Engine| {
        [&split_pair, &left_alone, &rejected, &tied, &lifted, &remote_no].map(|p| offered(e, p))
    };
    let report =
        |e: &Engine| serde_json::to_string(&e.curation(Some(WS)).expect("curation")).unwrap();
    //                split  alone  rejected tied   lifted remote
    let everywhere = [false, true, false, false, true, false];

    // The second node's merge waits until it rejects it, which holds the pair back as well.
    assert_eq!(offers(&engine_a), everywhere, "the author's suggestions, unstamped");
    let unstamped = report(&engine_a);
    let node_a = SyncNode::new(supragnosis_core::NodeIdentity::from_secret_bytes([1u8; 32]));
    node_a.backfill(&*store_a, WS).expect("backfill a");
    // A push reprojects after it stamps, so the console reads what this reads.
    engine_a.reproject(Some(WS)).expect("reproject a");
    assert_eq!(report(&engine_a), unstamped, "stamping changes nothing the hold shows");

    // A second node takes the log and casts its own console reject.
    let ours = export_delta(&*store_a, WS, &VersionVector::default(), &[WS.to_string()])
        .expect("export a");
    let node_b = SyncNode::new(supragnosis_core::NodeIdentity::from_secret_bytes([2u8; 32]));
    let keys: BTreeMap<String, String> = [
        (node_a.node_id().to_string(), node_a.public_key_hex()),
        (node_b.node_id().to_string(), node_b.public_key_hex()),
    ]
    .into();
    let store_b = Arc::new(InMemoryStore::new());
    let mut vv_b = VersionVector::default();
    node_b.apply(&*store_b, WS, ours, &keys, &mut vv_b).expect("apply at b");
    let engine_b =
        Engine::new(store_b.clone(), "host-b", WS).with_clock(Arc::new(SetClock(3_000.into())));
    engine_b.reproject(Some(WS)).expect("reproject b");
    review(&engine_b, &theirs, "reject", "reviewer");
    node_b.backfill(&*store_b, WS).expect("backfill b");
    let all = export_delta(&*store_b, WS, &VersionVector::default(), &[WS.to_string()])
        .expect("export b");
    assert_eq!(all.len(), 19, "seven entity observations, six proposals and their six verdicts");

    let mut vv_a = version_vector(&*store_a, WS).expect("vv a");
    node_a.apply(&*store_a, WS, all.clone(), &keys, &mut vv_a).expect("apply at a");
    engine_a.reproject(Some(WS)).expect("reproject a");
    let state = engine_a.get_proposal(Some(WS), &theirs).unwrap().expect("replicated").state;
    assert_eq!(state, "rejected", "the second node's reject reached the author");
    assert_eq!(offers(&engine_a), everywhere, "and holds the pair back here as the person's no");
    let authored = report(&engine_a);

    let deliver = |batches: Vec<Vec<_>>, label: &str| -> Engine {
        let store = Arc::new(InMemoryStore::new());
        let node = SyncNode::new(supragnosis_core::NodeIdentity::from_secret_bytes([9u8; 32]));
        let mut vv = VersionVector::default();
        for b in batches {
            node.apply(&*store, WS, b, &keys, &mut vv)
                .unwrap_or_else(|e| panic!("{label}: {e}"));
        }
        let engine = Engine::new(store, "host-x", WS);
        engine.reproject(Some(WS)).expect("reproject");
        engine
    };

    let mut reversed = all.clone();
    reversed.reverse();
    let (earlier, later) = all.split_at(all.len() / 2);
    let paths = [
        ("one batch", vec![all.clone()]),
        ("reversed batch", vec![reversed.clone()]),
        (
            "reversed, one event per batch",
            reversed.iter().map(|e| vec![e.clone()]).collect(),
        ),
        (
            "the later part, the later part again, then the earlier",
            vec![later.to_vec(), later.to_vec(), earlier.to_vec()],
        ),
    ];
    for (label, batches) in paths {
        let engine = deliver(batches, label);
        assert_eq!(offers(&engine), everywhere, "{label}: the same suggestions");
        assert_eq!(report(&engine), authored, "{label}: equal logs give an equal curation report");
    }

    // Direction: the suppression is the log's doing. With only the entity observations delivered,
    // every pair is an ordinary candidate, and the report differs from the one above.
    let entities_only: Vec<_> =
        all.iter().filter(|e| !e.assertions.entities.is_empty()).cloned().collect();
    assert_eq!(entities_only.len(), 7, "exactly the proposal events are withheld");
    let bare = deliver(vec![entities_only], "entities only");
    assert_eq!(offers(&bare), [true; 6], "without the proposals every pair is offered");
    assert_ne!(report(&bare), authored, "the comparison above is not between two empty reports");
}

/// guard (unmerge.md S9): a repeat split of one resolution is idempotent rather than an error.
/// Reversal is set membership, so once a merge is split, splitting it again - verbatim, which is the
/// same proposal absorbed, or with a reason of its own, which is a second proposal - changes nothing:
/// the graph, the suggestions the split suppresses and every proposal's state read as they did after
/// the first.
#[test]
fn p3_a_repeat_split_changes_nothing() {
    let (_store, engine) = engine();
    let (x, y) = mergeable_pair(&engine);
    let merge = propose_merge(&engine, &[&x, &y], &x, "ashon");
    review(&engine, &merge, "merge", "reviewer");
    let split = propose_split(&engine, &merge, "ashon");
    review(&engine, &split, "merge", "reviewer");
    let read = |e: &Engine| {
        let state = |id: &str| e.get_proposal(Some(WS), id).unwrap().unwrap().state;
        (
            serde_json::to_string(&e.graph(Some(WS)).unwrap()).unwrap(),
            // The suppression set, as the suggestions show it; the rest of the report also counts
            // log rows, which a second proposal adds.
            {
                let c = serde_json::to_value(e.curation(Some(WS)).unwrap()).unwrap();
                let fields = ["merge_suggestions", "name_variants", "name_ladder", "merge_cycles"];
                fields.map(|f| c[f].to_string()).join("\n")
            },
            state(&merge),
            state(&split),
        )
    };
    let after_one = read(&engine);
    assert_eq!((after_one.2.as_str(), after_one.3.as_str()), ("merged", "merged"));

    let verbatim = propose_split(&engine, &merge, "ashon");
    assert_eq!(verbatim, split, "the same split is the same proposal");
    review(&engine, &verbatim, "merge", "reviewer");
    assert_eq!(read(&engine), after_one, "a verbatim repeat changes nothing");

    let second = engine
        .propose(ProposeInput {
            workspace: None,
            kind: "entity_split".into(),
            targets: vec![merge.clone()],
            into: None,
            tier: None,
            rationale: Some("the split, said again".into()),
            affected_types: vec![],
            source_ref: None,
            on_behalf_of: Some("ashon".into()),
        })
        .expect("a second split of the same merge is not an error");
    assert_ne!(second, split);
    review(&engine, &second, "merge", "reviewer");
    let after_two = read(&engine);
    assert_eq!(
        (after_two.0, after_two.1, after_two.2),
        (after_one.0, after_one.1, after_one.2),
        "a second split of a merge already split changes nothing"
    );
}

/// guard (unmerge.md S10, Principle 14): re-opening a reversed resolution verbatim is refused. A
/// proposal is its content, so the identical merge would be the id the split already names - merged
/// and reversed forever. `propose` refuses it and names the fix, a reason that makes the re-merge
/// the different act it is; with one, it opens.
#[test]
fn p14_a_verbatim_reopen_of_a_reversed_merge_is_refused() {
    let (_store, engine) = engine();
    let (x, y) = mergeable_pair(&engine);
    let merge = propose_merge(&engine, &[&x, &y], &x, "ashon");
    review(&engine, &merge, "merge", "reviewer");
    let split = propose_split(&engine, &merge, "ashon");
    review(&engine, &split, "merge", "reviewer");

    let input = |rationale: Option<&str>| ProposeInput {
        workspace: None,
        kind: "entity_merge".into(),
        targets: vec![x.clone(), y.clone()],
        into: Some(x.clone()),
        tier: None,
        rationale: rationale.map(String::from),
        affected_types: vec![],
        source_ref: None,
        on_behalf_of: Some("ashon".into()),
    };
    let refused = engine.propose(input(None)).expect_err("the verbatim re-open is refused");
    let said = refused.to_string();
    assert!(said.contains("already reversed by an entity_split"), "{said}");
    assert!(said.contains("rationale"), "the refusal names the fix: {said}");
    assert_eq!(engine.get_proposal(Some(WS), &merge).unwrap().unwrap().state, "merged");

    let again = engine
        .propose(input(Some("the split read the names wrong")))
        .expect("with a reason");
    assert_ne!(again, merge, "a re-merge with a reason is a proposal of its own");
}

/// guard (Principle 15, unmerge.md Section 7): "both must be reversible". A split is not absorbing -
/// unlike an excision tombstone - so re-merging separated entities is an ordinary new entity_merge
/// and needs no special case. Suppression is of the suggestion, never of the possibility.
#[test]
fn p15_separated_entities_can_be_merged_again() {
    let (_store, engine) = engine();
    let (x, y) = mergeable_pair(&engine);

    let merge = propose_merge(&engine, &[&x, &y], &x, "ashon");
    review(&engine, &merge, "merge", "reviewer");
    let split = propose_split(&engine, &merge, "ashon");
    review(&engine, &split, "merge", "reviewer");

    // A proposal is its content (P14), so the re-merge has to be a distinguishable act - which it
    // is, since a merge after a split has a reason the first one did not.
    let again =
        propose_merge_because(&engine, &[&x, &y], &x, "ashon", "the split read the names wrong");
    review(&engine, &again, "merge", "reviewer");

    let g = engine.graph(Some(WS)).expect("graph");
    assert!(
        !g.nodes.iter().any(|n| n.id == y),
        "the re-merge takes effect: the first split cancelled the first merge, not the pair's \
         eligibility to be merged"
    );
}

/// guard (unmerge.md Section 9): a verdict must correspond to an act. A split naming something that
/// is not a decided entity_merge - absent, another kind, or still open - records its verdict and
/// reaches nothing, exactly as a blocked merge does.
#[test]
fn p23_a_split_of_an_undecided_merge_has_no_commit_effect() {
    let (_store, engine) = engine();
    let (x, y) = mergeable_pair(&engine);
    let merge = propose_merge(&engine, &[&x, &y], &x, "ashon");
    review(&engine, &merge, "merge", "reviewer");

    // A different proposal over the same pair (different rationale, therefore different content and
    // therefore a different id - P14), opened and deliberately never decided.
    let undecided =
        propose_merge_because(&engine, &[&x, &y], &x, "ashon", "a second opinion, never reviewed");
    let split = propose_split(&engine, &undecided, "ashon");

    // Opening it is fine - well-formedness only. The console refuses the VERDICT and says why,
    // rather than letting the caller discover a `blocked` state afterwards; that state is what a
    // replicated verdict from another node lands in, since it never passes through this path.
    let err = engine
        .review_proposal(
            None,
            split.clone(),
            "merge".into(),
            None,
            Some("reviewer".into()),
            VerdictSurface::Console,
        )
        .expect_err("a split of an undecided merge must not commit");
    assert!(
        err.to_string().contains("is not an entity_merge that has been decided"),
        "the refusal names the fix (P21), got: {err}"
    );

    let view = engine.get_proposal(Some(WS), &split).expect("get").expect("view");
    assert_eq!(view.state, "open", "no verdict landed, so it is still open");
    let g = engine.graph(Some(WS)).expect("graph");
    assert!(
        !g.nodes.iter().any(|n| n.id == y),
        "and the real merge still stands - a split that did not commit reverses nothing"
    );
}

/// guard (unmerge.md Section 6, IR1): the two kinds of alias are indistinguishable in the row, so
/// only the derivation tells them apart - a split that removes the wrong ones destroys asserted
/// spellings while looking correct. An asserted spelling of the entity itself must survive the
/// split; a name that arrived because of the merge must not.
#[test]
fn p3_a_split_removes_the_merged_name_and_keeps_the_asserted_spelling() {
    let (_store, engine) = engine();
    // Two spellings of ONE entity (case-normalized to the same id) - IR1's own union.
    observe_named(&engine, "one", "cozo");
    observe_named(&engine, "two", "Cozo");
    // A genuinely different entity, folded in later by a merge.
    observe_named(&engine, "three", "cozodb");
    let other = Entity::make_id(WS, "cozodb");
    let canon = Entity::make_id(WS, "cozo");

    let aliases = |e: &Engine| {
        let mut a = e.get_entity(&canon).unwrap().expect("entity").entity.aliases;
        a.sort();
        a
    };
    // Which of the two spellings wins the representative slot is the M3a policy's call; what
    // matters here is that the loser is an asserted alias and the other entity is not one yet.
    let asserted = aliases(&engine);
    assert_eq!(
        asserted.len(),
        1,
        "the second spelling of the same id is an asserted alias (IR1): {asserted:?}"
    );
    assert!(!asserted.iter().any(|a| a == "cozodb"), "and the other entity is not one yet");

    let merge = propose_merge(&engine, &[other.as_str(), canon.as_str()], &canon, "ashon");
    review(&engine, &merge, "merge", "reviewer");
    assert!(
        aliases(&engine).iter().any(|a| a == "cozodb"),
        "the merge contributes the folded entity's name: {:?}",
        aliases(&engine)
    );

    // The case that can actually go wrong: a re-materialization WHILE the merge stands. The
    // projection collects name candidates through `canon`, so the folded entity's spellings are
    // gathered under the canonical id - if they get written onto the stored row, the split cannot
    // take them back and an asserted-looking alias survives a resolution that no longer exists.
    engine.reproject(Some(WS)).expect("reproject while merged");
    assert!(
        aliases(&engine).iter().any(|a| a == "cozodb"),
        "still contributed after a reproject: {:?}",
        aliases(&engine)
    );
    // And the reason the split can take it back: the contribution lives in the READ, never on the
    // row. A projection that wrote it would leave an asserted-looking alias behind for a resolution
    // that no longer exists, and nothing downstream could tell the two apart.
    assert_eq!(
        _store.get_entity(&canon).unwrap().expect("row").aliases,
        asserted,
        "the stored row carries only IR1's asserted spellings, even while the merge stands"
    );

    let split = propose_split(&engine, &merge, "ashon");
    review(&engine, &split, "merge", "reviewer");

    assert_eq!(
        aliases(&engine),
        asserted,
        "the split takes back exactly what the merge contributed and nothing else - IR1's set is \
         the same size it was, because those spellings were never same-id assertions"
    );
    engine.reproject(Some(WS)).expect("reproject after the split");
    assert_eq!(
        aliases(&engine),
        asserted,
        "and a re-materialization after the split agrees - the row is a function of the log, not \
         of which resolutions happened to stand when it was last written"
    );
    assert!(
        engine.get_entity(&other).unwrap().expect("entity").entity.id == other,
        "and the separated entity answers under its own id again rather than forwarding"
    );
}

/// guard (P23 informative checks, unmerge.md Section 9): a reviewer is shown the blast radius before
/// voting, and what they are shown is the same computation the verdict performs - the preview runs
/// the forwarding fold with the target reversed rather than predicting an outcome, so the two cannot
/// disagree. Here: the relation endpoint that moves back off the canonical id.
#[test]
fn p23_a_split_preview_shows_the_endpoints_that_move_back() {
    let (_store, engine) = engine();
    observe(&engine, "the pair and a neighbour", &["Ent X", "Ent Y", "Ctx"], vec![]);
    // Y is connected to something else, so folding it moves a real edge.
    observe(
        &engine,
        "y sits in ctx",
        &["Ent Y", "Ctx"],
        vec![RelationInput {
            from: "Ent Y".into(),
            to: "Ctx".into(),
            kind: "member_of".into(),
            description: None,
            valid_from: None,
            valid_to: None,
        }],
    );
    let x = Entity::make_id(WS, "Ent X");
    let y = Entity::make_id(WS, "Ent Y");

    let merge = propose_merge(&engine, &[x.as_str(), y.as_str()], &x, "ashon");
    review(&engine, &merge, "merge", "reviewer");
    let split = propose_split(&engine, &merge, "ashon");

    let view = engine.get_proposal(Some(WS), &split).expect("get").expect("view");
    let diff = view.belief_diff.expect("a split has a computable diff");
    assert!(diff.computable, "note: {:?}", diff.note);
    assert!(
        diff.rewired.iter().any(|r| r.kind == "member_of" && r.to_name == "Ent Y"),
        "the endpoint that moves back off the canonical id is named: {:?}",
        diff.rewired
    );

    // And the preview matches what actually happens.
    review(&engine, &split, "merge", "reviewer");
    let g = engine.graph(Some(WS)).expect("graph");
    assert!(
        g.edges.iter().any(|e| e.from == y || e.to == y),
        "after the verdict the edge really does land on the separated entity"
    );
}

/// guard (unmerge.md Section 9): a split whose target cannot be read reports WHY rather than an
/// empty diff - an empty one would read as "changes nothing", which is the opposite of the truth
/// (Principle 5: absence and inability are different states).
#[test]
fn p5_a_split_of_an_unreadable_target_says_so_instead_of_showing_nothing() {
    let (_store, engine) = engine();
    let (x, y) = mergeable_pair(&engine);
    let _ = (x, y);
    let split = propose_split(&engine, "no-such-proposal", "ashon");

    let view = engine.get_proposal(Some(WS), &split).expect("get").expect("view");
    let diff = view.belief_diff.expect("diff");
    assert!(!diff.computable, "an unreadable target is not a computable diff");
    assert!(
        diff.note.as_deref().is_some_and(|n| n.contains("not in the local log")),
        "and the note says which of the reasons it is: {:?}",
        diff.note
    );
}

/// guard (consolidation.md Section 4, C2/C3): the retrieval weight is a fold over the observation set
/// and nothing else, so two stores fed the same observations in opposite orders compute the same
/// weights. This is the property that lets the weight enter the surfaces P16 binds - a ranking that
/// depended on insertion order could only ever live behind the retrieval-aid exemption.
#[test]
fn p16_the_recall_weight_is_the_same_on_any_arrival_order() {
    let read = |forward: bool| {
        let (store, engine) = engine();
        let mut rows = vec![
            kind_obs("cozo", "Tool", 100),
            kind_obs("redb", "Store", 200),
            kind_obs("hlc", "Clock", 300),
        ];
        if !forward {
            rows.reverse();
        }
        for o in rows {
            store.add_observation(o).unwrap();
        }
        engine
            .curation(Some(WS))
            .expect("curation")
            .demotion_candidates
            .iter()
            .map(|w| (w.observation.clone(), w.weight, w.frontier))
            .collect::<Vec<_>>()
    };
    assert_eq!(read(true), read(false), "the weight must not inherit arrival order (P16)");
}

/// guard (consolidation.md C4): no weight is zero. A zero weight is an item that can never surface,
/// which is deletion performed by arithmetic - and P7 requires demoted knowledge to stay reachable
/// by an explicit query. The floor is what keeps "demoted" from quietly meaning "gone".
#[test]
fn p7_the_recall_weight_never_reaches_zero() {
    let (store, engine) = engine();
    for (i, name) in ["a", "b", "c"].iter().enumerate() {
        store.add_observation(kind_obs(name, "Thing", 100 + i as u64)).unwrap();
    }
    let report = engine.curation(Some(WS)).expect("curation");
    assert!(!report.demotion_candidates.is_empty(), "fixture must produce rows");
    for w in &report.demotion_candidates {
        assert!(
            w.weight > 0.0,
            "{} weighs {} - a zero weight is deletion by arithmetic",
            w.observation,
            w.weight
        );
    }
}

/// guard (consolidation.md Section 4.3, P18's unmet "retrieval is trust-weighted" clause): the tier the
/// weight consumes is the receiver's evaluation, so a merged demotion lowers what the observation
/// would recall at. Asserted as a difference across the act rather than as a final state, because
/// "the weight responds to the gate" is a statement about a change (Appendix B.2).
#[test]
fn p18_a_merged_demotion_lowers_the_recall_weight_of_its_target() {
    let (store, engine) = engine();
    store.add_observation(kind_obs("cozo", "Tool", 100)).unwrap();
    let o2 = kind_obs("cozo", "Library", 200);
    let id2 = o2.id.clone();
    store.add_observation(o2).unwrap();

    let weight_of = |id: &str| {
        engine
            .curation(Some(WS))
            .expect("curation")
            .demotion_candidates
            .iter()
            .find(|w| w.observation == id)
            .map(|w| w.weight)
            .expect("target must be reported")
    };
    let before = weight_of(&id2);

    let pid = engine
        .propose(ProposeInput {
            workspace: None,
            kind: "claim_demotion".into(),
            targets: vec![id2.clone()],
            into: None,
            tier: Some("unverified".into()),
            rationale: Some("wrong extraction".into()),
            affected_types: vec![],
            source_ref: None,
            on_behalf_of: None,
        })
        .expect("propose");
    engine
        .review_proposal(None, pid, "merge".into(), None, None, VerdictSurface::Console)
        .expect("verdict");

    let after = weight_of(&id2);
    assert!(
        after < before,
        "a merged demotion must lower the target's retrieval weight (was {before}, now {after})"
    );
}

/// guard (consolidation.md Section 4.2): the frontier is a position in the log's time SPAN, not a
/// rank in its ordering, so observations written at one instant share one position.
///
/// This is the whole difference between the two readings and the reason the span won. A rank would
/// spread the three rows below across the range as if the first were meaningfully older than the
/// third, when nothing happened between them - and for a signal whose job is to say how stale
/// something is, inventing staleness is the error that matters. It is also what makes the term
/// materializable: a span is two numbers per workspace, a rank is one per observation, and the log
/// is immutable so a per-observation value has nowhere to be written (P3).
#[test]
fn p7_observations_written_at_one_instant_share_one_frontier_position() {
    let (store, engine) = engine();
    for name in ["a", "b", "c"] {
        store.add_observation(kind_obs(name, "Thing", 100)).unwrap();
    }
    store.add_observation(kind_obs("later", "Thing", 900)).unwrap();

    let report = engine.curation(Some(WS)).expect("curation");
    let mut burst: Vec<f32> = report
        .demotion_candidates
        .iter()
        .filter(|w| w.frontier < 1.0)
        .map(|w| w.frontier)
        .collect();
    burst.sort_by(|a, b| a.partial_cmp(b).expect("no NaN"));

    assert_eq!(burst.len(), 3, "the three same-instant rows must all be behind the frontier");
    assert!(
        burst.iter().all(|f| *f == burst[0]),
        "rows written at one instant must share one frontier position, not be spread by rank: {burst:?}"
    );
    assert_eq!(burst[0], 0.0, "the oldest instant is the start of the span");
}

// --- crash-recovery.md: the projection catches up with the log after any crash ----------------

/// guard (crash-recovery.md K3/K4; P1, P5): a write interrupted between its append and its
/// projection leaves the log ahead of the graph - "not found" for a fact the log holds. The
/// interruption is simulated the way the sync crate appends: through the `AssertionStore` handle,
/// with nothing projected afterwards. The next engine to open the store repays it before anything
/// reads, repays exactly the workspaces owed, and repaying again changes nothing.
#[test]
fn an_append_whose_projection_never_ran_is_projected_at_the_next_open() {
    let store = Arc::new(InMemoryStore::new());
    let alpha = Entity::make_id(WS, "alpha");
    {
        let crashed = Engine::new(store.clone(), "host-a", WS);
        crashed
            .store()
            .add_observation(kind_obs("alpha", "Service", 100))
            .expect("append");
        // Gone before projecting anything - what SIGKILL, a panic or power loss leaves behind.
    }
    assert!(
        store.get_entity(&alpha).expect("read").is_none(),
        "the log is ahead of the graph"
    );

    let reopened = Engine::new(store.clone(), "host-a", WS);
    assert_eq!(reopened.owed_count().expect("ledger"), 1);
    let recovery = reopened.repay_owed().expect("repay").expect("something was owed");
    assert_eq!(recovery.workspaces, vec![WS.to_string()]);
    assert_eq!(recovery.observations, 1);
    let view = reopened.get_entity(&alpha).expect("read").expect("projected by the recovery");
    assert_eq!(view.entity.canonical_name, "alpha");
    assert_eq!(reopened.owed_count().expect("ledger"), 0, "the recovery cleared what it repaid");
    assert_eq!(reopened.repay_owed().expect("repay again"), None, "a second open owes nothing");
    assert_eq!(reopened.last_recovery(), Some(recovery), "the recovery stays reportable (K5)");
}

/// guard (crash-recovery.md Section 3a, K4): an engine write whose commit fails leaves nothing
/// written. With the store refusing writes - a full disk - an observe and a define_type each return
/// the error, and the log, the graph and the ledger are as they were: there is nothing for the next
/// open to repay, because nothing landed.
#[test]
fn an_engine_write_that_fails_leaves_nothing_written() {
    let inner = Arc::new(InMemoryStore::new());
    let store = Arc::new(InterposedStore { inner: inner.clone(), ..Default::default() });
    let engine = Engine::new(store.clone(), "host-a", WS);
    store.failing.store(true, std::sync::atomic::Ordering::SeqCst);
    let failed = engine.observe(ObserveInput {
        content: "alpha is a service".into(),
        workspace: None,
        source_ref: None,
        confidence: None,
        on_behalf_of: None,
        derived_from: vec![],
        entities: vec![EntityInput {
            name: "alpha".into(),
            kind: Some("Service".into()),
            description: None,
        }],
        relations: vec![RelationInput {
            from: "alpha".into(),
            kind: "depends_on".into(),
            to: "beta".into(),
            description: None,
            valid_from: None,
            valid_to: None,
        }],
    });
    let Err(failed) = failed else {
        panic!("the commit failed, and the observe says so")
    };
    assert!(failed.to_string().contains("no space left on device"), "{failed}");
    let defined = engine.define_type(DefineTypeInput {
        workspace: None,
        defs: vec![TypeDefInput {
            target: TypeTarget::Entity,
            name: "Service".into(),
            description: "a process that answers requests".into(),
        }],
        source_ref: None,
        on_behalf_of: None,
    });
    assert!(defined.is_err(), "a define_type that cannot commit says so");

    assert!(inner.all_observations(None).unwrap().is_empty(), "no row landed");
    assert!(inner.all_entities(None).unwrap().is_empty(), "no entity landed");
    assert!(inner.all_relations(None).unwrap().is_empty(), "no relation landed");
    assert_eq!(engine.owed_count().unwrap(), 0, "and nothing is owed");
}

/// guard (crash-recovery.md K2/K4): a reproject whose write fails leaves the entry for the next
/// open. An append projected after the fact - the way a sync apply writes, through the log alone -
/// owes its projection; with the store refusing projection writes, the reproject that would repay it
/// says it failed and clears nothing. The next engine to open the healthy store repays it.
#[test]
fn a_reproject_that_fails_leaves_its_entry() {
    let inner = Arc::new(InMemoryStore::new());
    let store = Arc::new(InterposedStore { inner: inner.clone(), ..Default::default() });
    let engine = Engine::new(store.clone(), "host-a", WS);
    engine
        .store()
        .add_observation(kind_obs("alpha", "Service", 100))
        .expect("append");
    assert_eq!(engine.owed_count().unwrap(), 1, "the append owes its projection");
    store.failing.store(true, std::sync::atomic::Ordering::SeqCst);
    let Err(failed) = engine.reproject(Some(WS)) else {
        panic!("a reproject that cannot write says so")
    };
    assert!(failed.to_string().contains("no space left on device"), "{failed}");
    let alpha = Entity::make_id(WS, "alpha");
    assert!(inner.get_entity(&alpha).unwrap().is_none(), "nothing was projected");
    assert_eq!(engine.owed_count().unwrap(), 1, "the entry stays");

    store.failing.store(false, std::sync::atomic::Ordering::SeqCst);
    let reopened = Engine::new(inner.clone(), "host-a", WS);
    reopened
        .repay_owed()
        .expect("repay")
        .expect("the failed reproject left it owed");
    assert!(inner.get_entity(&alpha).unwrap().is_some(), "projected at the next open");
    assert_eq!(reopened.owed_count().unwrap(), 0);
}

/// guard (crash-recovery.md Section 3a, K2): an engine write clears no entry, so a sync apply's
/// re-arrival of the very observation an observe writes keeps its entry until a reproject repays
/// it - the clear by id that once covered both is gone. The observe folds its projection from the
/// row as the log holds it after the absorb, so the entity it writes carries both attestations and
/// equals the row a fresh replay writes (IR3).
#[test]
fn an_engine_write_leaves_a_re_arrivals_entry() {
    let input = || ObserveInput {
        content: "alpha depends on beta".into(),
        workspace: None,
        source_ref: None,
        confidence: None,
        on_behalf_of: None,
        derived_from: vec![],
        entities: vec![EntityInput {
            name: "alpha".into(),
            kind: Some("Service".into()),
            description: None,
        }],
        relations: vec![RelationInput {
            from: "alpha".into(),
            kind: "depends_on".into(),
            to: "beta".into(),
            description: None,
            valid_from: None,
            valid_to: None,
        }],
    };
    // The same content observed on another node, delivered here as an apply delivers it.
    let elsewhere = Engine::new(Arc::new(InMemoryStore::new()), "host-b", WS);
    let id = elsewhere.observe(input()).expect("observe elsewhere").observation_id;
    let row = elsewhere.store().get_observation(&id).unwrap().expect("the row");
    let (store, engine) = engine();
    engine.store().add_observation(row).expect("the apply");

    let observed = engine.observe(input()).expect("observe here");
    assert_eq!(observed.observation_id, id, "one content address");
    assert_eq!(
        store.owed_projections().unwrap(),
        vec![(id.clone(), WS.to_string())],
        "the apply's entry stays for the reproject that repays it"
    );
    let alpha = Entity::make_id(WS, "alpha");
    let incremental = store.get_entity(&alpha).unwrap().expect("projected by the observe");
    assert_eq!(
        incremental.provenance.len(),
        2,
        "the row as the log holds it: both attestations"
    );
    let edge = &observed.relations[0];
    let edge_row = |s: &InMemoryStore| {
        s.all_relations(Some(WS))
            .unwrap()
            .into_iter()
            .find(|r| &r.id == edge)
            .expect("the edge")
    };
    assert_eq!(edge_row(&store).attestations.len(), 2, "the edge's support counts both");

    let edge_before = serde_json::to_value(edge_row(&store)).unwrap();
    engine.reproject(Some(WS)).expect("reproject");
    assert_eq!(
        serde_json::to_value(store.get_entity(&alpha).unwrap().unwrap()).unwrap(),
        serde_json::to_value(&incremental).unwrap(),
        "the observe wrote the row a replay writes"
    );
    assert_eq!(serde_json::to_value(edge_row(&store)).unwrap(), edge_before);
    assert_eq!(engine.owed_count().unwrap(), 0, "the reproject repaid it");
}

/// guard (crash-recovery.md Section 3a, IR3): an observe folds its projection from the whole log
/// its commit leaves - the gates included. A console-merged promotion of the observation, synced in
/// before the observation itself, is blocked until its target arrives; the observe that brings the
/// target in must read it as merged, as a replay does, or the entity it writes takes a newer
/// agent-tier kind over the promoted one, and with nothing owed the row stays wrong.
#[test]
fn an_observe_folds_the_gate_that_names_its_row() {
    use supragnosis_core::{ProposalEventAssertion, ProposalEventKind, VERDICT_SURFACE_CONSOLE};
    let (store, engine) = engine();
    let attested = |host: &str, at: u64, source_ref: Option<&str>| Provenance {
        host: host.into(),
        on_behalf_of: None,
        workspace: WS.into(),
        source_ref: source_ref.map(String::from),
        observed_at: at,
        confidence: None,
        trust_tier: TrustTier::default(),
        sync: None,
    };
    let says = |kind: &str| Assertions {
        entities: vec![EntityAssertion {
            name: "alpha".into(),
            kind: Some(kind.into()),
            description: None,
        }],
        ..Default::default()
    };
    // A newer agent-tier kind, and a promotion of the row yet to arrive, merged at a console - all
    // delivered the way an apply delivers them.
    let newer = Observation::with_assertions(
        "alpha is a library".into(),
        attested("host-c", 9_999_999_999_999, None),
        says("Library"),
    );
    store.add_observation(newer).unwrap();
    let target =
        supragnosis_core::observation_content_id(WS, "alpha is a service", &says("Service"));
    let payload = serde_json::json!({
        "kind": "claim_promotion", "targets": [target], "into": null,
        "tier": "human_confirmed", "rationale": "the person checked it", "affected_types": [],
    });
    let opened = Observation::with_assertions(
        "proposal(open)".into(),
        attested("host-b", 1_000, None),
        Assertions {
            proposal_events: vec![ProposalEventAssertion {
                proposal: String::new(),
                event: ProposalEventKind::Opened,
                payload: payload.to_string(),
            }],
            ..Default::default()
        },
    );
    let proposal = opened.id.clone();
    store.add_observation(opened).unwrap();
    store
        .add_observation(Observation::with_assertions(
            format!("proposal(merge) {proposal}"),
            attested("host-b", 2_000, Some(VERDICT_SURFACE_CONSOLE)),
            Assertions {
                proposal_events: vec![ProposalEventAssertion {
                    proposal: proposal.clone(),
                    event: ProposalEventKind::Verdict,
                    payload: r#"{"decision":"merge"}"#.into(),
                }],
                ..Default::default()
            },
        ))
        .unwrap();
    engine.reproject(Some(WS)).unwrap();
    assert_eq!(engine.get_proposal(None, &proposal).unwrap().unwrap().state, "blocked");

    let observed = engine
        .observe(ObserveInput {
            content: "alpha is a service".into(),
            workspace: None,
            source_ref: None,
            confidence: None,
            on_behalf_of: None,
            derived_from: vec![],
            entities: vec![EntityInput {
                name: "alpha".into(),
                kind: Some("Service".into()),
                description: None,
            }],
            relations: vec![],
        })
        .expect("observe");
    assert_eq!(observed.observation_id, target, "the promotion's target");
    assert_eq!(engine.get_proposal(None, &proposal).unwrap().unwrap().state, "merged");
    let alpha = Entity::make_id(WS, "alpha");
    let incremental = store.get_entity(&alpha).unwrap().expect("projected by the observe");
    assert_eq!(
        incremental.kind, "Service",
        "the promoted kind outranks the newer agent-tier one"
    );
    engine.reproject(Some(WS)).unwrap();
    assert_eq!(
        serde_json::to_value(store.get_entity(&alpha).unwrap().unwrap()).unwrap(),
        serde_json::to_value(&incremental).unwrap(),
        "the observe wrote the row a replay writes"
    );
}

/// guard (crash-recovery.md Section 3a, K2): every engine write that completes leaves nothing owed -
/// observe, define_type, propose and review commit their row with its projection and record no
/// entry. That is what makes a non-zero ledger on a running node mean one thing: an append projected
/// after the fact that has not been re-materialized.
#[test]
fn a_completed_write_owes_nothing() {
    let (_store, engine) = engine();
    let (x, y) = mergeable_pair(&engine);
    engine
        .define_type(DefineTypeInput {
            workspace: None,
            defs: vec![TypeDefInput {
                target: TypeTarget::Entity,
                name: "Service".into(),
                description: "a process that answers requests".into(),
            }],
            source_ref: None,
            on_behalf_of: None,
        })
        .expect("define_type");
    let proposal = propose_merge(&engine, &[&x, &y], &x, "alice");
    review(&engine, &proposal, "comment", "bob");
    assert_eq!(engine.owed_count().expect("ledger"), 0);
}

/// guard (crash-recovery.md K2): a reproject clears only the entries it read before it began. While
/// it is between reading the log and writing its first row, an append lands the way a sync apply
/// writes - through the log alone, owing its projection - and the reproject's clear must leave that
/// late entry owed, since the snapshot it projected never held the row. The next reproject repays it.
#[test]
fn a_reproject_leaves_an_entry_that_arrived_while_it_ran() {
    let inner = Arc::new(InMemoryStore::new());
    let store = Arc::new(InterposedStore { inner: inner.clone(), ..Default::default() });
    let engine = Engine::new(store.clone(), "host-a", WS);
    store.add_observation(kind_obs("alpha", "Service", 100)).unwrap();
    let late = kind_obs("beta", "Service", 200);
    let late_id = late.id.clone();
    let appender = inner.clone();
    *store.armed.lock().unwrap() = Some(Box::new(move || {
        appender.add_observation(late).expect("an apply's append");
        let (tx, rx) = std::sync::mpsc::channel();
        let _ = tx.send(());
        rx
    }));

    engine.reproject(Some(WS)).expect("reproject");
    let owed: Vec<String> =
        inner.owed_projections().unwrap().into_iter().map(|(id, _)| id).collect();
    assert_eq!(
        owed,
        std::slice::from_ref(&late_id),
        "the entry that arrived while it ran stays owed"
    );
    assert!(
        inner.get_entity(&Entity::make_id(WS, "beta")).unwrap().is_none(),
        "never projected"
    );

    engine.reproject(Some(WS)).expect("the next one");
    assert!(inner.owed_projections().unwrap().is_empty(), "and the next reproject repays it");
    assert!(inner.get_entity(&Entity::make_id(WS, "beta")).unwrap().is_some());
}

/// guard (crash-recovery.md K2): a reproject repays the workspace it projected and no other - an
/// entry in a workspace it never read is still owed afterwards.
#[test]
fn a_reproject_repays_only_its_own_workspace() {
    let store = Arc::new(InMemoryStore::new());
    let engine = Engine::new(store.clone(), "host-a", WS);
    engine
        .store()
        .add_observation(kind_obs("alpha", "Service", 100))
        .expect("append here");
    let mut elsewhere = kind_obs("beta", "Service", 101);
    elsewhere.provenance[0].workspace = "other".into();
    let elsewhere = Observation::with_assertions(
        elsewhere.content.clone(),
        elsewhere.provenance[0].clone(),
        elsewhere.assertions.clone(),
    );
    engine.store().add_observation(elsewhere).expect("append elsewhere");

    engine.reproject(Some(WS)).expect("reproject ws");
    let owed = store.owed_projections().expect("ledger");
    assert_eq!(owed.len(), 1);
    assert_eq!(owed[0].1, "other");
}

/// Loose ingest (P11, P22): free text alone is a complete observation, an entity named without a
/// kind enters as `Concept`, and a kind the vocabulary has never defined is accepted as written.
/// Nothing about the schema stands between a writer and the log - the escape hatch is the default
/// path, and refinement happens afterwards.
#[test]
fn p22_free_text_alone_is_knowledge_and_no_schema_blocks_ingest() {
    let (store, engine) = engine();
    // Free text, no structured assertion at all.
    engine
        .observe(ObserveInput {
            content: "the nightly batch stalls when the queue backs up".into(),
            workspace: None,
            source_ref: None,
            confidence: None,
            on_behalf_of: None,
            derived_from: vec![],
            entities: vec![],
            relations: vec![],
        })
        .expect("free text alone is an observation");
    assert_eq!(store.all_observations(Some(WS)).expect("log").len(), 1);

    // An untyped entity, and one typed with a kind no define_type ever declared.
    engine
        .observe(ObserveInput {
            content: "the queue is drained by a worker of a kind nobody has named yet".into(),
            workspace: None,
            source_ref: None,
            confidence: None,
            on_behalf_of: None,
            derived_from: vec![],
            entities: vec![
                EntityInput { name: "queue".into(), kind: None, description: None },
                EntityInput {
                    name: "drain worker".into(),
                    kind: Some("NeverDefinedKind".into()),
                    description: None,
                },
            ],
            relations: vec![],
        })
        .expect("no schema blocks ingest");
    let kind = |name: &str| {
        engine
            .get_entity(&Entity::make_id(WS, name))
            .expect("get")
            .expect("entity")
            .entity
            .kind
    };
    assert_eq!(kind("queue"), "Concept", "an untyped entity is a Concept");
    assert_eq!(kind("drain worker"), "NeverDefinedKind", "an undefined kind is kept as written");
}
