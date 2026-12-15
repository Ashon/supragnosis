//! The principle coverage registry - policy as an executable artifact.
//!
//! `principles.md` Appendix B is a review checklist: questions a human is supposed to ask during a
//! PR. That is the same shape of guarantee as a "guarded by <test>" claim with no CI job behind it -
//! it holds exactly as long as someone remembers. This file closes that loop from the other side:
//! every principle must **declare how it is checked**, and the declaration is itself checked.
//!
//! **The unit is the clause, not the principle.** A principle is a conjunction of demands, and
//! filing one verdict per principle hides the demands that are not met behind the ones that are:
//! P2 read as guarded while its headline clause ("at least one attestation, refused at the schema
//! level") was an overdue debt, because two other clauses of P2 had tests. So [`REGISTRY`] carries
//! [`Clause`] rows - what the principle demands, one line each - and the evidence hangs off those.
//!
//! Four evidence states, and the point is that there is no fifth:
//!
//! - [`Evidence::Scenario`] - the clause holds, and these named tests must exist *and run*.
//!   Renaming, deleting, un-`#[test]`ing or `#[ignore]`ing one fails here, so a clause cannot
//!   quietly lose its guard.
//! - [`Evidence::Structural`] - the clause holds by construction rather than by a test (a crate
//!   graph that cannot express the violation, an exhaustive `match` that will not compile). A
//!   reason is mandatory: "structural" without a stated mechanism is just an unchecked clause with
//!   a nicer label.
//! - [`Evidence::Characterized`] - the clause does **not** hold; these running tests pin the
//!   current behavior so that repaying it must rewrite them. Must also name the milestone.
//! - [`Evidence::Deferred`] - the clause is not GUARANTEED: either it does not hold, or it holds
//!   only incidentally and nothing checks it. Must name the milestone
//!   that repays it, so this file and architecture.md Section 14 cannot drift into disagreeing
//!   about what is owed.
//!
//! `Characterized` is the state this registry originally lacked, and its absence is what made the
//! per-principle version comfortable to read: with only three states, a clause pinned by a
//! characterization test had nowhere to go except `Scenario`, where it counted as evidence that the
//! clause was met - the exact opposite of what such a test asserts. Splitting "a test exists" from
//! "the clause holds" is the whole reason the principles page counts tested clauses out of all
//! clauses instead of guarded principles.
//!
//! Adding Principle 24 to `docs/principles.md` breaks [`every_principle_declares_its_evidence`]
//! until someone writes down what it demands and which of the four states each demand is in. That
//! is the whole design: the registry cannot be silently incomplete, which is the failure mode a
//! checklist has by nature.
//!
//! Three couplings make that real, and each was once claimed rather than held:
//!
//! - **To the document.** `docs/principles.md` is embedded and parsed here, so the principle set is
//!   read from the normative text rather than restated as a constant. A constant compared against
//!   the registry in the same file is a tautology - it agrees with itself while the document walks
//!   away. The registry's short name must be the document's own, so renumbering or replacing a
//!   principle cannot leave a row silently standing for the old one.
//! - **To the test runner.** A declared scenario must be a test that actually *runs*: a
//!   `#[test]`/`#[tokio::test]` with no `#[ignore]`. Checking only that `fn <name>` appears
//!   somewhere cannot tell a guard from a dead function - drop the attribute and the guard stops
//!   running while the registry keeps reporting it as evidence.
//! - **To the other design documents.** This registry is not the only place that promises a guard:
//!   architecture.md Section 14 is written in "guarded by <test>" sentences, and the resolution
//!   documents carry test-plan tables. [`design_docs_name_tests_that_run`] holds those to the same
//!   standard, because a promise the registry keeps and a promise beside it breaks is still a
//!   broken promise to whoever reads the documents. And every invariant table those documents
//!   declare is a [`Family`] here, each row with an evidence state, found by shape rather than by
//!   a list someone keeps: [`design_docs_declare_every_invariant`] reads the prefixes off the rows,
//!   and [`every_invariant_declares_its_evidence`] holds each family to the document's numbering.
//!   The coupling once existed for federation alone, after F21 was written with no accounting;
//!   ten other documents had kept invariant tables that nothing read.
//! - **To what each principle says.** A principle is coupled bullet by bullet, not only by name:
//!   [`BULLETS`] maps every Enforcement bullet to the clauses that answer it, and
//!   [`every_enforcement_bullet_answers_to_a_clause`] fails when a bullet has no clause or a clause
//!   answers nothing the document asks.
//!
//! This file deliberately does not re-run those tests - `cargo test` already does. It guards the
//! *map*, and the three couplings above are what keep the map pinned to the territory.

/// How one clause is actually checked today. The first two mean the clause HOLDS; the last two mean
/// it does not, and differ only in whether anything pins the gap.
#[derive(Debug, Clone, Copy)]
enum Evidence {
    /// Enforced, and these tests prove it. Every name must exist AND run (see [`declares`]).
    Scenario(&'static [&'static str]),
    /// Enforced by construction. The reason must name the mechanism that makes violation
    /// unrepresentable, not merely unlikely.
    Structural(&'static str),
    /// **Not enforced.** These tests pin the current non-compliant behavior, so repaying the clause
    /// has to rewrite them - a passing characterization test is a record, not an endorsement
    /// (principle_scenarios.rs says the same in its header). Names must run; the reason must name
    /// the repayment milestone. This is the state that keeps an unmet clause from being filed as
    /// `Scenario` merely because a test mentions it.
    Characterized(&'static [&'static str], &'static str),
    /// **Not guaranteed.** Either the clause does not hold, or it holds only incidentally - no code
    /// violates it today - and nothing checks either way. Both are the same debt here, which is why
    /// there is still no fifth state: an unchecked guarantee is a guarantee on paper, and
    /// [`Evidence::holds`] answers what is assured rather than what happens to be true this week.
    /// Must name the repayment milestone (architecture.md Section 14).
    Deferred(&'static str),
}

impl Evidence {
    /// Whether the clause is **assured** - held by a running test or by construction.
    ///
    /// Not the same as "true today", and the difference is deliberate. A `Deferred` clause may
    /// happen to hold because nothing violates it yet; it is still reported as owed, because what
    /// the registry answers is what the system guarantees rather than what it currently gets away
    /// with. The coverage report exists to keep that distinction visible, since it is the one a
    /// reader is most likely to collapse.
    fn holds(&self) -> bool {
        matches!(self, Evidence::Scenario(_) | Evidence::Structural(_))
    }
}

/// One clause of a principle, and how that specific demand is checked.
///
/// The unit is the clause and not the principle because principles are conjunctions: P2 asks for
/// provenance on every assertion AND for that to be refused at the schema level, and only the first
/// half is true. Filed per principle, the second half disappeared behind the first - the registry
/// reported P2 as guarded while its headline clause was an overdue debt. Per clause there is
/// nowhere for it to hide: it has to be written down and given one of the four states above.
struct Clause {
    /// What the principle demands, in one line. This is the thing the evidence is evidence OF.
    demands: &'static str,
    evidence: Evidence,
}

const fn c(demands: &'static str, evidence: Evidence) -> Clause {
    Clause { demands, evidence }
}

/// The normative document itself, embedded at compile time. The registry is checked against what
/// this text declares, not against a count restated here - so a principle added to the document is
/// a failure in this file until it is given an evidence state.
const PRINCIPLES_DOC: &str = include_str!("../../../docs/principles.md");

/// `docs/federation.md`, embedded for the same reason as the principles document: the invariant set
/// is read from the normative text, so an invariant added there is a failure here until it is given
/// an evidence state. This is the coupling the F axis lacked - `every_principle_declares_its_evidence`
/// parses the principles document only, so F21 could be written into the spec with no accounting at
/// all, and F1..F20 had never been mapped to their guards either. Several of them turned out to be
/// guarded by tests nobody had connected to them (F10 by `bind_guard_enforces_f10`), which is the
/// shape of the debt: not unenforced, unmapped.
const FEDERATION_DOC: &str = include_str!("../../../docs/federation.md");
const PAIRING_DOC: &str = include_str!("../../../docs/pairing.md");

/// One row per `F` invariant of federation.md Section 8, in document order.
///
/// The clause split follows the invariant's own text: where it enumerates demands (F5, F9, F12, F13,
/// F14) they are separate rows, for the reason [`Clause`] gives - a conjunction filed as one verdict
/// reports the met half and hides the other. Where it states a single demand there is one clause.
const FEDERATION_REGISTRY: &[(u8, &[Clause])] = &[
    (1, &[c(
        "sync replicates the observation log, never a projection",
        Evidence::Structural(
            "the wire has no representation for a projection: `PullResp` and `PushReq` carry              `Vec<AttestationEvent>` and nothing else, and there is no serializable entity or              relation row in the sync crate, so sending one is not a thing the codec can express",
        ),
    )]),
    (2, &[c(
        "the content-address id excludes sync metadata, so identical content dedups across nodes",
        Evidence::Scenario(&["cross_node_identical_id_dedups_and_unions", "observation_id_includes_assertions"]),
    )]),
    (3, &[c(
        "apply is verify -> CAS dedup/absorb -> advance VV -> re-project, and trust never gates it",
        Evidence::Scenario(&["apply_verifies_rejects_and_stays_idempotent"]),
    )]),
    (4, &[c(
        "provenance is a monotonic enrichment-ordered union: nothing is removed or overwritten",
        Evidence::Scenario(&[
            "absorb_union_is_order_independent_and_idempotent",
            "absorb_stamp_upgrade_supersedes_unstamped_base",
            "reobservation_absorbs_attestations_and_lineage",
            // The stamp upgrade only removes an unstamped base. Two stamps of one act would both
            // survive it, so one backfill at a time per node is what keeps an act counted once
            // (sync-correctness.md Section 4).
            "two_backfills_at_once_stamp_each_attestation_once",
        ]),
    )]),
    (5, &[
        c(
            "fold-projections converge continuously with the log, ordered by HLC and not by arrival",
            Evidence::Scenario(&["types_fold_orders_by_hlc_not_observed_at"]),
        ),
        c(
            "materialized projections converge at re-materialization, over any exchange order",
            Evidence::Scenario(&["cross_node_reprojection_converges", "two_nodes_converge_under_any_exchange_order"]),
        ),
    ]),
    (6, &[c(
        "an event with a bad signature, unknown origin key or bad bearer token is never applied",
        Evidence::Scenario(&[
            "apply_verifies_rejects_and_stays_idempotent",
            "signature_roundtrip_verifies_and_tamper_fails",
            "wire_auth_rejects_bad_token_and_unshared_workspace",
            // Nor is a body read before its bearer is admitted (sync-correctness.md Section 16).
            "a_request_without_a_credential_is_refused_before_its_body_is_read",
            "an_event_this_release_cannot_decode_is_rejected_alone",
            // A signature in another spelling of the same bytes is a bad signature, not a second
            // attestation (sync-correctness.md Section 7).
            "a_signature_verifies_in_one_spelling_only",
        ]),
    )]),
    (7, &[c(
        "origin_seq is monotonic per (origin, workspace) and apply is hole-tolerant and idempotent",
        Evidence::Scenario(&[
            "seq_continues_after_restart",
            "two_nodes_converge_under_any_exchange_order",
            "attestations_since_filters_by_version_vector",
            // sync-correctness.md Sections 5-6: a seq is issued once per identity, and a rejection
            // holds its stream rather than leaving a hole a later seq skips past for good.
            "a_restored_store_does_not_reissue_a_seq",
            "what_a_peer_holds_of_this_nodes_stream_floors_its_counter",
            "a_rejected_event_holds_its_stream_until_it_is_accepted",
            // Across batches and pages too, and a held stream does not starve the others (Section 11).
            "a_large_surplus_is_pushed_in_batches_and_pulled_in_pages",
            "a_held_stream_does_not_starve_the_others_across_pages",
            // A reservation past the largest seq fails rather than wrap, and a rejection the
            // receiver cannot clear is dropped rather than held (Section 16).
            "a_hosts_stated_seq_cannot_wrap_the_counter",
            "a_rejection_its_receiver_cannot_clear_does_not_hold_its_stream",
            "a_client_reads_which_rejections_hold_as_its_host_applies_them",
        ]),
    )]),
    (8, &[c(
        "HLC is monotonic and totally ordered, and an observation orders by its earliest attestation",
        Evidence::Scenario(&[
            "hlc_is_monotonic_and_merge_lands_after_both",
            "ordering_hlc_takes_earliest_and_falls_back_to_legacy",
            // An observation's HLC is its authoring time whenever it is stamped (Section 3).
            "a_stamp_carries_the_authoring_time_not_the_export_time",
        ]),
    )]),
    (9, &[
        c(
            "only whitelisted workspaces leave the node, filtered before the boundary",
            Evidence::Scenario(&[
                "export_respects_share_list_and_vv",
                // A query is knowledge leaving too (sync-correctness.md Section 9).
                "a_remote_search_does_not_leave_for_an_unshared_workspace",
            ]),
        ),
        c(
            "the server enforces per-node access, and the remote read surface obeys the same list",
            Evidence::Scenario(&[
                "wire_auth_rejects_bad_token_and_unshared_workspace",
                // Per event as well as per request: a peer cannot push for an origin the hub does
                // not grant the workspace (sync-correctness.md Section 8).
                "a_peer_cannot_push_for_an_origin_not_granted_the_workspace",
            ]),
        ),
    ]),
    (10, &[c(
        "the hub listener binds non-loopback only with TLS and something admitted - an allowlisted \
         node or an open invitation",
        Evidence::Scenario(&[
            "bind_guard_enforces_f10",
            "parse_loopback_addr_accepts_loopback_rejects_public",
            // The "TLS enabled" half: the refusal above says nothing about whether the listener
            // that does start actually speaks TLS.
            "tls_listener_serves_https_and_refuses_plaintext",
        ]),
    ), c(
        "a listener that cannot bind leaves the rest of the node serving",
        Evidence::Scenario(&["a_listener_that_cannot_open_leaves_the_node_serving"]),
    ), c(
        "an open invitation counts as an admission",
        Evidence::Scenario(&[
            "a_listener_that_cannot_open_leaves_the_node_serving",
            "an_admission_beside_the_allowlist_passes_the_bind_guard",
        ]),
    )]),
    // A round grew past one small delta exchange in 00aae4e (batched pushes, paged pulls), which
    // was this row's trigger; the two demands it bundles stand apart now.
    (11, &[
        c("a sync round never blocks another tool handler",
          Evidence::Scenario(&["a_sync_round_waiting_on_a_host_blocks_no_other_tool"])),
        c("sync is a pollable task, not a call the agent waits on",
          Evidence::Deferred(
            "M4 remainder - the sync_* tools are ordinary awaited calls, so the caller waits out \
             the round; MCP Tasks are not exposed (federation.md Section 9, architecture.md \
             Section 7)",
          )),
    ]),
    (12, &[
        c(
            "a transport failure is reported as a failure, never as an empty result",
            Evidence::Scenario(&["wire_auth_rejects_bad_token_and_unshared_workspace"]),
        ),
        c(
            "a store failure is reported as a failure, never as empty or converged",
            Evidence::Scenario(&["a_store_failure_is_reported_as_a_failure"]),
        ),
    ]),
    (13, &[
        c(
            "a valid signature proves origin, never that the content is well-formed or true",
            Evidence::Scenario(&["apply_rejects_signed_but_malformed_event"]),
        ),
        c(
            "the effective tier is the receiver's evaluation and never maxes in a remote claim",
            Evidence::Scenario(&["evaluated_tier_caps_remote_claimed"]),
        ),
    ]),
    (14, &[
        c(
            "node_id is derived from the public key and is stable across restarts",
            Evidence::Scenario(&["node_id_derives_from_public_key_and_is_stable"]),
        ),
        c(
            "an empty or default node_id cannot occur: the identity is generated, never configured",
            Evidence::Structural(
                "there is no configuration key for `node_id` - it is derived from a keypair the node generates once, so `localhost` and the empty string are not values the field can take rather than values something checks for",
            ),
        ),
        c(
            "an allowlist entry naming this node is dropped, and the workaround is reported",
            Evidence::Scenario(&[
                "a_node_is_never_its_own_peer_through_either_path",
                "a_node_that_admits_itself_is_reported_and_ignored",
            ]),
        ),
    ]),
    (15, &[c(
        "a replicated verdict_cast applies only after the I9 and I17 checks, HLC-ordered",
        Evidence::Deferred(
            "the verdict fold is pinned by `proposal_open_verdict_fold`, but the cross-node I9/I17              checks are not written - the fold hardcodes the solo self-attested path. Lands with M4              Phase 5 (governance enforcement), which federation.md Phasing already names",
        ),
    )]),
    (16, &[c(
        "the accept gate is the sole commit path to canon, and a verdict is final once causally stable",
        Evidence::Deferred(
            "the gate exists, the log-borne canon policy and the causal-stability watermark do not,              so policy-in-force at a verdict's HLC cannot be computed yet. Lands with M4 Phase 5 -              federation.md 8a says the same about Prop D's premise set",
        ),
    )]),
    (17, &[c(
        "a governance stakeholder is a principal rather than a host, bound by the canon policy",
        Evidence::Deferred(
            "principal identity across nodes rests on the canon policy's principal-to-key binding,              which is M4 Phase 5 work; until then a deployment stays single-principal under the P23              solo exception and the comparison never has two principals to make",
        ),
    )]),
    (18, &[c(
        "in a multi-principal shared workspace a T-Box change passes the accept gate",
        Evidence::Deferred(
            "define_type is ungated working-set last-write-wins today, which the invariant itself              says is tolerable only under the solo exception - and so federated deployment stays              single-principal until the M4 Phase 5 gate exists",
        ),
    )]),
    // F19 bundles three demands. The read tier (remote-viewer.md, v0.4.7) built two of them and was
    // removed in 0.11.0; the user keys it names were remote-server.md step 5, never built.
    (19, &[
        c("the hub human surface's read tier disables every write and answers only within each \
           user's workspace grants",
          Evidence::Deferred(
            "M4 Phase 3.5 - the read tier was removed in 0.11.0 (remote-server.md Section 13), \
             so the hub serves no person. Revisit when a hub serves people again",
          )),
        c("a workspace is served to users only under the spoke's sync+web-read consent",
          Evidence::Deferred(
            "M4 Phase 3.5 - the read tier was removed in 0.11.0 (remote-server.md Section 13), \
             so the hub serves no person. Revisit when a hub serves people again",
          )),
        c("the hub human surface authenticates by enrolled user keys and never accepts an \
           unattributable write",
          Evidence::Deferred(
            "the hub serves no person since 0.11.0 removed the read tier, so nothing \
             unattributable can arrive. Enrolled keys and a write tier are M4 Phase 5 with F20's \
             signed acts. Revisit when a hub serves people again",
          )),
    ]),
    (20, &[c(
        "a recall verdict, a rename's merge and a HumanConfirmed promotion require a principal-signed act",
        Evidence::Deferred(
            "surface markers cap a grant today (`verdict_ceiling_by_surface_marker`), which is the              weaker strength (i) story; client-side user-key signatures over the act bytes are M4              Phase 5 work and nothing pins strength (ii) yet",
        ),
    )]),
    (21, &[
        c(
            "ping reports the authenticated caller's own grants, never the host's inventory",
            Evidence::Scenario(&["ping_answers_with_the_callers_own_grants_and_not_the_hosts_inventory"]),
        ),
        c(
            "a peer's answer may reduce what this node asks of it and never extend the share list",
            Evidence::Scenario(&["routing_narrows_on_a_refusal_and_never_on_ignorance"]),
        ),
        c(
            "the negotiated answer is never written to the observation log",
            Evidence::Scenario(&["routing_on_the_negotiated_map_records_nothing"]),
        ),
        c(
            "an unreachable host yields unknown, never an empty grant set",
            Evidence::Scenario(&["a_failed_check_records_unknown_and_not_an_empty_grant"]),
        ),
        c(
            "a response the map narrowed names the hosts it skipped",
            Evidence::Scenario(&["a_narrowed_round_names_the_hosts_it_skipped"]),
        ),
        c(
            "an answer carries the time it arrived, and only an answer does",
            Evidence::Scenario(&["a_failed_check_records_unknown_and_not_an_empty_grant"]),
        ),
        c(
            "nothing durable is stacked on the map",
            Evidence::Deferred(
                "the half that can be checked - a reader can always date what it acts on - now is. This half is a claim about every future consumer, and the only consumer today re-derives per round rather than caching, so there is nothing yet for a case to catch doing otherwise. Revisit when something wants to keep a routing decision",
            ),
        ),
    ]),
];

// docs/inspector.md Section 9 - the inspector panel (D rows).
const INSPECTOR_REGISTRY: &[(u8, &[Clause])] = &[
    (1, &[c(
        "a contested field is never silenced or folded: the contested block decides first, never consults the baseline, and renders outside any condition",
        // crates/supragnosis-viz/tests/http.rs: a source tripwire on contestedBlock and renderDetail.
        Evidence::Scenario(&["inspector_never_folds_a_contested_belief"]),
    )]),
    (2, &[c(
        "everything the rule silences or folds is one act away on the inspector itself, never on another surface",
        Evidence::Deferred(
            "client-only (viewer.js renderDetail: the scope line, the +N fold, the card link) and the viewer's only \
             guards are source tripwires on escaping and on D1. Revisit when the viewer grows a DOM-level harness or a \
             D1-style tripwire for the fold and the card link",
        ),
    )]),
    (3, &[c(
        "a silenced field is stated once for the scope on the inspector, so silence never reads as absence",
        Evidence::Scenario(&["a_silenced_field_is_said_for_the_scope"]),
    )]),
    (4, &[
        c(
            "the tier the viewer compares is the receiver-evaluated effective tier, never a peer's claimed tier",
            // principle_scenarios.rs: a remote human_confirmed claim reaches graph() as host_signed.
            Evidence::Scenario(&["f13_read_path_evaluates_remote_claim_at_host_signed"]),
        ),
        c(
            "the baseline is computed over the whole loaded /api/graph response, never the legend-filtered subset",
            Evidence::Scenario(&["the_silence_baseline_reads_the_whole_response"]),
        ),
    ]),
    (5, &[
        c(
            "which observations touch a node is decided by the server by canonical id, the same set the projection uses",
            // viz http.rs: the entity filter narrows by graph node id; principle_scenarios.rs: explain's
            // supporting set equals the filtered log.
            Evidence::Scenario(&[
                "viz_serves_observation_log_and_explain",
                "explain_matches_projection_and_surfaces_competitors",
            ]),
        ),
        c(
            "which asserted relations involve the node comes from canonical endpoint ids on RelationRef, never from matching spellings",
            Evidence::Deferred(
                "Section 8 step 3 is unbuilt: `RelationRef` still carries only from/type/to spellings, so the viewer \
                 has nothing to match on but names. Revisit when step 3 adds the two endpoint ids, with a test that a \
                 merged-away spelling resolves",
            ),
        ),
    ]),
    (6, &[
        c(
            "the MCP tool surface is a pinned contract, so a rendering change cannot touch a tool unnoticed",
            // mcp_surface.rs: tools/list must equal tests/fixtures/tools.json.
            Evidence::Scenario(&["the_tool_list_is_the_pinned_contract"]),
        ),
        c(
            "no field of /api/graph, /api/explain or /api/observations is removed or narrowed",
            Evidence::Scenario(&["the_viewer_api_keeps_its_fields"]),
        ),
    ]),
    (7, &[
        c(
            "esc() escapes <, &, > and both quotes, and the html tag sends every non-markup interpolation through it",
            Evidence::Scenario(&["viz_source_escapes_untrusted_names"]),
        ),
        c(
            "every HTML sink takes an html tagged template or a plain literal, with no no-unsanitized disable comment",
            Evidence::Scenario(&["every_html_sink_takes_an_html_template"]),
        ),
    ]),
];

// docs/dreaming.md Section 11 - idle consolidation by a model, behind the gate (DR rows).
const DREAMING_REGISTRY: &[(u8, &[Clause])] = &[
    (1, &[c(
        "a dream writes nothing to the log; its propose writes a node-local draft, and only the person's publish or accept in the console enters the log",
        Evidence::Deferred(
            "dreaming.md is specified, not built. Revisit when its Section 12 step 2 lands and \
             the tests Section 14 describes for this row run",
        ),
    )]),
    (2, &[c(
        "a verdict or withdrawal event every attestation of which carries surface:dream decides nothing in the fold, however it reached the log",
        Evidence::Deferred(
            "dreaming.md is specified, not built. Revisit when its Section 12 step 2 lands and \
             the tests Section 14 describes for this row run",
        ),
    )]),
    (3, &[c(
        "a dream drafts only entity_merge, entity_split and claim_demotion, each with evidence and a confidence that become derived_from and confidence, and a demotion draft asks for a tier below every target's current one",
        Evidence::Deferred(
            "dreaming.md is specified, not built. Revisit when its Section 12 step 2 lands and \
             the tests Section 14 describes for this row run",
        ),
    )]),
    (4, &[c(
        "merged gate events on a target apply in HLC order, each from the tier the previous left - a demotion min, a promotion max, the grant min(requested, ceiling) - and the belief diff uses the same function",
        Evidence::Scenario(&[
            "p16_gate_events_apply_in_verdict_order_from_the_tier_each_left",
            "p18_a_merged_demotion_never_raises_its_target",
            "p18_a_merged_promotion_never_lowers_its_target",
            "p23_the_belief_diff_shows_what_the_merge_will_grant",
        ]),
    )]),
    (5, &[c(
        "a published dream draft is engine-stamped surface:dream at the lowest tier on behalf of the configured operator, and this node counts as its own dream's only what carries the marker with this node as the acting host",
        Evidence::Deferred(
            "dreaming.md is specified, not built. Revisit when its Section 12 step 2 lands and \
             the tests Section 14 describes for this row run",
        ),
    )]),
    (6, &[c(
        "a dream session is bound to the workspace of its first request; other workspaces, star, and ids outside it answer as refused or absent for the rest of the session",
        Evidence::Deferred(
            "dreaming.md is specified, not built. Revisit when its Section 12 step 2 lands and \
             the tests Section 14 describes for this row run",
        ),
    )]),
    (7, &[c(
        "at most the cap of dream items wait on a node, and a draft equal to a pending draft or an open or merged proposal, or matching a no of the person's with no change since, is refused, as is a publish equal to an existing proposal",
        Evidence::Deferred(
            "dreaming.md is specified, not built. Revisit when its Section 12 step 2 lands and \
             the tests Section 14 describes for this row run",
        ),
    )]),
    (8, &[c(
        "a dream run calls no model when the frontier is unchanged, the person worked in the last 15 minutes, a scheduled run is more than three hours late, or the cap is full",
        Evidence::Deferred(
            "dreaming.md is specified, not built. Revisit when its Section 12 step 4 lands and \
             the tests Section 14 describes for this row run",
        ),
    )]),
    (9, &[c(
        "a dream session has no tool but the dream surface, and the run sends nothing from the knowledge until mcp_status shows only the dream bridge and its tools and the init event shows exactly the dream tools and only built-in plugins",
        Evidence::Deferred(
            "dreaming.md is specified, not built. Revisit when its Section 12 step 4 lands and \
             the tests Section 14 describes for this row run",
        ),
    )]),
    (10, &[c(
        "a dream run never opens the store, and the dream surface exists only on loopback, with authentication on, and only while dream.toml and its credential exist, read on every request",
        Evidence::Deferred(
            "dreaming.md is specified, not built. Revisit when its Section 12 step 2 lands and \
             the tests Section 14 describes for this row run",
        ),
    )]),
];

// docs/design-system.md Section 13 - one look, one set of parts, a map that shows who said it (U rows).
const DESIGN_SYSTEM_REGISTRY: &[(u8, &[Clause])] = &[
    (1, &[c(
        "every console write - its verdicts and the acts that write - reports its outcome where it was made: what was done, the server's reason for a refusal, or that nothing changed",
        // crates/supragnosis-viz/tests/http.rs: a source tripwire that names the console's writes and
        // requires each to go through consoleWrite, which reports every branch.
        Evidence::Scenario(&["every_console_write_reports_its_outcome"]),
    )]),
    (2, &[c(
        "the map draws a node's trust from its effective tier, never a claimed one; the legend states what the ring reads, and a scope of one tier draws no rings and states the tier",
        // crates/supragnosis-viz/tests/http.rs: the ring reads n.trust_tier and the scope's
        // uniformity over every loaded node, and the legend says what a ring reads.
        Evidence::Scenario(&["the_map_rings_read_the_effective_tier"]),
    )]),
    (3, &[c(
        "a contested node is marked wherever it is drawn, at every zoom, label and focus state, and the status bar counts the loaded scope's contested nodes whatever the legend hides",
        // crates/supragnosis-viz/tests/http.rs: the badge pass at full strength, the count over
        // every loaded node.
        Evidence::Scenario(&["a_contested_node_is_marked_and_counted_whatever_hides_it"]),
    )]),
    (4, &[c(
        "on the Review page a decision control appears only with its item's diff and checks on screen and decides that item alone; every open proposal is listed, and a generated candidate is left out only when its diff is computable and empty",
        // crates/supragnosis-viz/tests/http.rs: reviewDecide's guards; review.rs:
        // a Decided item's reverse is read with its diff before it acts (Section 29.3).
        Evidence::Scenario(&[
            "a_review_decision_takes_one_item_with_its_diff_on_screen",
            "every_reverse_is_on_its_decided_item",
        ]),
    )]),
    (5, &[c(
        "dream drafts are listed apart from published proposals and marked as this node's; only the person's act publishes or accepts one",
        Evidence::Deferred(
            "the Review page is built and dream drafts are not yet made. Revisit when dreaming.md \
             Section 12 step 5 lands, with the drafts in the Review page",
        ),
    )]),
    (6, &[c(
        "the viewer's search answers with the engine's ranking and mode label, entity hits are canonical, and the MCP surface is unchanged",
        // crates/supragnosis-viz/tests/http.rs: the local path and the bar. The read tier's merge
        // over a reader's grants went with the tier in 0.11.0 (remote-server.md Section 13).
        Evidence::Scenario(&[
            "the_viewer_search_answers_with_canonical_hits",
            "the_search_bar_lights_only_what_the_engine_answered",
        ]),
    )]),
    (7, &[c(
        "the viewer, the settings page and the landing give every token they share one value, and every text token meets 4.5:1 on every surface token",
        // crates/supragnosis-viz/tests/design_tokens.rs: reads the three :root blocks.
        Evidence::Scenario(&[
            "the_surfaces_share_one_token_set",
            "every_text_token_meets_4_5_on_every_surface",
        ]),
    ), c(
        "each of the three stylesheets declares every custom property it reads, in any of its rules",
        // crates/supragnosis-viz/tests/design_tokens.rs: every var() of the three stylesheets.
        Evidence::Scenario(&["every_token_a_stylesheet_reads_is_declared"]),
    ), c(
        "every text token meets APCA Lc 60 on every surface token and the body token Lc 75, a signal drawn as text takes its -ink token and gold --gold-ink, the brand gold is one gold in both appearances, and text on a pill's tint meets the same floor over it",
        // crates/supragnosis-viz/tests/design_tokens.rs: APCA 0.0.98G over the three :root blocks,
        // every color property of the four stylesheets, and each pill's tint laid on the panels.
        Evidence::Scenario(&[
            "every_text_token_reads_on_every_surface_by_apca",
            "a_signal_drawn_as_text_takes_its_ink",
            "the_brand_gold_is_one_gold",
            "text_on_a_pill_reads_over_its_tint",
        ]),
    )]),
    (8, &[c(
        "a status pill is absent only for a known zero or a feature this node does not have set up; unavailable, refused and unknown are drawn as states",
        // crates/supragnosis-viz/tests/http.rs: the sync pill hides only where sync is not
        // configured, and draws "unavailable".
        Evidence::Scenario(&["a_pill_is_absent_only_for_a_known_zero_or_nothing_set_up"]),
    )]),
    (9, &[c(
        "the viewer, the Settings page and the landing draw no border, outline or ring-shaped shadow except where the line carries a fact: keyboard focus, a legend swatch of a line the map draws, a superseded relation, a contested value, a control's own glyph, or under Increase Contrast a control's edge",
        // crates/supragnosis-viz/tests/design_tokens.rs: the three stylesheets' rules, and the borders
        // the viewer's script sets.
        Evidence::Scenario(&["no_border_draws_an_area"]),
    )]),
    (10, &[c(
        "the landing's stage draws the viewer's marks with the viewer's meanings - type color by the viewer's functions, gold ring human confirmed, coral badge contested, the viewer's neutral line, every other color a landing token - the second machine draws every ring and badge the first does, each scene ends within five seconds and rests, reduced motion draws resting frames, and each step says its scene in words",
        // crates/supragnosis-viz/tests/landing.rs: site/stage.js read beside viewer.js, the landing's
        // stylesheet and its page.
        Evidence::Scenario(&["the_stage_draws_the_viewers_marks"]),
    )]),
    (11, &[c(
        "every face a surface names first in its reading or identifier stack ships with that surface and is served from its own origin, no surface fetches a font from another host, and the three surfaces name the same stacks",
        // crates/supragnosis-viz/tests/design_tokens.rs: the stacks, the files each surface names
        // and ships, the two policies, no font host, and the map's label faces.
        Evidence::Scenario(&["every_face_ships_with_its_surface"]),
    )]),
    (12, &[c(
        "the principles page states only what the code states: ledger, counts and clause lists written from the registry, every principle and every Appendix A row present, every case naming held clauses and replayed or held by their tests, and the script taking every behavior value from the cases and naming no trust tier",
        // engine tests: the page's regions rewritten from this registry, its figures' cases and
        // clause spans, and the engine replaying every case marked replay; viz tests: the script
        // names no trust tier.
        Evidence::Scenario(&[
            "the_principles_page_reads_the_registry",
            "the_principles_page_shows_held_clauses_as_held_and_owed_ones_as_owed",
            "every_principles_page_case_marked_replay_is_the_engines_answer",
            "the_principles_page_draws_the_viewers_marks",
        ]),
    )]),
    (13, &[c(
        "the principles page never draws an owed clause as working: every owed beat or branch names a clause the registry does not hold and is drawn owed, and every tension's owed tag is derived from its clauses",
        // every data-owed span names an owed clause and every data-clause span a held one, and each
        // tension's owed tag follows the clauses it rests on; the page's owed mark is its own.
        Evidence::Scenario(&[
            "the_principles_page_shows_held_clauses_as_held_and_owed_ones_as_owed",
            "the_principles_page_draws_the_viewers_marks",
        ]),
    )]),
    (14, &[c(
        "the principles page draws the viewer's marks with the viewer's meanings and its own marks as its own, each demo and scene plays at most once on its own, can be stopped and rests, reduced motion draws resting frames, canvases are hidden, captions are announced only after the reader acts, and no script draws no empty frame",
        // crates/supragnosis-viz/tests/principles.rs, design_tokens.rs: the script read beside the
        // viewer's and the landing's stylesheet, the page's canvases and beats, its fonts and lines.
        Evidence::Scenario(&[
            "the_principles_page_draws_the_viewers_marks",
            "the_principles_page_plays_once_can_stop_and_rests",
            "every_face_ships_with_its_surface",
            "no_border_draws_an_area",
        ]),
    )]),
    (15, &[c(
        "the viewer's search says how each hit was reached and over what scope: word matches grouped apart from meaning and neighbor hits in the engine's order, the scope named, no row chosen before the person moves, and an empty scope offering the wider one with its count",
        // http.rs reads each hit's `reached`; screens.rs reads the bar's groups, scope and choice.
        Evidence::Scenario(&[
            "every_viewer_search_hit_says_how_it_was_reached",
            "search_chooses_nothing_until_the_person_moves",
            "search_groups_hits_by_how_they_were_reached",
        ]),
    )]),
    (16, &[c(
        "no type color reads as a signal: the band stands 25 degrees of OKLCH hue from the signal tokens at lightness 0.62 or more and 5.5:1 on the ground, its tones measured apart, up to eight types take eight hues, relation kinds draw no color, and every copy of the band is the viewer's",
        // crates/supragnosis-viz/tests/type_band.rs measures the band from the viewer's values and
        // the viewer's tokens; landing.rs and principles.rs hold the two copies to it.
        Evidence::Scenario(&[
            "the_type_band_is_never_a_signal",
            "every_category_color_comes_from_the_band",
            "the_stage_draws_the_viewers_marks",
            "the_principles_page_draws_the_viewers_marks",
        ]),
    )]),
    (17, &[c(
        "no line a person reads first spells a system identifier: tiers by their legend names, and every proposal kind and event with a sentence and no hash id",
        // crates/supragnosis-viz/tests/words.rs: every interpolation of a tier goes through tierName,
        // a row the page cannot phrase says so, and the viewer's words cover every kind, event and
        // decision the server sends on a row.
        // review.rs: Decided's titles from the server's labels and its outcomes in words.
        Evidence::Scenario(&[
            "a_tier_is_named_never_spelled",
            "every_proposal_event_has_a_sentence",
            "a_proposal_row_it_cannot_phrase_says_so",
            "decided_says_what_was_decided",
        ]),
    ), c(
        "each observation row with a who-line naming tier, who and when and the map's ring for its tier, and one name for one place",
        // words.rs reads the Log's rows; the app's tests read Setup's one name.
        Evidence::Scenario(&[
            "every_log_row_says_who_and_when",
            "the_setup_page_says_what_is_true_and_how_far_it_is",
        ]),
    )]),
    (18, &[c(
        "settling a contested value says why the shown value is shown, offers every value the same act at the same weight, says what it does before it is cast - the source it moves, every entity whose ring it moves and what else that source states, from the engine's diff and checks, with no act and no Undo before that diff is read - lets the person choose the source, is undone by the reverse gated events the log keeps, and is filed in the workspace of the observation it changes",
        // settle.rs reads the block, the ask and the acts; http.rs casts them over the socket and reads
        // the preview's reach, sources and two-act diff (design-system.md Section 29.2).
        Evidence::Scenario(&[
            "settling_a_contested_value_says_why_asks_once_and_can_be_undone",
            "a_confirmation_says_what_it_confirms",
            "viz_resolve_files_in_the_observations_workspace_and_can_be_undone",
            "a_settle_preview_names_the_source_and_its_reach",
        ]),
    )]),
    (19, &[c(
        "the viewer's View toggles are switches that say their state, its legend chips say whether they are pressed, its workspace chips are one radio group, its page declares its language and names the map, and the app's dialogs hold focus",
        // crates/supragnosis-viz/tests/controls.rs and app/src/page_tests.rs: the helpers and their callers.
        Evidence::Scenario(&["the_viewers_controls_say_what_they_are", "the_app_pages_dialogs_hold_focus"]),
    ), c(
        "every control on every surface names itself, is the kind its act is and exposes its state; deciding keys act only in their region and the view's single keys can be turned off; targets are 28 pixels on the tools and 44 under a coarse pointer, 24 and 28 on the site; nothing but a focusable code block scrolls sideways at 320 pixels",
        Evidence::Deferred(
            "built by design-system.md Section 14 steps 12-19 and held in parts by source checks; \
             nothing presses every control in a browser. Revisit when a browser scenario presses \
             every control at 1440 and 390 pixels",
        ),
    )]),
    (20, &[c(
        "on the local console the status bar always holds the way to Review with one count over tie-only contested items, and follow never changes the scope, the selection or the open sheet",
        // places.rs: Review's entry and Needs you, follow, and the first view; http.rs: where
        // /api/surface says the first view opens; review.rs: the count with contested definitions in
        // it (Section 29.3); place.rs: follow waiting while the map is in use, and a selection a
        // merge folds or a scope leaves (Section 29.4).
        Evidence::Scenario(&[
            "review_is_always_in_the_status_bar_with_one_count",
            "one_count_covers_all_of_needs_you",
            "follow_waits_while_the_map_is_in_use",
            "a_selection_that_leaves_is_followed_or_named",
            "follow_frames_what_is_in_scope_and_notes_the_rest",
            "the_first_view_opens_where_the_knowledge_is",
            "the_surface_says_where_the_first_view_opens",
        ]),
    )]),
    (21, &[c(
        "every font size the viewer and the app's pages draw is one of six steps through a rem token, running text and control labels at 13 or more and nothing under 11, the map's labels scaling with the root, the app's menu setting the root's size and keeping it, and no text cut short but where focus or a press shows it whole",
        // crates/supragnosis-viz/tests/type_scale.rs reads the three stylesheets and the map's
        // label sizes; the app's tests read View's text size items and the script that applies it.
        Evidence::Scenario(&[
            "every_font_size_is_a_token_in_rem",
            "text_and_control_labels_are_body_size",
            "the_maps_labels_scale_with_the_root",
            "cut_text_can_be_read_whole",
            "view_sets_the_root_text_size",
        ]),
    )]),
    (22, &[c(
        "every corner is a radius token, none or a dot's circle, an inner radius is the outer less the space between, pills and large controls are capsules, one row's controls share a size, and checkboxes, radios and switches take the accent",
        // crates/supragnosis-viz/tests/shapes.rs: every radius of five stylesheets, the large acts
        // and the pills, and the rows held at 28 and a finger's 44.
        Evidence::Scenario(&[
            "every_corner_is_a_radius_token",
            "large_acts_are_capsules_and_their_rows_share_a_size",
            "targets_reach_28_and_44_under_a_finger",
        ]),
    ), c(
        "no line is dashed or dotted, on a page or on a canvas, and trust's rings are told by weight",
        // crates/supragnosis-viz/tests/design_tokens.rs: the four stylesheets and the three scripts
        // that draw, and the viewer's rings and their swatches.
        Evidence::Scenario(&["lines_are_thin_and_solid"]),
    )]),
    (23, &[c(
        "under Increase Contrast every text token takes the next stronger one, controls draw a 3:1 edge and the focus ring is 3 pixels; under forced colors the map redraws in system colors and keeps every mark",
        // crates/supragnosis-viz/tests/design_tokens.rs: each stylesheet's Increase Contrast block
        // and the map's forced-colors palette.
        Evidence::Scenario(&["increase_contrast_and_forced_colors_are_heard"]),
    )]),
    (24, &[c(
        "the map's window offers List, a table of the entities the map draws in its scope, filters and working set, starting by type and name and sorted by any column, each row naming type, trust, relations and workspace, marked when contested, and selecting its node, and the canvas's name says what it draws and that List holds it",
        // crates/supragnosis-viz/tests/list.rs: the button, the rows, the columns, the selection,
        // Esc, the filters and the canvas's name.
        Evidence::Scenario(&["the_map_has_a_list"]),
    )]),
    (25, &[c(
        "a tooltip holds a name and its key and nothing a person needs to act, written through one helper at most five words before its key, and what a control does is said on the screen",
        // crates/supragnosis-viz/tests/tooltips.rs: every tooltip of the markup and the script, and
        // View's and the search's words on the screen.
        Evidence::Scenario(&[
            "a_tooltip_names_and_explains_nothing",
            "view_and_search_say_what_they_do_on_the_screen",
        ]),
    )]),
    (26, &[c(
        "the title bar names the place on screen, never the product: the filters toggle and the scope's name leading and the search trailing on the Graph page, the way back to the Graph leading on every other page with Esc and Cmd+[, no other navigation, one bar on every page with the star first, and in the app it drags the window from anywhere but its controls and clears the traffic lights only while they are shown",
        // crates/supragnosis-viz/tests/titlebar.rs: the viewer's bar, the app pages' bars, and the
        // star and the leading group's rules the app's stylesheet shares with the viewer's;
        // app/src/page_tests.rs: the drag region the shell gives every page's header.
        Evidence::Scenario(&[
            "the_viewer_title_bar_is_a_mac_toolbar",
            "the_app_pages_go_back_to_the_graph",
            // place.rs: the way back goes to the graph as it was left (Section 29.4).
            "the_way_back_goes_back_to_it",
            "every_page_has_one_title_bar",
            "the_title_bar_drags_the_window_but_not_its_controls",
            "the_title_bar_clears_the_lights_only_while_they_are_shown",
        ]),
    )]),
    (27, &[c(
        "the viewer, the Settings page and Setup follow the system's appearance with none of their own: light values meet U7's floors, the light band keeps every slot and meets U16's rules on the light ground, no color is drawn outside the tokens, and the map redraws when the appearance changes",
        // design_tokens.rs reads each light :root and every color outside the tokens; type_band.rs
        // measures the light band and reads the map's light palette and its redraw.
        Evidence::Scenario(&[
            "the_light_appearance_meets_the_same_floors",
            "no_color_is_drawn_outside_the_tokens",
            "the_light_band_is_never_a_signal",
        ]),
    )]),
    (28, &[c(
        "drawing never moves the layout: a pan, zoom, hover, highlight or selection redraws without a simulation step, and a layout at rest visits no pair",
        // crates/supragnosis-viz/tests/scale.rs reads draw, simWarm, stepSim and animating.
        Evidence::Scenario(&["drawing_never_moves_the_layout"]),
    )]),
    (29, &[c(
        "the layout's forces come from grids: pair by pair within a node's own and the adjacent cells, per cell beyond them out to the repulsion's range, and region pushes only between regions in reach",
        // scale.rs reads stepSim, binGrid and nodeById; the accuracy was measured once, in a browser,
        // from one position on 2,000 nodes (Section 26.4).
        Evidence::Scenario(&["near_forces_come_from_a_grid"]),
    )]),
    (30, &[c(
        "what the map draws follows the screen: culled outside the window, a node's detail following its radius on screen continuously, eased in 32 steps, one path per look, and names by a per-cell budget",
        // scale.rs reads draw, ease, stepped, labelGrid and zoomAt.
        Evidence::Scenario(&["what_the_map_draws_follows_the_screen"]),
    )]),
    (31, &[c(
        "at 10,000 entities the map pans and zooms within 16.7 ms at p95 and shows its first picture within 10 seconds on the reference Mac in Chrome and WebKit",
        Evidence::Deferred(
            "a timing on one Mac, measured by scenarios/web/bench/canvas.mjs (Section 26.1), which CI does not run - shared runners make frame times noise. Measured on 2026-10-19 (Section 26.2): at 10,000 a pan 11.5 ms at p95 in Chrome and 12 in WebKit, 8.4 and 6 at a reading zoom, a zoom 7.2 and 15, the first picture 7.9 and 7.1 s. Revisit when the map's layout or drawing changes, by running the bench again in both browsers",
        ),
    )]),
    (41, &[c(
        "every icon the viewer, the app's pages and the landing draw is a Lucide 1.52.0 file, vendored unmodified and drawn as a mask over the text's color, the contested badge's mark included; no page draws an icon from a character, a hand-written path or a pasted copy, and a file both surfaces ship is the same bytes on both",
        // crates/supragnosis-viz/tests/icons.rs reads the three copies of the files, every class and
        // name the pages use, what the viewer serves, and the stylesheets' `content:` rules.
        Evidence::Scenario(&[
            "the_icons_are_lucides_files_unmodified",
            "every_icon_a_page_names_is_a_file_it_ships",
            "no_page_draws_an_icon_from_text",
            "the_contested_badge_draws_the_sets_mark",
        ]),
    )]),
    (42, &[c(
        "a notice has one anatomy on every surface - its kind's icon, a title, at most a detail and one action, a 28-pixel dismiss showing x; a success without an action leaves 4.5 s after it shows, counted only while the pointer is off it and focus outside it, and so does a success on the Review page whose act is also on its Decided item, every other notice stays until dismissed or used; four at most; 200 ms in, 120 ms out, neither under reduced motion",
        // crates/supragnosis-viz/tests/notices.rs reads toast, leaveAfter and dismiss in viewer.js and
        // kit.js, and the notice rules of viewer.css and settings.css.
        Evidence::Scenario(&[
            "a_notice_has_one_anatomy",
            "a_success_waits_while_it_is_read",
            "a_notice_moves_in_the_three_durations",
        ]),
    )]),
    (32, &[c(
        "the region field is kept with its camera and moved as a bitmap while only the camera moves, and the minimap's miniature is painted only when it changes",
        // scale.rs reads drawCloudField, cloudKeySame, drawMinimap and miniStillSame.
        Evidence::Scenario(&["still_layers_move_with_the_camera"]),
    )]),
    (33, &[c(
        "a poll that finds nothing new costs the page nothing: an ETag on the graph and the hypergraph, and a 304 the viewer keeps what it has on",
        // http.rs asks the daemon with and without the tag; scale.rs reads poll, askedWith and
        // beginWorkspaceTransition; the app's proxy passes the tag both ways (conditional_tests).
        Evidence::Scenario(&["a_poll_that_finds_nothing_new_costs_nothing", "a_poll_asks_with_what_it_holds"]),
    )]),
    (34, &[c(
        "the layout's region forces grow with the members, not the pairs or the number of regions: kept index arrays, no allocation per region, a marking share test, separation among regions of three or more",
        // scale.rs reads regionSimOf and stepSim's region forces.
        Evidence::Scenario(&["region_forces_grow_with_the_members"]),
    )]),
    (35, &[c(
        "the layout steps on a thread of its own when a worker can start, the page's frames never wait on a step, and the page's thread steps it when no worker starts",
        // scale.rs reads the layout's host, layoutGraph, wake, viewer-sim.js's worker and the page's
        // script tags; the engine was measured equal to the step it was moved from (Section 27.5).
        Evidence::Scenario(&["the_layout_steps_on_its_own_thread"]),
    )]),
    (36, &[c(
        "a fresh layout starts from its communities' layout, found by label propagation, and a saved one skips it",
        // scale.rs reads communitiesOf, takeGraph and multilevel in viewer-sim.js.
        Evidence::Scenario(&["a_fresh_layout_starts_from_its_communities"]),
    )]),
    (37, &[
        c(
            "a frame touches what the window holds: a grid of node positions and of relations' midpoints answers what is drawn, named, badged, pulsing or under the pointer",
            // scale.rs reads sceneOf, nodesIn, relationsIn, draw, nodeAt and what bumps positionsGen;
            // a frame was measured to draw what it drew before, pixel for pixel (Section 27.7).
            Evidence::Scenario(&["a_frame_touches_what_the_window_holds"]),
        ),
        c(
            "the Log lists the scope's newest 200 observations, asks for one more to know there are more, wires its rows by their place and shows more on request",
            // scale.rs reads refreshLog, renderLog, wireObsList and observationById; http.rs asks
            // the server for a limited log and reads the newest rows first.
            Evidence::Scenario(&[
                "the_log_draws_its_newest_rows",
                "the_log_answers_its_newest_rows_first",
            ]),
        ),
    ]),
    (38, &[c(
        "zoomed out the map keeps its best-connected nodes where they are: about one whole for each 12 by 12 pixels of the screen, the next as many fading out, the least-connected first, faded nodes clipped - not drawn, named, pointed at or visited - kept nodes at least 1.6 pixels, none drawn for others, a hovered, selected, active, pulsing or contested node never fading, and the minimap keeping nodes the same way",
        // scale.rs reads ranksOf, keptAt, keptWeight, keptNodes, draw, nodeAt and paintMiniature.
        Evidence::Scenario(&["a_far_map_keeps_its_shape"]),
    )]),
    (39, &[c(
        "where WebGL2 renders to half-float targets the GPU draws the field, outlines, relations, arrowheads and nodes under a 2D canvas of text and badges, and the 2D canvas draws all of it otherwise",
        // scale.rs reads viewer-gl.js, the page's choice of renderer, drawCloudField, draw, trustRing and
        // viewer.html.
        Evidence::Scenario(&["the_gpu_draws_the_bulk"]),
    )]),
    (40, &[c(
        "at 10,000 entities shaped like a store the first picture within 3 seconds and a frame within 16.7 ms at p95 at rest, at any zoom and while the layout moves, and at 50,000 within 10 seconds and 16.7 ms on WebGL, in Chrome and WebKit",
        Evidence::Deferred(
            "a timing on one Mac, measured by scenarios/web/bench/canvas.mjs (Section 26.1), which CI does not run - shared runners make frame times noise. Measured on 2026-10-20 (Section 27.2): at 10,000 the first picture in 2.2 s in Chrome and 2.1 in WebKit, a frame at rest within 9.7 and 10 ms at p95 on the GPU, a moving frame 6.1 to 8.7 and 7 to 10; at 50,000 the first picture in 8.8 and 7.2 s and a frame at rest within 8.1 and 11 ms on the GPU, a moving frame 17.8 to 19.4 ms in Chrome and 23 to 28 in WebKit - not yet within the clause while the layout settles there. Revisit when the map's layout or drawing changes, by running the bench again in both browsers and both renderers",
        ),
    )]),
];

// docs/onboarding.md Section 11 - from install to the first entry, inside the app (O rows).
const ONBOARDING_REGISTRY: &[(u8, &[Clause])] = &[
    (
        1,
        &[c(
            "setup appends nothing to the knowledge log: its checks read, its first-entry step waits for the person's own entry, and every path it changes is named in its events",
            Evidence::Scenario(&[
                "setup_reads_the_daemon_and_runs_only_its_own_acts",
                "first_contact_is_the_clients_own_name",
                "a_failed_act_says_why_and_names_what_it_ran",
            ]),
        )],
    ),
    (
        2,
        &[c(
            "every setup step reports its outcome where it ran - what it did, each file it changed and the copy where C3 or L5 makes one, or why it failed and what to do - and a failed step exits non-zero",
            Evidence::Scenario(&[
                "a_failed_act_says_why_and_names_what_it_ran",
                "setup_events_match_their_example",
                "setup_takes_over_only_what_nobody_chose",
            ]),
        )],
    ),
    (
        3,
        &[c(
            "the checklist is computed from the live state each time it is shown; setup --check only reads, and running setup again changes only what is not done",
            Evidence::Scenario(&[
                "a_fresh_machine_has_every_step_to_do",
                "the_plan_is_what_is_todo_and_the_model_goes_last",
                "setup_reads_the_daemon_and_runs_only_its_own_acts",
            ]),
        )],
    ),
    (
        4,
        &[c(
            "every state the Welcome page draws comes from setup's events, except how long Try it has waited in this visit, and its own acts are only stopping its spawned daemon, restarting or opening an AI app, rebuilding the search index when the server step says the store was indexed by another model, and asking setup again",
            Evidence::Scenario(&[
                "the_welcome_page_calls_only_its_own_acts",
                "setup_events_read_as_the_clis_example_has_them",
                "only_the_apps_own_page_may_change_a_setting",
            ]),
        )],
    ),
    (
        5,
        &[c(
            "the model never blocks: the other steps proceed while it downloads, search says keyword only until the model is complete, a download in progress never reads as complete, and stopping it breaks nothing",
            Evidence::Scenario(&[
                "an_empty_cache_is_missing_and_never_fetched",
                "a_missing_model_degrades_to_keyword_and_says_why",
                "a_connected_app_is_done_and_reached_is_only_shown",
                "the_plan_is_what_is_todo_and_the_model_goes_last",
            ]),
        )],
    ),
    (
        6,
        &[
            c(
                "nothing leaves the machine during setup: it never configures sync or a remote server",
                Evidence::Scenario(&["setup_reads_the_daemon_and_runs_only_its_own_acts"]),
            ),
            c(
                "the Welcome page says that nothing leaves the machine",
                Evidence::Scenario(&["the_setup_page_says_what_is_true_and_how_far_it_is"]),
            ),
        ],
    ),
    (
        7,
        &[c(
            "first contact is the client's own name, kept in the local daemon's memory: never in the store, never sent to a peer",
            Evidence::Scenario(&[
                "first_contact_is_the_clients_own_name",
                "first_contact_is_the_nodes_own",
            ]),
        )],
    ),
    (
        8,
        &[
            c(
                "setup takes over only a daemon nobody chose a manager for - the app's child, a start daemon, a retired label - and reports a Homebrew service, a hand-written plist or an unnamed holder until the person asks",
                Evidence::Scenario(&["setup_takes_over_only_what_nobody_chose"]),
            ),
            c(
                "a Linux user unit overwrites no unit it did not generate, adds no exposure and needs no privilege",
                Evidence::Scenario(&[
                    "setup_keeps_a_linux_unit_and_asks_for_lingering",
                    "the_generated_unit_carries_the_shipped_directives_and_the_marker",
                    "no_lifecycle_command_asks_for_privilege",
                ]),
            ),
        ],
    ),
];

// docs/pairing.md Section 8 - a second machine joins a hub (PA rows).
const PAIRING_REGISTRY: &[(u8, &[Clause])] = &[
    (1, &[
        c(
            "a listener that cannot open leaves the rest of the node serving and says why, and it opens and closes at run time as the bind rule allows",
            Evidence::Scenario(&["a_listener_that_cannot_open_leaves_the_node_serving"]),
        ),
        c(
            "an open invitation counts as an admission until it expires and admits only its holder's preview and join",
            Evidence::Scenario(&[
                "a_listener_that_cannot_open_leaves_the_node_serving",
                "an_unused_invitation_closes_the_listener_at_its_expiry",
                "a_machine_joins_over_the_listener_and_is_refused_once_removed",
            ]),
        ),
        c(
            "a hub an invitation made says what its listener does, in sync_status too, on a node with no sync",
            Evidence::Scenario(&[
                "the_first_invitation_makes_a_hub_of_a_node_with_no_config",
                "a_hub_with_no_sync_says_what_its_listener_does",
            ]),
        ),
    ]),
    (2, &[c(
        "an invitation is used at most once and not after its expiry, the hub keeps only its secret's hash, and a used, denied, cancelled or expired one is said as such for a day after its expiry",
        Evidence::Scenario(&[
            "an_invitation_says_what_became_of_it",
            "a_join_is_allowed_and_answered_for_its_request_alone",
        ]),
    )]),
    (3, &[c(
        "the joining machine accepts only the certificate whose fingerprint the code names, during the join and after it",
        Evidence::Scenario(&[
            "a_join_refuses_another_certificate",
            "a_machine_joins_and_both_sync_with_no_call",
        ]),
    )]),
    (4, &[
        c(
            "the bearer credential a join mints travels in the answer over the pinned connection, and the hub keeps only its hash and the answer only until the invitation's expiry",
            Evidence::Scenario(&[
                "a_join_is_allowed_and_answered_for_its_request_alone",
                "the_request_and_the_answer_survive_a_restart",
            ]),
        ),
        c(
            "the joining machine writes it to a 0600 file and never displays it",
            Evidence::Scenario(&["a_machine_joins_and_both_sync_with_no_call"]),
        ),
    ]),
    (5, &[
        c(
            "a join grants exactly the invitation's workspaces, none chosen granting nothing",
            Evidence::Scenario(&["a_join_is_allowed_and_answered_for_its_request_alone"]),
        ),
        c(
            "the joining machine sends only the ones it ticked that the answer names",
            Evidence::Scenario(&["a_machine_joins_and_both_sync_with_no_call"]),
        ),
    ]),
    (6, &[c(
        "every edit of supragnosis.toml keeps every line the person wrote, runs under one lock, adds only what the act chose, removes only what pairing recorded, and writes no key an earlier release refuses",
        Evidence::Scenario(&[
            "two_edits_never_lose_each_others_change",
            "the_first_invitation_makes_the_server_section",
            "a_join_is_allowed_and_answered_for_its_request_alone",
            "who_may_join_and_who_may_invite",
            "an_answer_counts_only_for_the_request_shown",
        ]),
    )]),
    (7, &[
        c(
            "removing a machine on the hub refuses its next request, keeps its key verify-only and takes back nothing it holds",
            Evidence::Scenario(&[
                "a_machine_joins_over_the_listener_and_is_refused_once_removed",
                "a_removed_machine_is_refused_and_its_key_kept",
            ]),
        ),
        c(
            "hub leave removes this machine on the hub and only what the join wrote here",
            Evidence::Scenario(&["leaving_removes_only_what_the_join_wrote"]),
        ),
        c(
            "hub leave and the Settings rows say so before they act - hub leave prints it, and the step that builds the rows tests both",
            Evidence::Deferred(
                "docs/pairing.md's Settings acts are deferred by its decision D16. Revisit when its Section 10 step 4 lands, once a route for the daemon's Local Network access on a Mac is chosen",
            ),
        ),
    ]),
    (8, &[c(
        "the hub derives a joining machine's node id from its key and refuses its own and one already admitted",
        Evidence::Scenario(&[
            "who_may_join_and_who_may_invite",
            "a_join_is_allowed_and_answered_for_its_request_alone",
        ]),
    )]),
    (9, &[
        c(
            "a hub admits one joined machine, and a machine that syncs to a hub or admits a node by hand does not invite, in this version",
            Evidence::Scenario(&["who_may_join_and_who_may_invite"]),
        ),
        c(
            "a hub, or a machine admitting a node, does not join one",
            Evidence::Scenario(&["a_join_refuses_another_certificate"]),
        ),
    ]),
    (10, &[c(
        "no MCP tool and no page reaches a hub act: they are calls on a 0600 admin socket",
        Evidence::Scenario(&["the_admin_socket_is_owner_only_and_says_what_it_cannot_do"]),
    )]),
    (11, &[c(
        "a join completes only on the hub's Allow for the key whose request it showed with its words, and a request under the same code with another key ends the invitation",
        Evidence::Scenario(&[
            "an_invitation_says_what_became_of_it",
            "a_join_is_allowed_and_answered_for_its_request_alone",
            "an_answer_counts_only_for_the_request_shown",
            "who_may_join_and_who_may_invite",
            "the_request_and_the_answer_survive_a_restart",
            "the_words_depend_on_the_secret_and_the_node_key",
        ]),
    )]),
    (12, &[c(
        "a joined machine pulls only the workspaces recorded at the join",
        Evidence::Scenario(&[
            "a_joined_node_pulls_only_what_its_join_recorded",
            "a_machine_joins_and_both_sync_with_no_call",
        ]),
    )]),
    (13, &[c(
        "a vouched key is accepted only for the node id derived from it, never for the joining machine's own, verifies only up to its bound, and admits nothing",
        Evidence::Scenario(&[
            "vouched_keys_are_checked_against_their_ids",
            "a_replaced_machine_receives_the_removed_ones_events_up_to_its_bound",
            "a_vouched_key_verifies_only_up_to_its_bound",
        ]),
    )]),
    (14, &[
        c(
            "the hub gives a join's answer only to the request signed by the key it showed",
            Evidence::Scenario(&[
                "a_proof_verifies_only_for_its_request",
                "a_join_is_allowed_and_answered_for_its_request_alone",
                "a_message_signature_is_not_an_attestation_signature",
                "the_wire_holds_its_known_answers",
            ]),
        ),
        c(
            "the joining machine acts on an answer only when its hub key derives the node id the code names and its certificate is the one the code pins",
            Evidence::Scenario(&[
                "an_answer_is_checked_against_the_code",
                "an_answer_from_another_hub_writes_nothing",
                "a_join_run_again_is_the_same_request",
            ]),
        ),
    ]),
    (15, &[c(
        "a node with a hub runs a sync round on its own over its shared workspaces, one at a time whatever starts it, and says when the last ran, what it moved and why it failed",
        Evidence::Scenario(&[
            "a_round_carries_a_write_to_the_other_node_with_no_call",
            "a_round_that_fails_says_why",
            "a_round_waits_five_minutes_and_backs_off_to_an_hour",
        ]),
    )]),
];

// docs/e2e.md Section 7 - the end-to-end scenarios (J rows).
const E2E_REGISTRY: &[(u8, &[Clause])] = &[
    (
        1,
        &[c(
            "a scenario runs the product's binary built from the tree, through its users' entry points - serve, MCP over HTTP with the bearer, the stdio bridge, the viewer's socket and the page the daemon serves, the browser on a release build - never an engine built inside the test",
            Evidence::Deferred(
                "the Rust harness tells A1-A4 and A8 this way (docs/e2e.md Section 11 step 3, \
                 scenario_ontology.rs behind the `scenarios` feature, which a plain `cargo test` does \
                 not run); the browser's and the app's scenarios and A5-A7 and A9 are not built. \
                 Revisit when its Section 11 steps 4 to 6 land",
            ),
        )],
    ),
    (
        2,
        &[c(
            "a scenario is hermetic: its processes start from an environment built for them, with their own home, socket, address and embedder, nothing of the person's read or written, no network beyond loopback",
            Evidence::Deferred(
                "the Rust harness tells A1-A4 and A8 this way (docs/e2e.md Section 11 step 3, \
                 scenario_ontology.rs behind the `scenarios` feature, which a plain `cargo test` does \
                 not run); the browser's and the app's scenarios and A5-A7 and A9 are not built. \
                 Revisit when its Section 11 steps 4 to 6 land",
            ),
        )],
    ),
    (
        3,
        &[c(
            "a scenario waits on observable state with a deadline and, when it passes, fails with what it last observed; it never sleeps to synchronise",
            Evidence::Deferred(
                "the Rust harness tells A1-A4 and A8 this way (docs/e2e.md Section 11 step 3, \
                 scenario_ontology.rs behind the `scenarios` feature, which a plain `cargo test` does \
                 not run); the browser's and the app's scenarios and A5-A7 and A9 are not built. \
                 Revisit when its Section 11 steps 4 to 6 land",
            ),
        )],
    ),
    (
        4,
        &[c(
            "a scenario asserts what a person or an agent sees - a tool's answer, an API field, the page's text; screenshots are evidence on failure, never compared",
            Evidence::Deferred(
                "the Rust harness tells A1-A4 and A8 this way (docs/e2e.md Section 11 step 3, \
                 scenario_ontology.rs behind the `scenarios` feature, which a plain `cargo test` does \
                 not run); the browser's and the app's scenarios and A5-A7 and A9 are not built. \
                 Revisit when its Section 11 steps 4 to 6 land",
            ),
        )],
    ),
    (
        5,
        &[c(
            "every process a scenario starts is stopped when it ends, passed, failed or panicked",
            Evidence::Deferred(
                "the Rust harness tells A1-A4 and A8 this way (docs/e2e.md Section 11 step 3, \
                 scenario_ontology.rs behind the `scenarios` feature, which a plain `cargo test` does \
                 not run); the browser's and the app's scenarios and A5-A7 and A9 are not built. \
                 Revisit when its Section 11 steps 4 to 6 land",
            ),
        )],
    ),
    (
        6,
        &[c(
            "the browser reaches the viewer only through the harness's proxy, for a throwaway store, on a port the system chose, refusing a foreign Host or Origin; the product opens no viewer port and nothing outside the suite starts the proxy",
            Evidence::Deferred(
                "docs/e2e.md is partly built, and this part is not. Revisit when its Section 11 step \
                 4 lands",
            ),
        )],
    ),
    (
        7,
        &[c(
            "the app's pages are tested with commands answered from examples the app's own tests produce from the CLI's example documents",
            Evidence::Deferred(
                "docs/e2e.md is partly built, and this part is not. Revisit when its Section 11 step \
                 5 lands",
            ),
        )],
    ),
    (
        8,
        &[c(
            "every scenario in Section 5 is told by a test that names its id or counted as unbuilt, every test names a scenario, and the badge is that count",
            Evidence::Deferred(
                "built (docs/e2e.md Section 11 step 3): scenarios/check.mjs counts the scenarios and \
                 their tests and scenarios.yml runs it, but it is a script of that workflow, not a \
                 test this registry can name. Revisit when the check is a test a plain `cargo test` \
                 runs",
            ),
        )],
    ),
];

// docs/semantic-retrieval.md Section 8 - the model in the prebuilt binary (SR rows).
const SEMANTIC_RETRIEVAL_REGISTRY: &[(u8, &[Clause])] = &[
    (1, &[c(
        "the daemon never downloads a model; a missing model degrades the process to keyword retrieval, \
         labelled on every answer, and never delays or fails a write",
        Evidence::Scenario(&[
            "a_missing_model_degrades_to_keyword_and_says_why",
            "an_empty_cache_is_missing_and_never_fetched",
        ]),
    )]),
    (2, &[c(
        "the model is loaded at most once per process, on first use, from the cache; a load that found no \
         files is not retried until files exist",
        Evidence::Scenario(&[
            "the_model_loads_once_on_first_use",
            "a_missing_model_degrades_to_keyword_and_says_why",
        ]),
    )]),
    (3, &[c(
        "status says whether semantic retrieval is on, and when it is off, why and what to run",
        Evidence::Scenario(&["status_names_the_semantic_state", "status_json_matches_its_example"]),
    )]),
    (4, &[c(
        "vectors from two models never share a store: the embedder's identity is model-specific and the \
         store refuses a reopen under another",
        Evidence::Scenario(&["redb_refuses_a_reopen_under_a_different_embedder"]),
    )]),
    (5, &[c(
        "the release binary links no library the operating system does not ship: no OpenSSL, no ONNX \
         Runtime shared object",
        Evidence::Structural(
            "fastembed is taken with default-features = false and only the rustls download features, so no \
             crate in the release graph asks for native TLS; ort's download-binaries links the runtime as a \
             static archive verified against the hash pinned in ort-sys; and release.yml's package step lists \
             the binary's dynamic dependencies and fails on any outside the system (Section 4)",
        ),
    )]),
    (6, &[c(
        "a serving process that has the model embeds what was written without one, once, and writes \
         nothing else - no log row, no attestation, no ledger entry",
        Evidence::Scenario(&[
            "what_was_written_before_the_model_is_embedded_and_nothing_else",
            "the_worker_waits_for_the_models_files_then_runs_once",
            "an_attached_vector_lands_only_where_none_is_stored",
        ]),
    )]),
    (7, &[c(
        "the backfill never replaces a stored vector, never stores one for text that changed while it \
         was embedding, and never holds the write guard while it embeds",
        Evidence::Scenario(&[
            "a_second_backfill_embeds_nothing_and_keeps_a_stored_vector",
            "an_entity_whose_text_changed_mid_batch_is_left_for_the_next_run",
            "an_attached_vector_lands_only_where_none_is_stored",
            "sr7_a_reproject_embeds_before_it_takes_the_write_lock",
        ]),
    )]),
    (8, &[c(
        "a store refused for the model it is opened with says how to go on: the refusal names both models, \
         supragnosis embed rebuild and SUPRAGNOSIS_EMBED=none, and status says the same while the daemon cannot start for it",
        // embedding.rs's test reads the refusal, status's line and its JSON field over a store embedded by
        // another model; the scenario reads the command's own words.
        Evidence::Scenario(&[
            "a_refused_store_names_both_ways_on",
            "embed_reset_refuses_a_held_store_and_reembeds_on_the_next_start",
        ]),
    )]),
    (9, &[c(
        "supragnosis embed reset runs only on a store no process holds, removes every stored vector and the recorded model in one \
         transaction and writes nothing else, and the next serving start records its model and embeds every row",
        Evidence::Scenario(&[
            "a_reset_removes_every_vector_and_the_model_and_nothing_else",
            "embed_reset_refuses_a_held_store_and_reembeds_on_the_next_start",
        ]),
    )]),
    (10, &[c(
        "supragnosis embed rebuild stops the daemon this CLI manages, resets the store and starts it again; with no daemon running it \
         resets the store and starts the login job when one is installed; a store a process it does not manage holds is refused",
        // embedding.rs plans the rebuild for every holder; the scenario holds that a holder it does not
        // manage keeps every vector.
        Evidence::Scenario(&[
            "rebuild_stops_only_a_daemon_this_home_manages",
            "embed_rebuild_refuses_a_holder_it_does_not_manage_and_changes_nothing",
        ]),
    )]),
];

// docs/client-connect.md Section 8 - `connect` and the bridge (C rows).
const CLIENT_CONNECT_REGISTRY: &[(u8, &[Clause])] = &[
    (1, &[c(
        "the bridge never opens the store and never starts a daemon",
        Evidence::Structural(
            "bridge.rs's non-test code depends on reqwest, tokio, serde_json and the sync crate's TLS helper only - \
             no supragnosis_store or supragnosis_engine item is in scope and nothing spawns a process - and \
             `bridge::Config` carries a URL, a token reader, a wait, a CA bundle and two message strings, so \
             `bridge_cmd` has no store path or binary to hand it. The store crate appears in bridge.rs only under \
             #[cfg(test)], as the daemon the relay test stands up",
        ),
    )]),
    (2, &[
        c(
            "connect writes no secret into a client's configuration: a registration names the bridge and carries no token",
            // connect/clients.rs and connect/json_edit.rs: no argv element contains Bearer/token; a
            // replaced http entry's token copy is gone.
            Evidence::Scenario(&[
                "registrations_run_the_bridge_and_carry_no_secret",
                "a_missing_section_or_file_is_created_and_an_existing_entry_replaced",
            ]),
        ),
        c(
            "the token file is created 0600 and never exists at another mode",
            Evidence::Scenario(&["the_state_directory_and_its_secrets_are_closed_to_other_accounts"]),
        ),
        c(
            "the bridge reads the token from its file on every request and keeps no copy",
            Evidence::Structural(
                "`Config.token` is `Arc<dyn Fn() -> Option<String>>`, invoked inside `Bridge::post` for each request, \
                 and neither `Bridge` nor `Session` has a field a token could be kept in; `bridge_cmd` passes \
                 `|| read_secret(&mcp_token_path())`, so a regenerated file is read on the next request",
            ),
        ),
    ]),
    (3, &[
        c(
            "a file edit adds or removes one member and leaves every other byte of the client's file as written",
            Evidence::Scenario(&["an_edit_changes_one_member_and_nothing_else"]),
        ),
        c(
            "a client file that does not parse as JSON, or cannot be read, is refused, never rewritten",
            Evidence::Scenario(&[
                "a_file_that_does_not_parse_is_refused",
                "a_file_that_cannot_be_read_is_not_taken_for_an_empty_one",
            ]),
        ),
        c(
            "the copy taken aside before an edit never overwrites an earlier copy",
            Evidence::Scenario(&["a_backup_never_replaces_an_earlier_one"]),
        ),
        c(
            "an entry connect did not write is left alone without --replace, and the copy is taken before the file is written",
            Evidence::Scenario(&["an_entry_connect_did_not_write_is_left_alone"]),
        ),
    ]),
    (4, &[
        c(
            "through the bridge a client sees the daemon's tool list, and a tool call lands in the daemon's store",
            Evidence::Scenario(&["the_bridge_relays_the_daemons_surface_unchanged"]),
        ),
        c(
            "a daemon restart is invisible: the client's own handshake is replayed and its request answered",
            Evidence::Scenario(&["a_daemon_restart_is_invisible_through_the_bridge"]),
        ),
        c(
            "a request whose answer breaks off or never comes is answered with an error, never left waiting",
            Evidence::Scenario(&[
                "the_bridge_says_what_to_do_when_no_daemon_answers",
                "a_request_the_daemon_leaves_unanswered_gets_an_error",
            ]),
        ),
        c(
            "the daemon's own errors reach the client as the daemon wrote them",
            Evidence::Scenario(&["the_daemons_own_errors_reach_the_client_as_written"]),
        ),
    ]),
    (5, &[c(
        "connect without a client argument only reads",
        Evidence::Scenario(&["connect_without_an_app_only_reads"]),
    )]),
    (6, &[c(
        "the capture hook never blocks the agent, never writes to the store itself, and speaks only after a \
         commit that landed, at the start of a session, or at the start of a subagent",
        // hook.rs answers with additionalContext and never a decision; it holds no store handle, only
        // git and the viewer socket; and its silences are tested.
        Evidence::Scenario(&[
            "a_commit_that_landed_asks_for_the_decision_behind_it",
            "a_command_that_landed_no_commit_gets_no_answer",
            "a_session_starts_with_the_newest_records_as_evidence",
            "a_compacted_session_is_asked_what_its_summary_holds",
            "a_subagent_starts_with_the_newest_records",
            "connect_registers_the_hook_beside_the_bridge_and_removes_both",
        ]),
    )]),
];

// docs/usage.md Section 5 - the usage log (UL rows).
const USAGE_REGISTRY: &[(u8, &[Clause])] = &[
    (1, &[
        c(
            "the usage file is created 0600",
            Evidence::Scenario(&["every_call_is_recorded_with_its_workspace_and_no_text"]),
        ),
        c(
            "the usage file is not in the store, not synced and not sent",
            Evidence::Structural(
                "UsageLog holds a path and nothing else, and writes only through append_usage_line; the \
                 store, sync and engine crates never name usage.jsonl, no MCP tool or resource reads it, \
                 and the hook appends to it with the same function",
            ),
        ),
    ]),
    (2, &[c(
        "no query text, observation content, entity name or resource body is written to the usage file",
        Evidence::Scenario(&[
            "every_call_is_recorded_with_its_workspace_and_no_text",
            "a_hook_event_is_noted_without_its_text",
        ]),
    )]),
    (3, &[c(
        "a usage line that cannot be written never fails or delays the call it records",
        Evidence::Scenario(&["a_usage_log_that_cannot_be_written_costs_the_call_nothing"]),
    )]),
    (4, &[c(
        "every tool call, resource read and prompt the daemon's MCP surface answers is recorded with the workspace it named",
        Evidence::Scenario(&["every_call_is_recorded_with_its_workspace_and_no_text"]),
    )]),
];

// docs/i18n.md Section 11 - the pages' two languages (LG rows). Specified on 2026-11-06, built by
// the steps of its Section 8.
const I18N_REGISTRY: &[(u8, &[Clause])] = &[
    (1, &[c(
        "every string a person reads on the viewer, the app's pages, menu and tray and the site is in the \
         page's language, from its surface's words, except a sentence written for one case; every entry \
         holds both languages with the same placeholders and no Korean particle right after one",
        Evidence::Deferred(
            "every surface has its words, and a test reads each table: the site's scripts and the viewer's \
             (landing.rs), the principles page's regions (this file) and the app's (page_tests.rs); a \
             string written outside them is a review question (i18n.md Section 4), and Review still \
             shows an engine check's name in English where its words lack one. Revisit when the page \
             says every check's name from its words",
        ),
    )]),
    (2, &[c(
        "a page declares the language it shows, a passage in the other language declares its own, and a \
         site page links its twin as its alternate",
        Evidence::Deferred(
            "the site's pages declare their language and link their Korean twins as alternates, and the \
             Korean principles page marks the registry's clauses as English (landing.rs, this file); the \
             app's shell and the viewer's words set a product page's language, which no test reads beyond \
             the app pages' `en` default. Revisit when a product page is found declaring the wrong one",
        ),
    )]),
    (3, &[c(
        "the MCP instructions, tool descriptions, prompts, the hook's text and the store's content, names \
         and types are never translated",
        Evidence::Deferred(
            "holds because only the pages' words hold Korean, and nothing the MCP server, the hook or \
             the store answers reads them; no test checks it. Revisit when an agent's text or a record's \
             display is given a translation",
        ),
    )]),
    (4, &[c(
        "a Korean site page has its English twin's elements that carry an id or a class, in order, and the \
         same cases, and the principles page's generated regions are written into both",
        Evidence::Scenario(&[
            "each_site_page_has_its_korean_twin",
            "the_principles_page_reads_the_registry",
        ]),
    )]),
    (5, &[c(
        "a word another program picks from a closed set reaches a page by its id through the page's words, \
         and only a sentence written for one case is shown in its writer's English",
        // the Log's proposal words, by kind, event and decision; a refusal's reason is shown as sent
        Evidence::Scenario(&["every_proposal_event_has_a_sentence"]),
    )]),
];

// docs/recall.md Section 8 - the recall index (RC rows).
const RECALL_REGISTRY: &[(u8, &[Clause])] = &[
    (1, &[c(
        "the recall index is computed from the log each time it is given and is never written; the hook \
         holds no store handle",
        Evidence::Structural(
            "hook.rs's `World` carries a clock, a git runner, a GET on the viewer socket and an override \
             string, and nothing else reaches `answer`, so the hook has no store handle to write with; the \
             index is rendered from the log the daemon answers on each call and kept nowhere",
        ),
    )]),
    (2, &[c(
        "the index is fenced as evidence, no record's text can close the fence, and it says how many \
         records it leaves out",
        Evidence::Scenario(&[
            "a_session_starts_with_the_newest_records_as_evidence",
            "a_line_is_the_first_sentence_and_the_day_it_was_made",
        ]),
    )]),
    (3, &[c(
        "the index stays under Claude Code's 10,000-character context cap",
        Evidence::Scenario(&["the_index_stays_under_the_context_cap"]),
    )]),
    (4, &[c(
        "a workspace is reported by the records its log holds, so a workspace whose records carry no \
         entities is never called unknown",
        Evidence::Scenario(&["a_workspace_is_reported_by_the_records_its_log_holds"]),
    )]),
];

// docs/daemon-lifecycle.md Section 9 - the daemon's managers (L rows).
const DAEMON_LIFECYCLE_REGISTRY: &[(u8, &[Clause])] = &[
    (1, &[
        c(
            "the situation counts managers, not processes: two are a conflict, one is acted on, none is stopped",
            Evidence::Scenario(&["classification_counts_managers_not_processes"]),
        ),
        c(
            "install refuses while another manager is loaded unless told to take over, which retires it by name",
            Evidence::Scenario(&["install_refuses_a_holder_it_cannot_name"]),
        ),
        c(
            "a holder nothing names - answering, or holding the store with no port - is refused with or without take-over",
            Evidence::Scenario(&[
                "install_refuses_a_holder_it_cannot_name",
                "a_store_held_by_no_manager_is_unrecognized",
                "redb_in_use_sees_a_writer_and_only_a_writer",
            ]),
        ),
        c(
            "a conflict refusal names every manager, which one serves, and the command that resolves it",
            Evidence::Scenario(&["a_conflict_names_every_manager_and_the_fix"]),
        ),
        c(
            "restart and stop act on nothing in a conflict, and install re-checks that the address and store went quiet after retiring the others",
            Evidence::Scenario(&["a_conflict_is_acted_on_by_nothing"]),
        ),
    ]),
    (2, &[
        c(
            "a loaded job under any known label is a manager, the Homebrew job included",
            Evidence::Scenario(&["classification_counts_managers_not_processes"]),
        ),
        c(
            "on Linux the canonical user unit and Homebrew's units are managers while enabled or active, and are acted on and refused like launchd jobs",
            Evidence::Scenario(&["a_unit_manages_while_enabled_or_active"]),
        ),
        c(
            "the retired and Homebrew labels stay in the recognized set",
            Evidence::Scenario(&["every_label_ever_installed_stays_known"]),
        ),
    ]),
    (3, &[
        c(
            "status reports running and installed versions when they differ, and an unanswering daemon's version is unknown, not assumed",
            Evidence::Scenario(&["drift_never_assumes_the_running_version"]),
        ),
        c(
            "the tray line and the settings page say the drift outright and point at the repair",
            Evidence::Scenario(&[
                "drift_and_conflict_are_said_outright",
                "the_examples_read_through_the_apps_own_readers",
            ]),
        ),
    ]),
    (4, &[
        c(
            "every CLI lifecycle command exits non-zero on failure with the reason",
            Evidence::Scenario(&[
                "a_refused_lifecycle_command_exits_non_zero_with_the_reason",
                "a_start_whose_daemon_exits_first_fails_with_the_reason",
            ]),
        ),
        c(
            "start says started only once its daemon answers, and a daemon that exits first fails it at once, while thirty seconds of neither is slow",
            Evidence::Scenario(&[
                "a_start_says_started_once_its_daemon_answers",
                "a_forked_start_is_gone_at_once_and_slow_after_thirty_seconds",
                "the_reason_is_the_logged_error_with_its_causes",
            ]),
        ),
        c(
            "a job install loaded that does not come up is a non-zero exit naming the error log, and a slow start is reported as slow",
            Evidence::Scenario(&["a_start_fails_only_after_three_seconds_of_failing"]),
        ),
        c(
            "the app's restart waits for the socket and then says what it came to: a refusal that left the same process says why, one launchd settled is a restart, a daemon that never answered is a failure, and a failed state whose socket answers is attached to again",
            Evidence::Scenario(&["a_restart_says_what_it_came_to"]),
        ),
        c(
            "the app never discards the CLI's exit status: a refused install says why",
            Evidence::Scenario(&["a_refused_login_change_says_why"]),
        ),
    ]),
    (5, &[
        c(
            "install never overwrites a plist or a unit it did not generate: a hand-written one is refused without --take-over",
            Evidence::Scenario(&[
                "install_refuses_a_holder_it_cannot_name",
                "the_generated_plist_is_marked_escaped_and_carries_env_verbatim",
                "a_unit_manages_while_enabled_or_active",
                "the_generated_unit_carries_the_shipped_directives_and_the_marker",
            ]),
        ),
        c(
            "take-over carries a copied unit's Environment= assignments as systemd reads them, and refuses what it cannot carry",
            Evidence::Scenario(&["a_copied_units_environment_is_read_as_systemd_quotes_it"]),
        ),
        c(
            "nothing deletes an operator's plist or unit: take-over and uninstall move it aside under ~/.supragnosis/launchd or ~/.supragnosis/systemd",
            Evidence::Scenario(&["an_operators_file_is_moved_aside_never_deleted"]),
        ),
    ]),
    (6, &[
        c(
            "quitting the app never stops a launchd-managed daemon",
            Evidence::Scenario(&["quitting_leaves_a_daemon_it_did_not_spawn"]),
        ),
        c(
            "the app stops a daemon it did not spawn only on a person's act that asks for it - the Start at \
             Login switch, where off uninstalls and on takes over another manager's, and Setup's Set up \
             and Take over - and Restart Daemon and Rebuild index stop it only to bring it back",
            Evidence::Scenario(&["only_the_persons_act_stops_a_daemon_it_did_not_spawn"]),
        ),
    ]),
    (7, &[
        c(
            "install refuses an environment, given or carried, that turns off auth or the secret scan or names a non-loopback address",
            Evidence::Scenario(&["the_generated_job_refuses_an_environment_that_adds_exposure"]),
        ),
        c(
            "--env adds SUPRAGNOSIS_* keys and nothing else, and the generated job runs `serve` with its environment carried verbatim",
            Evidence::Scenario(&[
                "env_args_configure_the_daemon_and_nothing_else",
                "the_generated_plist_is_marked_escaped_and_carries_env_verbatim",
                "the_generated_unit_carries_the_shipped_directives_and_the_marker",
            ]),
        ),
    ]),
    (8, &[c(
        "the job is a user LaunchAgent in the gui/<uid> domain or a unit in the person's own systemd manager: no administrator rights, no helper tool, and lingering asked of polkit, never escalated",
        // The CLI's lifecycle code, read: systemctl only with --user, launchctl only at gui/<uid>,
        // one loginctl call for this user's linger, and no sudo, pkexec or doas.
        Evidence::Scenario(&["no_lifecycle_command_asks_for_privilege"]),
    )]),
    (9, &[
        c(
            "a pid counts as a manager only when its executable is supragnosis - not the desktop shell, not a reused pid",
            Evidence::Scenario(&["a_pid_counts_only_when_it_is_supragnosis"]),
        ),
        c(
            "a pidfile naming anything else is stale and is cleared, never signalled",
            Evidence::Scenario(&["a_pidfile_naming_anything_else_is_stale"]),
        ),
    ]),
];

// docs/settings-page.md Section 7 - the app's settings page (S rows).
const SETTINGS_PAGE_REGISTRY: &[(u8, &[Clause])] = &[
    (1, &[
        c(
            "the caller check admits only the main window showing the app's own settings page at the top level: the viewer, a hub's page, another app page and a lookalike path are refused",
            Evidence::Scenario(&["only_the_apps_own_page_may_change_a_setting"]),
        ),
        c(
            "no settings command is open by default: build.rs declares every one, the settings capability grants them to the main window only, and the viewer's capability holds none",
            Evidence::Scenario(&["settings_commands_are_closed_until_granted"]),
        ),
        c(
            "every registered command runs the caller check before it acts",
            // The app's test reads its source: each #[tauri::command] opens with the check, and the
            // declared, registered and granted commands are one set.
            Evidence::Scenario(&["every_command_checks_its_caller_first"]),
        ),
    ]),
    (2, &[
        c(
            "the credential is never an argument of `server add`: the argument list is built without it",
            Evidence::Structural(RETIRED_SERVER_PANE),
        ),
        c(
            "the credential reaches the CLI on stdin only, appears in no log line or response, and leaves the page once handed over",
            Evidence::Structural(RETIRED_SERVER_PANE),
        ),
    ]),
    (3, &[
        c(
            "what the page shows of an app, the daemon and the servers is read from the CLI's --json answers, held to the CLI's own example documents",
            Evidence::Scenario(&[
                "an_app_item_says_what_a_click_will_do",
                "every_field_the_app_reads_is_in_the_clis_examples",
                "the_examples_read_through_the_apps_own_readers",
            ]),
        ),
        c(
            "every change is a CLI call, and a refusal from the CLI is what the page shows",
            Evidence::Scenario(&[
                "every_setting_change_is_a_cli_call",
                "a_refused_login_change_says_why",
                "a_refused_change_says_why",
            ]),
        ),
    ]),
    (4, &[c(
        "every setting the tray offered - Start at Login, Restart Daemon, AI Apps - is on the page, Server having gone with remote profiles in 0.11.0",
        Evidence::Scenario(&["every_setting_change_is_a_cli_call"]),
    )]),
    (5, &[c(
        "the page renders the text it is given as text: no markup sink in settings.js or shell-init.js, a policy in the page's head, no inline script",
        Evidence::Scenario(&["the_settings_page_never_renders_markup"]),
    )]),
    (6, &[c(
        "while a remote profile is active the daemon controls are disabled with the reason, and the commands behind them refuse",
        Evidence::Structural(REMOVED_PROFILES),
    )]),
    (7, &[c(
        "a daemon that cannot start because its store was indexed by another model is shown with that reason and one click that \
         rebuilds the index - on the starting page, on This Mac and in Setup - and the index can be rebuilt from the page whenever \
         the daemon runs with a model",
        // The app's test reads settings.js and runs the rebuild against a recorder in place of the CLI:
        // the reason, the button in Restart's place, the Search row's button, the app's own daemon
        // gone before the reset, the wait for a login job, and the page following the re-embedding.
        Evidence::Scenario(&["a_store_the_daemon_cannot_open_is_rebuilt_from_the_page"]),
    )]),
    (8, &[c(
        "a page in the main window may listen for and emit events, ask whether the window is full screen and drag it, and nothing \
         else of the platform's - no menu, tray, image, path or resource",
        // The app's test holds capabilities/default.json to exactly those grants.
        Evidence::Scenario(&["the_window_pages_get_only_what_they_use"]),
    )]),
];

// docs/consolidation.md Section 9 - the retrieval weight and the recall effect (C rows).
const CONSOLIDATION_REGISTRY: &[(u8, &[Clause])] = &[
    (1, &[
        c("the retrieval weight is recomputed from the log on every read, and a consolidation pass \
           writes no score of its own",
          // policy_cases.rs: the pass that computes the weight changes nothing in the store;
          // principle_scenarios.rs: two stores fed one log compute one weight.
          Evidence::Scenario(&[
            "p7_curation_generates_candidates_and_commits_nothing",
            "p16_the_recall_weight_is_the_same_on_any_arrival_order",
          ])),
        c("if the weight is materialized it is carried at `reproject` the way the belief is, never \
           as a per-observation column",
          Evidence::Deferred(
            "M6 step 2 (consolidation.md Section 8) - the span is two scalars with nowhere to live \
             yet: a port method for a number no observation asserts, or an engine cache that the \
             un-advanced `log_epoch` after `sync_pull` would serve stale. Nothing is materialized, so \
             nothing can be checked for the shape it takes")),
    ]),
    (2, &[
        c("the weight consumes no arrival order and no randomness",
          Evidence::Scenario(&["p16_the_recall_weight_is_the_same_on_any_arrival_order"])),
        c("recency is a position in the span of the workspace's own recorded HLCs, never a reading \
           of the OS clock",
          // principle_scenarios.rs: the oldest recorded instant is 0.0 and the newest is the
          // frontier at exactly 1.0; against the OS clock every fixture row would sit near 0.0.
          Evidence::Scenario(&["p7_observations_written_at_one_instant_share_one_frontier_position"])),
    ]),
    (3, &[
        c("the committed weight consumes no node-local signal",
          Evidence::Structural(
            "`recall_weights(log, gates)` takes the observation log and the gate-grant fold and \
             nothing else, and no port method records an access or a query; the daemon's usage log \
             (usage.md) is a file beside the viewer's socket that no store or engine code reads, so \
             no weight can consume it")),
        c("usage may re-rank only the already-exempt surfaces, layered after the converged ordering \
           and labelled by `mode`",
          Evidence::Deferred(
            "M6 step 4 (consolidation.md Section 8) - no re-rank layer exists, and the usage log \
             (usage.md) feeds no ranking; \
             `search` labels its `mode` today (hybrid_search_adds_semantic_recall), which is the \
             label the re-rank will reuse, but there is no re-rank for a case to catch leaking into \
             the keyword ordering")),
    ]),
    (4, &[
        c("the weight has a positive floor, so demotion can never reach zero",
          Evidence::Scenario(&["p7_the_recall_weight_never_reaches_zero"])),
        c("`get_entity`, `get_observation` and `traverse` do not consult the weight - demoted \
           knowledge stays reachable by explicit query",
          Evidence::Deferred(
            "M6 step 3 - nothing consumes the weight yet (`recall_weights` has one call site, inside \
             `curation`, and the report is its only output), so the explicit-query surfaces ignore \
             it by default rather than by a guard. The owed case - a floored row still answers the \
             three lookups unchanged - has nothing to assert until ranking consumes the weight")),
    ]),
    (5, &[
        c("retrieval demotion appends no observation and changes no belief",
          Evidence::Scenario(&[
            "p7_curation_generates_candidates_and_commits_nothing",
            "merge_suggestions_never_commit",
          ])),
        c("a consolidation output changes the belief only through a verdict on a proposal - a \
           `recall` among them - and opening one is ingest",
          // engine unit test (src/tests/folds.rs): `recall` opens as a proposal and folds like every other kind.
          Evidence::Scenario(&["proposal_open_verdict_fold"])),
    ]),
    (6, &[
        c("a merged `recall` marks its target and closure retracted, drops them from belief \
           selection and floors their weight",
          Evidence::Deferred(
            "M6 step 5 (consolidation.md Section 6), which the P23 row files under M4 Phase 5 / M5: \
             `recall` has no effect, so no merge of one is valid until it does: the fold reads a \
             recall merge as a comment and every surface refuses one (design-system.md Section \
             29.22, p23_no_merge_without_an_effect), and the gate no longer reports a decision it \
             did not carry out")),
        c("a merged `recall` deletes nothing - the observations stay readable",
          Evidence::Structural(
            "the store port has no delete: `AssertionStore` appends through `add_observation` (an \
             absorb) and reads, `KnowledgeStore` adds `put_entity`/`add_relation` and the \
             owed-projection ledger, so a verdict effect has no method through which to remove a row")),
        c("a retraction is itself an observation, so it converges and is reversible by a new proposal",
          Evidence::Deferred(
            "M6 step 5 - the retraction status is specified as a fold-derived mark over verdict \
             observations; until the effect exists there is no reversal to exercise. It is the P3 \
             shape unmerge.md S7/S8 already pin for a split")),
    ]),
    (7, &[
        c("a recall proposal presents its `derived_from` closure in the belief diff and never \
           cascades it silently",
          Evidence::Deferred(
            "M6 step 5 - a recall's diff reports `no commit effect yet`, the branch \
             p5_a_diff_for_an_unenforced_kind_reports_uncomputable_not_empty pins for tbox_change \
             only; the closure walk is M5's lineage machinery (excision.md Section 8), so nothing \
             presents it and nothing can cascade it")),
        c("a recall verdict binds to the base its diff was computed over",
          Evidence::Deferred(
            "M4 Phase 5 - the Stale-base debt the P23 row carries: a proposal never pins its base \
             (I7) and a verdict is not bound to one (I12), and consolidation.md Section 6 names \
             `recall` as the kind where that starts to bite")),
    ]),
    (8, &[
        c("retraction is not excision: a demand to destroy is answered by excision.md or by saying \
           it is unbuilt, never by a recall reported as a removal",
          Evidence::Deferred(
            "M6 step 5 for the recall report and M4 Phase 5 for excision (E9) - no surface offers \
             destruction and a recall merge has no effect, so nothing today can report a removal; \
             the first guard is the recall effect's own report saying retracted-and-still-readable")),
    ]),
    (9, &[
        c("the condensation substrate is deterministic and identified by member set, and promotion \
           is a gated assertion carrying every co-asserting observation as lineage",
          Evidence::Scenario(&[
            "hypergraph_dedup_by_member_set_accumulates_sources",
            "hypergraph_scoped_deterministic_and_hub_degree",
            "p11_reify_asserts_group_with_lineage",
          ])),
        c("selection is a deterministic fold over stability, corroboration and cohesion, and \
           corroboration counts independent principals rather than repetitions",
          Evidence::Deferred(
            "M6 condensation track (consolidation.md Section 8) - no selection fold exists, and the \
             `sources` a hyperedge carries counts observations (one per co-assertion), not \
             delegation-chain principals, so a fold built on it as-is would count repetition - the \
             P11 rule the clause exists to forbid")),
    ]),
    (10, &[
        c("a generated summary is written from current state and never stored by the server",
          // mcp_surface.rs: getting the brief leaves the observation count unchanged. The brief is
          // the first display-layer summary (prompts.md Section 1 cites 7.2).
          Evidence::Scenario(&["a_brief_is_fenced_bounded_and_writes_nothing"])),
        c("the digest a summary is written from carries both sides of a contested belief rather \
           than settling it",
          Evidence::Scenario(&["a_brief_is_fenced_bounded_and_writes_nothing"])),
        c("a summary surface is labelled by `mode` like the retrieval aid it lives beside",
          Evidence::Deferred(
            "M6, after step 3 (consolidation.md Section 8: 7.2's display-layer summary follows the \
             weight) - the server has no summary surface of its own to label; the prompt digest \
             carries `mode` only on its search hits, and no case reads it")),
    ]),
    (11, &[
        c("the server's generated artifacts - report, weights, digest - are never written, so they \
           never replicate",
          // policy_cases.rs and mcp_surface.rs; plus F1's mechanism - the wire carries attestation
          // events only, so an unwritten artifact has no way across it.
          Evidence::Scenario(&[
            "p7_curation_generates_candidates_and_commits_nothing",
            "a_brief_is_fenced_bounded_and_writes_nothing",
          ])),
        c("a consolidation artifact enters the log only as the enrichment of a gated candidate, \
           derived, lowest-trust and lineage-bearing",
          Evidence::Deferred(
            "M5 with the extractor port - the proposal-workflow.md 14.1 enrichment path is unbuilt, \
             a rationale is the only enrichment slot and carries no tier or lineage, and the prompt \
             instruction telling the model never to observe a brief back is a rule the server \
             cannot check")),
    ]),
    (12, &[
        c("the weight ranks nothing until the materialized span exists, and never without the floor",
          // read_path_cost.rs: search walks the log zero times, so a frontier term cannot enter it
          // unmaterialized; principle_scenarios.rs pins the floor first.
          Evidence::Scenario(&[
            "a_search_does_not_walk_the_log",
            "p7_the_recall_weight_never_reaches_zero",
          ])),
        c("a recall that retracts without its diff is not shipped",
          Evidence::Deferred(
            "M6 step 5 - the effect and the closure diff are both unbuilt, so no case can pin an \
             ordering between them; the honest interim state is pinned on the tbox_change branch by \
             p5_a_diff_for_an_unenforced_kind_reports_uncomputable_not_empty, and the recall branch \
             shares it without a case of its own")),
    ]),
];

// docs/excision.md Section 9 - the destruction-demand exception (E rows). Unbuilt past Section 8
// steps 1-2, which are P17's registry row; every row here is owed to M4 Phase 5 except the one
// that holds by the port's shape.
const EXCISION_REGISTRY: &[(u8, &[Clause])] = &[
    (1, &[
        c("excision replaces an observation with a tombstone under the same id",
          Evidence::Deferred(
            "M4 Phase 5 (architecture.md Section 14: the first multi-principal deployment is the \
             first time a destruction demand can arrive from someone who is not the operator) - no \
             tombstone type, store method or surface exists; only Section 8 steps 1-2 are built, \
             and they are P17's registry row")),
        c("there is no in-place edit of an observation's content, because content is identity",
          Evidence::Structural(
            "the store port has no edit and no delete: `AssertionStore::add_observation` absorbs \
             into the row the content address names, and no method rewrites or removes one; the id \
             is `blake3(workspace, content, assertions)` (observation_id_includes_assertions), so a \
             changed text is a different row, never the same row changed")),
    ]),
    (2, &[
        c("a tombstone records the act and a structural census, never the content, anything \
           reversibly derived from it, or a reason that quotes it",
          Evidence::Deferred(
            "M4 Phase 5 - there is no tombstone to hold a census or a reason. The detector that \
             would bound the reason exists and never echoes what it finds \
             (a_finding_never_carries_the_secret, \
             p17_a_credential_is_refused_at_ingest_without_being_echoed), but it guards the ingest \
             door and the scan, not a field that does not exist")),
    ]),
    (3, &[
        c("a tombstone is absorbing: `add_observation` for that id is refused locally and from the \
           wire, and the tombstone is never superseded or removed",
          Evidence::Deferred(
            "M4 Phase 5 - `add_observation` has no absorbing state to consult, and the sync apply \
             path (apply_verifies_rejects_and_stays_idempotent) knows only dedup and absorb; the P3 \
             row files the same clause as its tombstone debt")),
    ]),
    (4, &[
        c("a tombstoned id keeps advancing the version vector for its (origin, origin_seq)",
          Evidence::Deferred(
            "M4 Phase 5 - the cursor is derived from stored rows (`version_vector` folds \
             `attestations_since`), which is exactly why a deleted row would be re-pulled; the \
             watermark a tombstone must keep does not exist, and since the failure is invisible on \
             a node with no peers it needs a two-node case the day it lands")),
    ]),
    (5, &[
        c("tombstones propagate through the ordinary signed, allowlisted, workspace-filtered sync \
           path, and the surface reports where excision could not reach",
          Evidence::Deferred(
            "M4 Phase 5 - the path exists (export_respects_share_list_and_vv) but carries no \
             tombstone event, and no surface reports an unreachable copy; excision.md Section 4's \
             excise-first-then-narrow rule has nothing to apply to")),
    ]),
    (6, &[
        c("the derived closure is presented, never cascaded; each excision is its own act with its \
           own tombstone",
          Evidence::Deferred(
            "M5 for the lineage walk (excision.md Section 8: the walk is M5's machinery) and M4 \
             Phase 5 for the act - nothing walks `derived_from` for a destruction candidate today")),
    ]),
    (7, &[
        c("excision is non-delegable and held to the recall verdict's bar - a principal-signed act, \
           console-only until principals sign - and does not pass through the proposal gate",
          Evidence::Deferred(
            "M4 Phase 5 - no excision surface exists on the console or the MCP path, and \
             `PROPOSAL_KINDS` has no such kind, so the gate cannot carry it by accident; the \
             recall-verdict floor this must exceed is the P23 row's own clause")),
    ]),
    (8, &[
        c("after excision the projection is re-materialized from the log, never patched",
          Evidence::Deferred(
            "M4 Phase 5 - `reproject` is the replay (p1_reprojection_rederives_without_touching_the_log) \
             and would be the mechanism, but no excision triggers it; the dangling-target and \
             shrinking-graph consequences of Section 7 have no case")),
    ]),
    (9, &[
        c("a partial implementation is not shipped: excision without the lineage walk, the \
           absorbing state, cursor participation and propagation reports a removal it did not perform",
          Evidence::Deferred(
            "M4 Phase 5 - holds only because nothing is shipped: there is no tool, route, kind or \
             store method for the act, so there is nothing partial to catch. The first case this \
             document names must assert the four parts together, or it will be the partial version")),
    ]),
    (10, &[c(
        "excision outranks finality: a decision whose opening row or only valid verdict is excised          is un-decided, its effects fall with it, the closure names those decisions before the act,          and the census records that a decision event was destroyed",
        Evidence::Deferred(
            "M4 Phase 5 with the act itself - two absorbing states meet here and nothing is built on              either side: no tombstone, no closure walk (M5), and the fold has no notion of a              destroyed decision event. Specified before anything exists so the first implementation              inherits the rule (excision.md Section 7)",
        ),
    )]),
];

// docs/unmerge.md Section 11 - entity_split, the reversal of a merge (S rows). Built.
const UNMERGE_REGISTRY: &[(u8, &[Clause])] = &[
    (1, &[
        c("a split is a proposal kind opened through `propose` and decided by a verdict, reachable \
           from the MCP tool and the console",
          // principle_scenarios.rs (propose + review, then the effect); viz http.rs (the console
          // route opens an `entity_split`); mcp_surface.rs (the `propose` description names every
          // kind in PROPOSAL_KINDS, `entity_split` included).
          Evidence::Scenario(&[
            "p3_a_merged_split_reverses_the_merge_it_names",
            "viz_propose_split_opens_a_reversal_without_committing_it",
            "mcp_protocol_surface_end_to_end",
          ])),
        c("an opened split commits nothing - it carries its own state and the merge stands until \
           the verdict",
          Evidence::Scenario(&[
            "viz_propose_split_opens_a_reversal_without_committing_it",
            "p23_a_split_of_an_undecided_merge_has_no_commit_effect",
          ])),
    ]),
    (2, &[
        c("a split names the `entity_merge` proposal it reverses, not a pair of entities",
          Evidence::Scenario(&[
            "p3_a_merged_split_reverses_the_merge_it_names",
            "p5_a_split_of_an_unreadable_target_says_so_instead_of_showing_nothing",
          ])),
    ]),
    (3, &[
        c("a merged split removes that merge's contribution to `merge_forwarding`, and otherwise \
           yields only the suppressed pair of S5",
          Evidence::Scenario(&[
            "p3_a_merged_split_reverses_the_merge_it_names",
            "p3_a_split_removes_the_merged_name_and_keeps_the_asserted_spelling",
            "p23_a_split_preview_shows_the_endpoints_that_move_back",
          ])),
        c("every consumer follows from the one map, and none of them learns what a split is",
          Evidence::Structural(
            "`reversed_merges` is read by two folds only, `forwarding_less` (which `merge_forwarding` \
             is) and `merge_cycle_sets`; every read path takes the map `merge_forwarding` returns and \
             the candidate generators take the pair set `suppressed_pairs` returns, and the string \
             `entity_split` occurs in no graph, search, alias or traverse code - so a consumer cannot \
             tell a merge that was never cast from one that was split")),
    ]),
    (4, &[
        c("nothing is deleted or edited: the merge proposal, its verdicts and both entity rows stay \
           in the store",
          Evidence::Structural(
            "the store port has no delete: `AssertionStore` appends through `add_observation` (an \
             absorb) and reads, `KnowledgeStore` adds `put_entity`/`add_relation` and the \
             owed-projection ledger, so a split verdict has no method through which to remove a \
             proposal, a verdict or an entity row; the log's only write is absorb")),
        c("the merged-away rows were filtered at read, never rewritten, so reversing the filter \
           restores them exactly",
          Evidence::Scenario(&[
            "p3_a_split_removes_the_merged_name_and_keeps_the_asserted_spelling",
            "p3_a_merged_split_reverses_the_merge_it_names",
          ])),
    ]),
    (5, &[
        c("a split permanently suppresses the separated pair as a suggestion",
          Evidence::Scenario(&["p19_a_split_pair_is_never_suggested_again"])),
        c("a split never suppresses the possibility - the pair stays mergeable by hand",
          Evidence::Scenario(&["p15_separated_entities_can_be_merged_again"])),
        c("suppression is derived from the log, so nodes with equal logs suppress equally",
          Evidence::Scenario(&["p16_equal_logs_suppress_suggestions_equally"])),
    ]),
    (6, &[
        c("aliases the merge contributed leave the canonical row on a split; asserted spellings \
           never do, so IR1's set is unchanged",
          Evidence::Scenario(&["p3_a_split_removes_the_merged_name_and_keeps_the_asserted_spelling"])),
    ]),
    (7, &[
        c("merge and split are both reversible: re-merging separated entities is an ordinary new \
           `entity_merge` with no special case",
          Evidence::Scenario(&["p15_separated_entities_can_be_merged_again"])),
    ]),
    (8, &[
        c("a split is not absorbing: it can be followed by a new merge",
          Evidence::Scenario(&["p15_separated_entities_can_be_merged_again"])),
        c("the log records the whole argument - every merge and split verdict stays, and the map \
           is a function of all of them",
          Evidence::Structural(
            "`forwarding_less` folds every proposal in the log and subtracts the ones a merged split \
             names; nothing is removed to make that true because the port has no delete, so the map \
             is a deterministic function of all the verdicts, never of the latest one")),
    ]),
    (9, &[
        c("the verdict on a split whose target is absent, not an `entity_merge`, or undecided is \
           refused and reaches nothing",
          // One predicate - membership in `decided_merges` - covers all three cases, so the
          // undecided case exercises the branch the other two take.
          Evidence::Scenario(&["p23_a_split_of_an_undecided_merge_has_no_commit_effect"])),
        c("an absent target reads as absent in the diff, never as an empty diff",
          Evidence::Scenario(&["p5_a_split_of_an_unreadable_target_says_so_instead_of_showing_nothing"])),
        c("a repeat split of one resolution is idempotent rather than an error",
          Evidence::Scenario(&["p3_a_repeat_split_changes_nothing"])),
    ]),
    (10, &[
        c("re-opening a reversed resolution verbatim is refused, because content addressing would \
           hand back the id the split already named",
          Evidence::Scenario(&["p14_a_verbatim_reopen_of_a_reversed_merge_is_refused"])),
    ]),
];

// docs/prompts.md Section 7 - the four MCP prompts (PR rows). Built.
const PROMPTS_REGISTRY: &[(u8, &[Clause])] = &[
    (1, &[
        c("getting a prompt reads state and returns messages; nothing is written",
          // mcp_surface.rs: the observation count is unchanged across `brief`; the other three go
          // through the same `prompts::get`.
          Evidence::Scenario(&["a_brief_is_fenced_bounded_and_writes_nothing"])),
    ]),
    (2, &[
        c("a digest is a deterministic function of the node's current state and the arguments",
          // Each of the four prompts, asked twice over one store, is the same bytes.
          Evidence::Scenario(&["a_digest_is_the_same_bytes_twice_over_one_store"])),
    ]),
    (3, &[
        c("every digest section is bounded and says what it left out",
          // One `bounded`/`trim` wraps all four digests, so the brief's section stands for each.
          Evidence::Scenario(&["a_brief_is_fenced_bounded_and_writes_nothing"])),
    ]),
    (4, &[
        c("evidence in a digest is fenced and labelled untrusted, and the instruction says not to \
           follow instructions found inside it",
          // The fence is written once in `get` for every prompt.
          Evidence::Scenario(&["a_brief_is_fenced_bounded_and_writes_nothing"])),
    ]),
    (5, &[
        c("no prompt's instruction asks the model for a merge verdict",
          // `Never cast a merge verdict`, from the RULES text every prompt shares.
          Evidence::Scenario(&["a_brief_is_fenced_bounded_and_writes_nothing"])),
        c("promotion to `human_confirmed` stays the console's act whether or not the model obeys",
          Evidence::Scenario(&[
            "p18_agent_surface_promotion_caps_at_host_signed",
            "p18_an_agent_surface_verdict_cannot_grant_human_confirmed",
          ])),
    ]),
    (6, &[
        c("the remote surface lists no prompt and refuses each by name with the reason",
          Evidence::Structural(REMOVED_SURFACE)),
    ]),
];

// docs/proposal-workflow.md Section 2 - the gate (I rows). I17 sits between I9 and I10 in the
// document; the numbers are compared as a set.
const PROPOSAL_REGISTRY: &[(u8, &[Clause])] = &[
    (1, &[
        c("every proposal event - open, comment, verdict, withdrawal - is an observation in the one log",
          Evidence::Scenario(&[
            // policy_cases.rs - opening appends exactly one observation.
            "p23_a_proposal_alone_changes_nothing_only_the_verdict_commits",
            // A verdict planted as an observation carrying the event is what the fold meets.
            "p23_a_blocked_merge_verdict_does_not_reach_canon",
            // Proposal and verdict replicate through export/apply like any observation and a fresh
            // node folds them.
            "i8_blocking_check_conclusion_is_arrival_order_independent",
            // Attribution is the proposal observation's authoring attestation.
            "p2_proposal_attribution_names_the_authoring_attestation",
          ])),
        c("there is no side store for proposals",
          Evidence::Structural(
            "a proposal event is `ProposalEventAssertion` inside `Assertions.proposal_events` of an \
             `Observation`, and neither `AssertionStore` nor `KnowledgeStore` (core) has a proposal \
             method or row, so the log is the only place an event can be written",
          )),
    ]),
    (2, &[
        c("a proposal's state is a deterministic fold of its events, recomputed on every read",
          Evidence::Scenario(&[
            // engine unit test (src/tests/folds.rs) - open, merged, rejected from the fold alone.
            "proposal_open_verdict_fold",
            // A node holding only the replicated log folds the same state.
            "i8_blocking_check_conclusion_is_arrival_order_independent",
          ])),
        c("the state is never stored separately",
          Evidence::Structural(
            "`ProposalView` has exactly one construction site, inside `Engine::fold_proposals`, which \
             `get_proposal`/`list_proposals` run over the log on every call; the store port has no \
             proposal row, so a materialized state has no field to live in",
          )),
    ]),
    (3, &[
        c("the conclusion is a function of the verdict set: one valid merge wins, reject only when none exists",
          Evidence::Scenario(&[
            "i16_merge_absorbs_over_conflicting_reject_in_any_order",
            "i8_blocking_check_conclusion_is_arrival_order_independent",
          ])),
        // Both verdicts stay counted. The loser is kept AS a verdict rather than relabeled a
        // comment as 7.1 words it; the demand (decides nothing, not erased) is what is pinned.
        c("a conflicting verdict decides nothing and is kept, never erased",
          Evidence::Scenario(&["i16_merge_absorbs_over_conflicting_reject_in_any_order"])),
    ]),
    (4, &[c(
        "the passage of time alone moves no proposal; expiry or auto-merge is an explicit event",
        Evidence::Deferred(
            "the fold reads only log rows - the engine's clock port is consulted by observe and the \
             recovery ledger, never by `fold_proposals` - but nothing pins a state as clock-independent, \
             and the policy executor that would load an expiry event is M4+ work (Section 13); the \
             case belongs beside it",
        ),
    )]),
    (5, &[
        c("a reject folds to rejected and leaves the proposal open to a later valid merge",
          Evidence::Scenario(&[
            "proposal_open_verdict_fold",
            "i16_merge_absorbs_over_conflicting_reject_in_any_order",
          ])),
        c("the rejected assertion keeps its original tier",
          Evidence::Scenario(&["p23_a_rejected_tier_change_keeps_the_tier"])),
    ]),
    (6, &[
        c("a merge appends a verdict; the assertion is neither copied nor modified",
          Evidence::Scenario(&[
            // The merge verdict is exactly one appended observation and no id leaves the log.
            "p23_a_blocked_gate_merge_grants_nothing",
            "p23_a_proposal_alone_changes_nothing_only_the_verdict_commits",
          ])),
        c("cancellation is a new demotion or split event, never a rewind",
          Evidence::Scenario(&[
            // A merged demotion is a later gate event, not an edit; a merged split restores the
            // pre-merge graph by filtering, not deleting.
            "p23_demotion_overrides_below_base",
            "p3_a_merged_split_reverses_the_merge_it_names",
          ])),
    ]),
    (7, &[c(
        "a proposal pins the canon frontier at open; a moved touched set makes it stale until re-checked",
        Evidence::Deferred(
            "M4 Phase 5 - no base is pinned at open, Stale is never computed, and diff and checks are \
             functions of the proposal and the growing log (Section 4 and Section 6 [impl]; \
             architecture.md Section 14), so only checks monotone in the growing log ship until the \
             fixed base exists",
        ),
    )]),
    (8, &[c(
        "a check is a pure function of its input: the same conclusion on every node under every delivery order",
        // The input is (proposal, log) today, not (proposal, base frontier) - that half is I7's
        // debt, not a second check.
        Evidence::Scenario(&["i8_blocking_check_conclusion_is_arrival_order_independent"]),
    )]),
    (9, &[
        c("the verdict's authority principal differs from the proposer's, compared by canonical identity",
          Evidence::Characterized(
            &["i9_self_attested_is_blanket_true_until_principal_check_lands"],
            "M4 Phase 5 - no principal comparison exists; the fold accepts any merge and labels every \
             view self_attested (the case pins alice-proposed, bob-merged as merged AND self_attested)",
          )),
        c("a verdict between unresolved principals is suspected self-approval and forces human review",
          Evidence::Deferred(
            "M4 Phase 5 - principal resolution rests on the canon policy's principal-to-key binding \
             (federation.md F17); until then there are no two principals to compare and the \
             deployment stays solo under the P23 exception",
          )),
        c("a withdrawal is the proposer's own: one from another principal closes nothing",
          Evidence::Deferred(
            "M4 Phase 5 - the fold takes a withdrawal from anyone, as it takes any merge, since \
             there are no two principals to compare until principal identity lands (Section 8 \
             [impl]); in a solo deployment every withdrawal is the proposer's",
          )),
        c("claim-demotion and recall keep self-approval as the exception when the check lands",
          Evidence::Deferred(
            "M4 Phase 5 - costs nothing to honor today because no principal check exists \
             (resolution.md Section 5); only a case written against the check can pin that demotion \
             keeps the exception while promotion loses it",
          )),
    ]),
    (17, &[
        c("a recall merge is valid only as a human's direct act: a merge cast anywhere but the            human console decides nothing, and the agent surface refuses to cast one",
          Evidence::Scenario(&[
            "i17_a_recall_merge_without_the_console_marker_never_folds_to_merged",
            "i17_the_agent_surface_refuses_a_recall_merge_and_the_log_is_unchanged",
            // The console's act counts even as a second attestation on an agent-marked row: pinned
            // on the marker's reading, since no recall merge counts before recall has its effect.
            "the_console_marker_is_read_off_every_attestation",
          ])),
        c("the human's direct act is a principal-signed act, not a surface marker",
          Evidence::Deferred(
            "M4 Phase 5 - the surface marker is the local-trust fallback (resolution.md Section 6);              the principal-signed act of federation.md F20 strength (ii) replaces marker trust under              multi-principal federation and nothing pins it yet - F20's own row says the same",
          )),
    ]),
    (10, &[c(
        "no proposal state refuses or holds an observation",
        // An observation that a blocked merge verdict already names lands through the ordinary
        // ingest, and its arrival is what unblocks the verdict. The fold is read on the observe
        // path only as projection input, never as a precondition.
        Evidence::Scenario(&["p23_a_blocked_gate_merge_grants_nothing"]),
    )]),
    (11, &[
        // A stamp carries its attestation's authoring time, so export reorders nothing and every
        // node orders one log the same way - a total order, not a causal one.
        c("an observation's HLC is its authoring time with a same-wall counter, so export reorders \
           nothing",
          Evidence::Scenario(&["a_stamp_carries_the_authoring_time_not_the_export_time"])),
        c("the HLC is updated causally on ingest and sync: an event authored after a received stamp \
           orders after it whatever the clocks say",
          Evidence::Deferred(
            "no node clock merges received stamps - a stamp is made at export and carries the \
             authoring time (sync-correctness.md Section 3), so causal order holds only as far as \
             the wall clocks agree. Hlc::tick and Hlc::merge are the operations federation.md \
             Section 4 specifies (hlc_is_monotonic_and_merge_lands_after_both), and no stamp uses \
             them. Revisit when a stamp is assigned at authoring rather than at export",
          )),
        c("a fold orders by HLC, not arrival, and reaches the same conclusion on every node",
          Evidence::Scenario(&[
            "types_fold_orders_by_hlc_not_observed_at",
            "i8_blocking_check_conclusion_is_arrival_order_independent",
          ])),
    ]),
    (12, &[c(
        "a verdict is bound to the base it reviewed; revise resets unfinalized verdicts and never a finalized merge",
        Evidence::Deferred(
            "M4 Phase 5 - a verdict carries no base reference, there is no revise event \
             (`ProposalEventKind` is Opened/Verdict/Withdrawn/Comment) and the fold checks only \
             7.1(b), so a stale-diff approval can still merge (Section 4 [impl]; architecture.md \
             Section 14), owed with the quorum/revise rules of Section 13",
        ),
    )]),
    (13, &[
        c("the blocking gate is recomputed by the fold: a merge verdict on a failing proposal folds to blocked and commits nothing",
          Evidence::Scenario(&[
            "p23_a_blocked_merge_verdict_does_not_reach_canon",
            "p23_a_blocked_gate_merge_grants_nothing",
            "i8_blocking_check_conclusion_is_arrival_order_independent",
            "p23_a_well_formed_merge_passes_its_checks_and_commits",
          ])),
        c("a reported check result is advisory; a forged pass cannot promote",
          Evidence::Structural(
            "`ProposalEventKind` has no check-report variant (Opened, Verdict, Withdrawn, Comment), so \
             no event can carry a result for the fold to trust; `fold_proposals` runs \
             `blocking_failures` itself over the log for every proposal carrying a merge verdict",
          )),
    ]),
    (14, &[
        c("loading an effect twice is harmless",
          Evidence::Structural(
            "there are no effect events to load twice: `ProposalEventKind` carries no \
             tier_promoted/entities_merged variant, every effect is folded from the verdict \
             (`gate_grants`, merge forwarding) and the tally is a boolean, so a second copy of a \
             verdict is a second observation with the same content address, which the log dedups",
          )),
        c("duplicate entity-merge proposals do not diverge, canonicalized by canonical id order",
          Evidence::Characterized(
            &["p6_contradictory_merge_cycle_is_convergent_and_surfaced"],
            "M4 Phase 5 - opposite-direction merges converge, but by hop-capped iteration parity, \
             which the case pins as not a principled rule; the canonical-id order of the text is \
             the Section 13 open decision on canonicalization, owed with the quorum/revise rules",
          )),
    ]),
    (15, &[c(
        "an automatic verdict counts only if the fold re-validates its routing premises at merge time",
        Evidence::Deferred(
            "M4+ - the auto-merge policy executor does not exist (Section 13; resolution-identity.md \
             Section 3 keeps the top band human), the informative checks it would re-validate are not \
             computed, impact radius waits on I7's fixed base, and the fold cannot tell an automatic \
             verdict from a human one",
        ),
    )]),
    (16, &[
        c("merge is absorbing: no later or concurrent verdict cancels a valid merge",
          Evidence::Scenario(&["i16_merge_absorbs_over_conflicting_reject_in_any_order"])),
        c("reject is provisional: a late valid merge raises it to merged",
          Evidence::Scenario(&["i16_merge_absorbs_over_conflicting_reject_in_any_order"])),
        c("the blocking conclusion moves blocked -> merged only, never the reverse",
          Evidence::Scenario(&[
            // The missing target's arrival unblocks the same verdict.
            "i8_blocking_check_conclusion_is_arrival_order_independent",
            "p23_a_blocked_gate_merge_grants_nothing",
          ])),
        c("a reversal of a promotion is a new proposal",
          Evidence::Scenario(&[
            "p23_demotion_overrides_below_base",
            "p3_a_merged_split_reverses_the_merge_it_names",
          ])),
    ]),
    (18, &[
        c("a consolidation pass emits read-only signals and candidates and commits nothing",
          Evidence::Scenario(&[
            "p7_curation_generates_candidates_and_commits_nothing",
            "merge_suggestions_never_commit",
          ])),
        c("the console's accept is a verdict_cast observation, never a projection or log write",
          Evidence::Scenario(&[
            // One /api/resolve act is a proposal plus a Console verdict in the trail.
            "viz_resolve_settles_a_contested_belief",
            "p23_a_proposal_alone_changes_nothing_only_the_verdict_commits",
          ])),
        c("a recall acceptance stays a human's direct act even from the console",
          Evidence::Scenario(&[
            "i17_a_recall_merge_without_the_console_marker_never_folds_to_merged",
            "i17_the_agent_surface_refuses_a_recall_merge_and_the_log_is_unchanged",
          ])),
    ]),
];

// docs/resolution.md Section 8 - belief resolution (R rows).
const RESOLUTION_REGISTRY: &[(u8, &[Clause])] = &[
    (1, &[
        c("the belief is computed by a replaceable pure policy behind a port",
          Evidence::Structural(
            "`ResolutionPolicy` is a core trait with one method over a `BeliefCandidate` slice, held \
             by the engine as `Arc<dyn ResolutionPolicy>` and swapped with `Engine::with_policy`; the \
             belief folds and `reproject` reach the rule only through it, so a second policy is a \
             type implementing the trait, not an edit to the fold",
          )),
        c("no projection write encodes a decision the policy did not make: reproject recomputes the belief from the unchanged log",
          Evidence::Scenario(&[
            "p1_reprojection_rederives_without_touching_the_log",
            "incremental_write_equals_replay",
            // The representative is the policy's choice, not first arrival.
            "p16_canonical_name_selection_is_arrival_order_free",
          ])),
    ]),
    (2, &[c(
        "selection is effective tier, then ordering HLC, then observation id - no wall clock, no arrival order",
        Evidence::Scenario(&[
            // core lib.rs - each step, and slice-order independence.
            "tier_weighted_selection_order",
            // The id tiebreak named through the engine under tied HLCs.
            "aliases_accumulate_and_converge",
            // Recency within a tied band, for kinds and for type definitions.
            "p6_kind_conflict_surfaces_contested_and_console_confirm_settles_it",
            "type_def_conflict_surfaces_contested",
        ]),
    )]),
    (3, &[
        c("confidence never selects",
          Evidence::Structural(
            "`BeliefCandidate` - the policy's whole input - carries value, effective tier, ordering \
             HLC and observation id and no confidence field, so `choose` has nothing to read; a \
             policy that weights confidence must first change the input type",
          )),
        c("confidence is carried verbatim and an unstated confidence stays unstated",
          Evidence::Scenario(&[
            "unstated_confidence_is_distinct_from_full_confidence",
            "p2_a_workspace_rekey_carries_provenance_that_a_reingest_would_restamp",
          ])),
    ]),
    (4, &[
        c("a wire claim never evaluates above HostSigned, at the policy input and at every read surface",
          Evidence::Scenario(&[
            "evaluated_tier_caps_remote_claimed",
            "f13_read_path_evaluates_remote_claim_at_host_signed",
            "p18_rekey_and_migration_clamp_a_synced_claim_to_its_evaluation",
          ])),
        c("only a merged gate event under the Console ceiling reaches HumanConfirmed",
          Evidence::Scenario(&[
            "p6_kind_conflict_surfaces_contested_and_console_confirm_settles_it",
            "p18_agent_surface_promotion_caps_at_host_signed",
            "p18_an_agent_surface_verdict_cannot_grant_human_confirmed",
          ])),
        c("a local writer cannot self-declare a tier",
          Evidence::Structural(
            "`ObserveInput` has no tier field (content, workspace, source_ref, confidence, \
             on_behalf_of, derived_from, entities, relations) and the engine stamps the default, so \
             a client-declared tier is not a value the ingest door can receive",
          )),
    ]),
    (5, &[
        c("a merged demotion can push a target below its base evaluation and a merged promotion above it",
          Evidence::Scenario(&[
            "p6_kind_conflict_surfaces_contested_and_console_confirm_settles_it",
            "p23_demotion_overrides_below_base",
            // The retrieval weight consumes the same evaluation.
            "p18_a_merged_demotion_lowers_the_recall_weight_of_its_target",
          ])),
        // R5 as revised in 2026-10 (docs/dreaming.md 5.7): the events stack in verdict order, and a
        // kind moves a target only its own way - a demotion that asked for a higher tier used to
        // promote, and a promotion that asked for a lower one used to demote.
        c("merged gate events on one target apply in the order of their representative merge verdicts, \
           each from the tier the previous left, and a store fed the log in another order agrees",
          Evidence::Scenario(&["p16_gate_events_apply_in_verdict_order_from_the_tier_each_left"])),
        c("a merged demotion never leaves its target above the tier it held, and a merged promotion \
           never below",
          Evidence::Scenario(&[
            "p18_a_merged_demotion_never_raises_its_target",
            "p18_a_merged_promotion_never_lowers_its_target",
          ])),
        c("the belief diff of an open gate proposal shows the tier the fold would grant, not the tier \
           it requests",
          Evidence::Scenario(&["p23_the_belief_diff_shows_what_the_merge_will_grant"])),
    ]),
    (6, &[
        c("contested iff distinct values survive at a tied top tier; a higher tier resolves silently in the projection",
          Evidence::Scenario(&[
            "contested_iff_top_tier_ties",
            "p6_kind_conflict_surfaces_contested_and_console_confirm_settles_it",
            "type_def_conflict_surfaces_contested",
          ])),
        c("contested status is part of the projection and converges with it",
          Evidence::Scenario(&[
            "cross_node_reprojection_converges",
            "p16_partitioned_and_duplicated_delivery_converges",
          ])),
    ]),
    (7, &[
        c("a conflict trust resolved stays listed in the curation report and the defeated assertion stays queryable",
          Evidence::Scenario(&[
            "p6_kind_conflict_surfaces_contested_and_console_confirm_settles_it",
            "viz_resolve_settles_a_contested_belief",
            "p6_contradictory_merge_cycle_is_convergent_and_surfaced",
          ])),
        c("a defeated assertion is reinstated by re-resolution when the tier landscape changes",
          // Demoting the winner makes the surviving side the belief again, with no edit.
          Evidence::Scenario(&["p23_demotion_overrides_below_base"])),
    ]),
    (8, &[
        c("the surface marker is engine-stamped; the reserved namespace is refused at every local ingest door",
          Evidence::Scenario(&[
            "p18_reserved_surface_namespace_is_refused_at_every_ingest_door",
            "surface_markers_live_under_the_reserved_prefix",
          ])),
        c("the ceiling is applied by the fold reading the marker off the log, never by the write path",
          Evidence::Scenario(&[
            "verdict_ceiling_by_surface_marker",
            // A console-marked verdict planted store-side grants through the fold.
            "p23_a_blocked_gate_merge_grants_nothing",
            "p18_agent_surface_promotion_caps_at_host_signed",
          ])),
        c("the ceiling is the highest among a promotion's merge verdicts, so a later merge raises a \
           grant and never lowers it",
          Evidence::Scenario(&[
            "p18_a_console_merge_after_an_agent_merge_raises_the_grant",
            "p18_a_console_verdict_of_its_own_after_the_merge_raises_the_grant",
          ])),
    ]),
    (9, &[
        c("mediation enters as events: a counter-assertion, a proposal, a verdict",
          Evidence::Scenario(&[
            "viz_resolve_settles_a_contested_belief",
            "p6_kind_conflict_surfaces_contested_and_console_confirm_settles_it",
          ])),
        c("there is no API by which a human edits the belief directly",
          Evidence::Structural(
            "the store port is split: `Engine::store()` hands out `AssertionStore` (append to the log, \
             read the graph) and `put_entity`/`add_relation` exist only on `KnowledgeStore`, which \
             the engine holds and calls from the folds alone - the viewer, the MCP tools and the CLI \
             reach no projection write (the P1 mechanism)",
          )),
    ]),
];

// docs/resolution-identity.md - entity identity (IR rows, list items scattered through the sections).
const IDENTITY_REGISTRY: &[(u8, &[Clause])] = &[
    (1, &[
        c("an entity's asserted aliases are its own id's spellings minus the representative - none \
           dropped, none duplicated",
          Evidence::Scenario(&[
            "aliases_accumulate_and_converge",
            "p3_a_new_spelling_accumulates_and_never_displaces",
            // A merged-away name joins the canonical row's aliases.
            "get_entity_forwards_a_merged_id",
          ])),
        c("the alias set is identical on nodes with equal logs",
          Evidence::Scenario(&[
            "aliases_accumulate_and_converge",
            "p16_partitioned_and_duplicated_delivery_converges",
          ])),
    ]),
    (2, &[c(
        "no code path turns a similarity score into a merge without a verdict observation",
        Evidence::Scenario(&[
            "merge_suggestions_never_commit",
            "p7_curation_generates_candidates_and_commits_nothing",
        ]),
    )]),
    (3, &[c(
        "for any log state the incremental projection of the last write equals the row reproject would produce",
        Evidence::Scenario(&[
            "incremental_write_equals_replay",
            "incremental_write_equals_replay_for_relations",
            // The observe folds from the log its commit leaves (crash-recovery.md Section 3a): a
            // re-arrival's absorbed row, and a gate naming the row that only now arrives.
            "an_engine_write_leaves_a_re_arrivals_entry",
            "an_observe_folds_the_gate_that_names_its_row",
        ]),
    )]),
    (4, &[c(
        "the stored embedding corresponds to the current name+aliases text or is absent, never silently stale",
        Evidence::Scenario(&["embedding_recomputed_on_alias_change"]),
    )]),
    (5, &[c(
        "type-definition conflicts surface in the same contested/competitor shape as entity kinds, settled by one mediation act",
        Evidence::Scenario(&["type_def_conflict_surfaces_contested"]),
    )]),
    (6, &[c(
        "an induced type candidate is lineage-bearing, lowest-trust and gated; hyperedges remain a reference, never a judge",
        Evidence::Deferred(
            "M5 - naming the induced type is the extractor's probabilistic work (Section 7 [impl]), so \
             no tbox_change candidate is generated and the test the document names for it is named \
             for M5 rather than written; the reify half that shipped asserts an A-Box group entity, \
             not a type",
        ),
    )]),
];

// docs/negotiated-surface.md Section 8 - the negotiated surface (N rows). The table lists
// N1-N5, N11, N12, N6-N10; the numbers are compared as a set.
const NEGOTIATED_REGISTRY: &[(u8, &[Clause])] = &[
    (1, &[
        c("negotiation happens in the background health loop only",
          Evidence::Structural(
            "the map has two writers and both sit in the daemon's health loop: the success arm \
             inserts under `surfaces.write()` and the failure arm calls `record_ping(.., None, 0)`. \
             The MCP crate never writes it - `route` (sync lib.rs) and `sync_status` take \
             `surfaces.read()` only",
          )),
        c("a tool handler reads the cached map and does no network I/O to obtain it",
          Evidence::Scenario(&[
            // Both hosts are closed ports, and the round still skips exactly the host the cached
            // map says refused. A handler that negotiated would have found both unreachable, hence
            // unknown, hence consulted - and skipped neither.
            "a_narrowed_round_names_the_hosts_it_skipped",
            "routing_on_the_negotiated_map_records_nothing",
          ])),
    ]),
    (2, &[c(
        "the map is link-local runtime state, never written to the observation log",
        // The log is byte-identical before and after a narrowed round.
        Evidence::Scenario(&["routing_on_the_negotiated_map_records_nothing"]),
    )]),
    (3, &[
        c("the map may only remove a host from a round",
          Evidence::Scenario(&["routing_narrows_on_a_refusal_and_never_on_ignorance"])),
        c("it never extends share_workspaces: a read-authorization answer decides no write",
          Evidence::Structural(
            "`route(links, surfaces, workspace)` returns a partition of its `links` argument and \
             reads nothing else (sync lib.rs); the share list is checked at each fan-out site before \
             `route` is consulted and is never passed to it, so a host's answer has no path into \
             what leaves - a_remote_search_does_not_leave_for_an_unshared_workspace pins the \
             share-list check running first",
          )),
    ]),
    (4, &[c(
        "an unreachable host yields unknown, never an empty grant set",
        Evidence::Scenario(&["a_failed_check_records_unknown_and_not_an_empty_grant"]),
    )]),
    (5, &[
        c("a narrowed sync_push or sync_pull names the hosts it skipped as not-admitted",
          Evidence::Scenario(&["a_narrowed_round_names_the_hosts_it_skipped"])),
        c("a narrowed federated search names the hosts it skipped",
          Evidence::Scenario(&["a_narrowed_round_names_the_hosts_it_skipped"])),
    ]),
    (11, &[c(
        "a host is dropped only on an explicit refusal; unknown is consulted",
        Evidence::Scenario(&[
            "routing_narrows_on_a_refusal_and_never_on_ignorance",
            "a_failed_check_records_unknown_and_not_an_empty_grant",
            "a_narrowed_round_names_the_hosts_it_skipped",
        ]),
    )]),
    (12, &[c(
        "narrowing applies to fan-out, not to a one-shot command naming one target",
        Evidence::Structural(
            "the CLI's one-shot round calls `SyncClient::sync_workspace(store, node, ws, share, keys)`, \
             which takes no `NegotiatedSurfaces`; `supragnosis_sync::route` has exactly three callers, \
             the daemon's fan-out handlers, and a one-shot process builds no map because it runs no \
             health loop",
        ),
    )]),
    (6, &[
        c("the difference is three buckets, never the intersection",
          Evidence::Scenario(&["the_surface_difference_reports_both_directions_of_disagreement"])),
        c("sync_status and the viewer's federation blob carry the buckets with their time",
          Evidence::Scenario(&[
              "a_configuration_workaround_reaches_the_operator_surface",
              "the_viewer_blob_carries_the_buckets_and_their_time",
          ])),
    ]),
    (7, &[
        c("an answer carries the time it was negotiated, and only an answer does",
          Evidence::Scenario(&["a_failed_check_records_unknown_and_not_an_empty_grant"])),
        c("the map is never a premise for a durable conclusion",
          Evidence::Deferred(
            "a claim about every future consumer: the only consumer today calls `route` inside \
             each handler and caches nothing, so there is nothing yet for a case to catch doing \
             otherwise - the F21 row says the same. Revisit when something wants to keep a \
             routing decision",
          )),
    ]),
    (8, &[
        c("a sync credential or link mistake narrows or disables federation and the node starts",
          Evidence::Scenario(&[
            // Both shapes -> per-server wins, flat keys reported IGNORED; no token -> no links and a
            // "federation is OFF" note, not an Err.
            "config_parses_and_rejects_typos",
            // Plain HTTP off loopback and an unreadable CA drop the link with a note.
            "the_bearer_only_crosses_the_network_encrypted_to_a_verified_host",
            "a_node_that_admits_itself_is_reported_and_ignored",
          ])),
        c("every workaround is reported in sync_status, not only at boot",
          Evidence::Scenario(&["a_configuration_workaround_reaches_the_operator_surface"])),
    ]),
    (9, &[
        c("an entry naming this node is dropped through every construction path, and said so",
          Evidence::Scenario(&[
            "a_node_is_never_its_own_peer_through_either_path",
            "a_node_that_admits_itself_is_reported_and_ignored",
          ])),
        c("the file is left alone",
          Evidence::Structural(
            "the drop happens in two pure functions over the parsed section - `drop_self_admission` \
             returns notes (cli engine_setup.rs) and `PeerDirectory` filters the id in `derive` (sync \
             http.rs) - and neither is handed the config path, so the file is not something they \
             can reach; the one writer of supragnosis.toml is the narrowing act",
          )),
    ]),
    (10, &[c(
        "a host advertises the caller's own grants, never its inventory",
        Evidence::Scenario(&["ping_answers_with_the_callers_own_grants_and_not_the_hosts_inventory"]),
    )]),
];

// docs/crash-recovery.md Section 5 - the owed-projection ledger (K rows). Built.
const CRASH_RECOVERY_REGISTRY: &[(u8, &[Clause])] = &[
    (1, &[
        c("every add_observation writes its owed entry, and only a clear removes it, on every adapter",
          Evidence::Scenario(&["every_append_owes_its_projection_until_cleared"])),
        c("the entry is written in the same store transaction as the row",
          Evidence::Structural(
            "in the redb adapter the OWED insert sits inside the write transaction that inserted \
             the row, between the row insert and the single `txn.commit()`, so a crash cannot leave \
             one without the other; the in-memory adapter inserts both under one write lock",
          )),
        c("an engine writer commits its row and its projection in one store transaction",
          Evidence::Scenario(&[
            "a_projected_commit_lands_whole_and_owes_nothing",
            "an_engine_write_that_fails_leaves_nothing_written",
          ])),
        c("no append path can do neither",
          Evidence::Structural(
            "the port has two log-append methods: `add_observation`, which writes the ledger entry \
             itself, and `commit_projected`, which writes the projection in the row's transaction \
             (one redb write transaction; the in-memory adapter holds every table's lock across the \
             writes). `commit_projected` is on `KnowledgeStore`, so a caller holding only the narrow \
             port - the sync crate's `apply` - has `add_observation` alone, which is the path \
             every_append_owes_its_projection_until_cleared exercises",
          )),
        c("appends from before the ledger existed are owed once, at the first ledger-aware open",
          Evidence::Scenario(&["a_store_from_before_the_ledger_is_owed_in_full_once"])),
    ]),
    (2, &[
        c("the engine's writers record no entry and clear none",
          Evidence::Scenario(&[
            "a_completed_write_owes_nothing",
            "a_projected_commit_lands_whole_and_owes_nothing",
          ])),
        c("a reproject clears the workspace it projected and no other",
          Evidence::Scenario(&["a_reproject_repays_only_its_own_workspace"])),
        c("a reproject clears only the entries it read before it began",
          Evidence::Scenario(&["a_reproject_leaves_an_entry_that_arrived_while_it_ran"])),
        c("the hub re-materializes after a pull or push that stamped rows",
          Evidence::Scenario(&["a_pull_that_stamps_rows_re_materializes_them"])),
        c("no writer clears an entry it did not read, a re-arrival's included",
          Evidence::Scenario(&["an_engine_write_leaves_a_re_arrivals_entry"])),
    ]),
    (3, &[
        c("a writer that opens a store with owed entries re-projects exactly those workspaces",
          Evidence::Scenario(&[
            "an_append_whose_projection_never_ran_is_projected_at_the_next_open",
            "redb_owed_projections_survive_a_reopen",
          ])),
        c("the repayment runs before the process serves a read or accepts a write",
          Evidence::Scenario(&["a_daemon_repays_what_it_owes_before_it_serves"])),
    ]),
    (4, &[
        c("a process ending between append and projection leaves an entry the next open repays",
          Evidence::Scenario(&[
            // The crash is the engine dropped after an append through the narrow port; the ledger
            // outlives the process.
            "an_append_whose_projection_never_ran_is_projected_at_the_next_open",
            "redb_owed_projections_survive_a_reopen",
            "a_store_from_before_the_ledger_is_owed_in_full_once",
          ])),
        c("an engine write whose commit fails leaves nothing written",
          Evidence::Scenario(&["an_engine_write_that_fails_leaves_nothing_written"])),
        c("a reproject whose write fails leaves the entry for the next open",
          Evidence::Scenario(&["a_reproject_that_fails_leaves_its_entry"])),
    ]),
    (5, &[
        c("/api/health carries the ledger's size and the last recovery",
          Evidence::Scenario(&["health_reports_owed_projections_and_the_last_recovery"])),
        c("supragnosis status carries the ledger's size and the last recovery",
          // The status document's `store` object is held to the fixture's keys owed_projections
          // and last_recovery; the human-readable "recovered at start" line is not pinned.
          Evidence::Scenario(&["status_json_matches_its_example"])),
    ]),
];

/// Retired in 0.11.0 with the Settings page's Server section (settings-page.md Section 3.1): the page
/// has no field that takes a credential.
const RETIRED_SERVER_PANE: &str = "retired in 0.11.0: the Settings page lost its Server section, and no field on it takes a credential";

/// Removed in 0.11.0 (remote-server.md Section 13): there are no server profiles, and the bridge
/// reaches only this machine's loopback daemon, the address `parse_loopback_addr` admits.
const REMOVED_PROFILES: &str = "removed in 0.11.0: no server profile exists, and `bridge_cmd` dials only the loopback address `parse_loopback_addr` admits";

// docs/remote-server.md Section 8 - the hub's agent surface (R rows).

/// remote-server.md Section 13: the remote MCP surface and the hub's read tier were removed in
/// 0.11.0, so each R and V clause holds by their absence.
const REMOVED_SURFACE: &str = "removed in 0.11.0 (remote-server.md Section 13): the hub serves only sync and pairing, so no route serves /mcp or /viz/ and no principal is admitted";

const REMOTE_SERVER_REGISTRY: &[(u8, &[Clause])] = &[
    (1, &[
        c("the local MCP daemon binds loopback only",
          Evidence::Scenario(&["parse_loopback_addr_accepts_loopback_rejects_public"])),
        c("MCP leaves loopback only on the hub's listener, and only with TLS",
          Evidence::Structural(REMOVED_SURFACE)),
        c("a non-loopback listener needs at least one admitted node or open invitation, principals \
           having gone in 0.11.0",
          Evidence::Scenario(&[
            "bind_guard_enforces_f10",
            // `serve` assembles the count: the allowlist plus what the extra surface admits.
            "an_admission_beside_the_allowlist_passes_the_bind_guard",
          ])),
        c("a listener that cannot start leaves the rest of the daemon serving",
          Evidence::Scenario(&["a_listener_that_cannot_open_leaves_the_node_serving"])),
        c("an open invitation is an admission too",
          Evidence::Scenario(&[
            "a_listener_that_cannot_open_leaves_the_node_serving",
            "an_admission_beside_the_allowlist_passes_the_bind_guard",
          ])),
    ]),
    (2, &[c(
        "every remote request is authenticated as exactly one admitted principal; none is anonymous",
        Evidence::Structural(REMOVED_SURFACE),
    )]),
    (3, &[
        c("every tool has a declared remote policy, and a tool without one is refused",
          Evidence::Structural(REMOVED_SURFACE)),
        c("a principal reads and writes only granted workspaces, enumeration and ids included",
          Evidence::Structural(REMOVED_SURFACE)),
    ]),
    (4, &[
        c("a remote write is on_behalf_of the principal; a client's claim cannot replace it",
          Evidence::Structural(REMOVED_SURFACE)),
        c("a remote write is recorded at no higher than AgentExtracted",
          Evidence::Structural(REMOVED_SURFACE)),
        c("a remote write is recorded with host = the hub",
          Evidence::Structural(REMOVED_SURFACE)),
    ]),
    (5, &[
        c("another node's content is served only with that node's consent for the workspace",
          Evidence::Structural(REMOVED_SURFACE)),
        c("without consent the answer is a refusal naming the origin, never a partial view",
          Evidence::Structural(REMOVED_SURFACE)),
    ]),
    (6, &[
        c("no credential appears in an AI app's configuration",
          Evidence::Scenario(&["registrations_run_the_bridge_and_carry_no_secret"])),
        c("no credential appears on a command line",
          Evidence::Structural(REMOVED_SURFACE)),
        c("the bridge and the CLI read the credential from a 0600 file",
          // The bridge reads this machine's token file, which `write_secret` makes 0600; the
          // profiles' credential files went with the profiles in 0.11.0 (Section 13).
          Evidence::Scenario(&["the_state_directory_and_its_secrets_are_closed_to_other_accounts"])),
    ]),
    (7, &[c(
        "review, define_type and the sync_* tools are refused on the remote surface",
        Evidence::Structural(REMOVED_SURFACE),
    )]),
    (8, &[
        c("a remote profile URL is HTTPS, or plain HTTP to loopback only",
          Evidence::Structural(REMOVED_SURFACE)),
        c("there is no option to skip verification",
          Evidence::Structural(REMOVED_SURFACE)),
    ]),
];

// docs/remote-viewer.md Section 8 - the hub's read tier (V rows). Steps 0-1 of Section 10 are
// built; steps 2 (the relay) and 3 (the app) are not.
const REMOTE_VIEWER_REGISTRY: &[(u8, &[Clause])] = &[
    (1, &[
        c("a read-tier request without an admitted credential is answered 401 before any route",
          Evidence::Structural(REMOVED_SURFACE)),
        c("the page and its assets are behind the same admission as the API",
          Evidence::Structural(REMOVED_SURFACE)),
    ]),
    (2, &[
        c("every path on the read tier has a declared policy, and an undeclared one is refused",
          // Router paths == policy table in both directions; an unknown path answers 404 at runtime.
          Evidence::Structural(REMOVED_SURFACE)),
        c("no path changes state, and the console's verdict path is unreachable",
          // /api/review, /api/reify, /api/federation, /api/health -> 403; POST -> 405.
          Evidence::Structural(REMOVED_SURFACE)),
    ]),
    (3, &[
        c("enumeration, an omitted workspace and a named one resolve against the grants",
          Evidence::Structural(REMOVED_SURFACE)),
        c("`*` is the union of grants, computed per workspace and merged",
          Evidence::Structural(REMOVED_SURFACE)),
        c("an id outside the grants is answered as an unknown id, on both surfaces",
          Evidence::Structural(REMOVED_SURFACE)),
        c("the event stream is filtered to the reader's grants",
          Evidence::Structural(REMOVED_SURFACE)),
    ]),
    (4, &[c(
        "a union including a workspace the hub may not serve is refused whole, with the reason",
        Evidence::Structural(REMOVED_SURFACE),
    )]),
    (5, &[c(
        "the credential is read per request from its 0600 file and sent only as a header",
        Evidence::Structural(REMOVED_SURFACE),
    )]),
    (6, &[c(
        "the relay verifies TLS, relays only GET, and cannot outlive the app that started it",
        Evidence::Structural(REMOVED_SURFACE),
    )]),
    (7, &[c(
        "the remote stream carries knowledge changes in readable, servable workspaces only",
        Evidence::Structural(REMOVED_SURFACE),
    )]),
    (8, &[c(
        "on a remote profile each failure state has its own page, never an empty graph",
        Evidence::Structural(REMOVED_SURFACE),
    )]),
    (9, &[c(
        "the local viewer is unchanged: a 0600 unix socket, the full console, no credential",
        Evidence::Scenario(&[
            "viz_socket_is_owner_only_and_review_needs_no_browser_headers",
            "p17_socket_directory_denies_foreign_users_before_the_socket_mode",
        ]),
    )]),
];

/// One design document's invariant family: the file, the id prefix its rows use, and the registry
/// rows that give each invariant an evidence state. The coupling that used to exist for the F axis
/// alone - an invariant written into the document is a failure here until it is given a state -
/// now holds for every document that declares invariants, because the hole it closes was not
/// specific to federation: an invariant anywhere could be written with no accounting at all.
struct Family {
    doc: &'static str,
    text: &'static str,
    /// The letters before the number: `F`, `I`, `IR`, `PR`, ... One document, one prefix.
    prefix: &'static str,
    rows: &'static [(u8, &'static [Clause])],
}

/// Every invariant family the design documents declare. The federation rows keep their own const
/// above; the rest follow it in the same shape. A document that grows an invariant table is added
/// here, or `design_docs_declare_every_invariant` names it.
const FAMILIES: &[Family] = &[
    Family {
        doc: "docs/federation.md",
        text: FEDERATION_DOC,
        prefix: "F",
        rows: FEDERATION_REGISTRY,
    },
    Family { doc: "docs/pairing.md", text: PAIRING_DOC, prefix: "PA", rows: PAIRING_REGISTRY },
    Family {
        doc: "docs/inspector.md",
        text: include_str!("../../../docs/inspector.md"),
        prefix: "D",
        rows: INSPECTOR_REGISTRY,
    },
    Family {
        doc: "docs/client-connect.md",
        text: include_str!("../../../docs/client-connect.md"),
        prefix: "C",
        rows: CLIENT_CONNECT_REGISTRY,
    },
    Family {
        doc: "docs/recall.md",
        text: include_str!("../../../docs/recall.md"),
        prefix: "RC",
        rows: RECALL_REGISTRY,
    },
    Family {
        doc: "docs/usage.md",
        text: include_str!("../../../docs/usage.md"),
        prefix: "UL",
        rows: USAGE_REGISTRY,
    },
    Family {
        doc: "docs/daemon-lifecycle.md",
        text: include_str!("../../../docs/daemon-lifecycle.md"),
        prefix: "L",
        rows: DAEMON_LIFECYCLE_REGISTRY,
    },
    Family {
        doc: "docs/settings-page.md",
        text: include_str!("../../../docs/settings-page.md"),
        prefix: "S",
        rows: SETTINGS_PAGE_REGISTRY,
    },
    Family {
        doc: "docs/consolidation.md",
        text: include_str!("../../../docs/consolidation.md"),
        prefix: "C",
        rows: CONSOLIDATION_REGISTRY,
    },
    Family {
        doc: "docs/excision.md",
        text: include_str!("../../../docs/excision.md"),
        prefix: "E",
        rows: EXCISION_REGISTRY,
    },
    Family {
        doc: "docs/unmerge.md",
        text: include_str!("../../../docs/unmerge.md"),
        prefix: "S",
        rows: UNMERGE_REGISTRY,
    },
    Family {
        doc: "docs/prompts.md",
        text: include_str!("../../../docs/prompts.md"),
        prefix: "PR",
        rows: PROMPTS_REGISTRY,
    },
    Family {
        doc: "docs/proposal-workflow.md",
        text: include_str!("../../../docs/proposal-workflow.md"),
        prefix: "I",
        rows: PROPOSAL_REGISTRY,
    },
    Family {
        doc: "docs/resolution.md",
        text: include_str!("../../../docs/resolution.md"),
        prefix: "R",
        rows: RESOLUTION_REGISTRY,
    },
    Family {
        doc: "docs/resolution-identity.md",
        text: include_str!("../../../docs/resolution-identity.md"),
        prefix: "IR",
        rows: IDENTITY_REGISTRY,
    },
    Family {
        doc: "docs/negotiated-surface.md",
        text: include_str!("../../../docs/negotiated-surface.md"),
        prefix: "N",
        rows: NEGOTIATED_REGISTRY,
    },
    Family {
        doc: "docs/crash-recovery.md",
        text: include_str!("../../../docs/crash-recovery.md"),
        prefix: "K",
        rows: CRASH_RECOVERY_REGISTRY,
    },
    Family {
        doc: "docs/remote-server.md",
        text: include_str!("../../../docs/remote-server.md"),
        prefix: "R",
        rows: REMOTE_SERVER_REGISTRY,
    },
    Family {
        doc: "docs/remote-viewer.md",
        text: include_str!("../../../docs/remote-viewer.md"),
        prefix: "V",
        rows: REMOTE_VIEWER_REGISTRY,
    },
    Family {
        doc: "docs/semantic-retrieval.md",
        text: include_str!("../../../docs/semantic-retrieval.md"),
        prefix: "SR",
        rows: SEMANTIC_RETRIEVAL_REGISTRY,
    },
    Family {
        doc: "docs/dreaming.md",
        text: include_str!("../../../docs/dreaming.md"),
        prefix: "DR",
        rows: DREAMING_REGISTRY,
    },
    Family {
        doc: "docs/design-system.md",
        text: include_str!("../../../docs/design-system.md"),
        prefix: "U",
        rows: DESIGN_SYSTEM_REGISTRY,
    },
    Family {
        doc: "docs/onboarding.md",
        text: include_str!("../../../docs/onboarding.md"),
        prefix: "O",
        rows: ONBOARDING_REGISTRY,
    },
    Family {
        doc: "docs/e2e.md",
        text: include_str!("../../../docs/e2e.md"),
        prefix: "J",
        rows: E2E_REGISTRY,
    },
    Family {
        doc: "docs/i18n.md",
        text: include_str!("../../../docs/i18n.md"),
        prefix: "LG",
        rows: I18N_REGISTRY,
    },
];

/// The invariant numbers a document declares under one prefix, first occurrence of each, in
/// document order. Three row shapes are in use and all are read: a bold table row `| **E1** |`, a
/// plain table row `| I1 |`, and a list item `- **F1**` or `- **IR1**:`. The id must end right
/// after its digits (`**`, `|` or ` |`), so prefix `R` does not swallow an `IR` row and a heading
/// cell such as `| Invariant |` is not a row. A later table that cites the same ids (a closure
/// map, a test plan) repeats numbers already seen and adds nothing.
fn documented_rows(text: &str, prefix: &str) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::new();
    for line in text.lines() {
        let l = line.trim_start();
        let rest = if let Some(r) = l.strip_prefix("| **") {
            r
        } else if let Some(r) = l.strip_prefix("- **") {
            r
        } else if let Some(r) = l.strip_prefix("| ") {
            r
        } else {
            continue;
        };
        let Some(rest) = rest.strip_prefix(prefix) else {
            continue;
        };
        let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
        if digits.is_empty() {
            continue;
        }
        let after = &rest[digits.len()..];
        if !(after.starts_with("**") || after.starts_with(" |") || after.starts_with('|')) {
            continue;
        }
        if let Ok(n) = digits.parse::<u8>() {
            if !out.contains(&n) {
                out.push(n);
            }
        }
    }
    out
}

/// Every document with an invariant table is a family here. Scanned by shape rather than listed by
/// hand, so a new document's table cannot sit unaccounted the way F21 once did: the prefixes a
/// document uses are read off its rows, and each (document, prefix) pair must be a [`Family`].
#[test]
fn design_docs_declare_every_invariant() {
    let mut missing: Vec<String> = Vec::new();
    for (doc, text) in DESIGN_DOCS {
        // The prefixes this document's rows use: the letters before the digits of every row-shaped
        // line. Principles.md has no invariant rows; its coupling is `every_principle_declares_its_evidence`.
        let mut prefixes: Vec<String> = Vec::new();
        for line in text.lines() {
            let l = line.trim_start();
            let rest = if let Some(r) = l.strip_prefix("| **") {
                r
            } else if let Some(r) = l.strip_prefix("- **") {
                r
            } else if let Some(r) = l.strip_prefix("| ") {
                r
            } else {
                continue;
            };
            let letters: String = rest.chars().take_while(char::is_ascii_uppercase).collect();
            if letters.is_empty() || letters.len() > 2 {
                continue;
            }
            let tail = &rest[letters.len()..];
            let digits: String = tail.chars().take_while(char::is_ascii_digit).collect();
            let after = &tail[digits.len()..];
            if digits.is_empty()
                || !(after.starts_with("**") || after.starts_with(" |") || after.starts_with('|'))
            {
                continue;
            }
            // A principle row (`| P7 |` in a document's own alignment table) cites principles.md,
            // which has its own registry; it is not a family of that document.
            if letters == "P" {
                continue;
            }
            if !prefixes.contains(&letters) {
                prefixes.push(letters);
            }
        }
        for p in prefixes {
            if !FAMILIES.iter().any(|f| f.doc == *doc && f.prefix == p) {
                missing.push(format!("{doc}: rows under prefix {p} have no Family here"));
            }
        }
    }
    assert!(
        missing.is_empty(),
        "design documents declare invariants the registry does not account for:\n  {}",
        missing.join("\n  ")
    );
}

/// A section number a reference may name: digits, at most one lowercase letter, then dotted
/// digits - `6`, `6d`, `3.4`, `14.1`. Returns the token and the rest of the text.
fn section_token(s: &str) -> Option<(&str, &str)> {
    let mut end = s.chars().take_while(char::is_ascii_digit).count();
    if end == 0 {
        return None;
    }
    if s[end..].starts_with(|c: char| c.is_ascii_lowercase())
        && !s[end + 1..].starts_with(|c: char| c.is_ascii_alphabetic())
    {
        end += 1;
    }
    while s[end..].starts_with('.') {
        let digits = s[end + 1..].chars().take_while(char::is_ascii_digit).count();
        if digits == 0 {
            break;
        }
        end += 1 + digits;
    }
    if s[end..].starts_with(|c: char| c.is_ascii_alphanumeric()) {
        return None;
    }
    Some((&s[..end], &s[end..]))
}

/// The section numbers a document's headings declare: `## 6. Title`, `### 6a. Title`,
/// `### 3.4 Title`, `## Section 2 ...`.
fn documented_sections(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    for line in text.lines() {
        let hashes = line.chars().take_while(|c| *c == '#').count();
        if !(2..=4).contains(&hashes) {
            continue;
        }
        let rest = line[hashes..].trim_start();
        let rest = rest.strip_prefix("Section ").unwrap_or(rest);
        if let Some((token, after)) = section_token(rest) {
            if after.starts_with('.') || after.starts_with(char::is_whitespace) {
                out.push(token);
            }
        }
    }
    out
}

/// A reference from one design document into another must land: `federation.md Section 5`,
/// `federation.md 6d`, `remote-server.md 4.3`, `unmerge.md S1/S8`. The registry checks that each
/// clause declares evidence, never that prose is true, and a pointer is the one kind of prose a
/// gate can check. Five had gone stale at once - a flooring rule cited a section of its own
/// document that held none, a "line ~504" had drifted, a companion named the other document's
/// closure map as the list of what it revised - and a reader following any of them found nothing,
/// or the wrong thing. This catches the first kind: a section heading or an invariant row that
/// does not exist. Whether an existing target says what the citing sentence claims stays a review
/// question (Appendix B).
/// An invariant id: one or two capitals and digits, ending at a non-alphanumeric - `F20`, `IR2`.
fn id_token(s: &str) -> Option<(&str, &str, &str)> {
    let letters = s.chars().take_while(char::is_ascii_uppercase).count();
    let digits = s[letters..].chars().take_while(char::is_ascii_digit).count();
    let end = letters + digits;
    if !(1..=2).contains(&letters)
        || digits == 0
        || s[end..].starts_with(|c: char| c.is_ascii_alphanumeric())
    {
        return None;
    }
    Some((&s[..letters], &s[letters..end], &s[end..]))
}

/// Checks a list of section numbers - `3`, `3/8a`, `3, 4`, `10 and 11` - against `target`'s
/// headings, and returns the text after the list.
fn check_sections<'a>(
    src: &str,
    name: &str,
    target: &str,
    mut rest: &'a str,
    dangling: &mut Vec<String>,
) -> &'a str {
    let sections = documented_sections(target);
    while let Some((token, tail)) = section_token(rest) {
        if !sections.contains(&token) {
            dangling.push(format!("{src}: {name} Section {token} - no such heading"));
        }
        let next = ["/", ", ", " and ", "/ "]
            .iter()
            .find_map(|sep| tail.strip_prefix(sep))
            .filter(|t| section_token(t).is_some());
        match next {
            Some(t) => rest = t,
            None => return tail,
        }
    }
    rest
}

/// Checks a list of invariant ids - `F20`, `R3/R5`, `F17, F20` - against `name`'s invariant rows
/// (or principles.md's principles). An uppercase token that is no family's prefix anywhere, such as
/// a milestone `M4`, is not an invariant reference and ends the list.
fn check_ids(src: &str, name: &str, mut rest: &str, dangling: &mut Vec<String>) {
    let doc = format!("docs/{name}");
    while let Some((prefix, number, tail)) = id_token(rest) {
        let n: u8 = number.parse().unwrap_or(0);
        if name == "principles.md" && prefix == "P" {
            if !documented_principles().iter().any(|(p, _)| *p == n) {
                dangling.push(format!("{src}: {name} {prefix}{number} - no such principle"));
            }
        } else if !FAMILIES.iter().any(|f| f.prefix == prefix) {
            return;
        } else {
            match FAMILIES.iter().find(|f| f.doc == doc && f.prefix == prefix) {
                Some(f) if documented_rows(f.text, prefix).contains(&n) => {}
                Some(_) => dangling.push(format!("{src}: {name} {prefix}{number} - no such row")),
                None => dangling.push(format!(
                    "{src}: {name} {prefix}{number} - {name} has no invariants under {prefix}"
                )),
            }
        }
        let next = ["/", ", "]
            .iter()
            .find_map(|sep| tail.trim_start().strip_prefix(sep))
            .map(str::trim_start)
            .filter(|t| id_token(t).is_some());
        match next {
            Some(t) => rest = t,
            None => return,
        }
    }
}

/// A reference must land on a section or an invariant that exists. Named references -
/// `federation.md Section 5`, `federation.md 6d`, `remote-server.md 4.3`, `unmerge.md S1/S8`,
/// `principles.md P18` - are checked against the named document, and a bare `Section N` against
/// the citing document's own headings, so a reference into another document has to name it. The
/// registry checks that each clause declares evidence, never that prose is true, and a pointer is
/// the one kind of prose a gate can check. Five had gone stale at once - a flooring rule cited a
/// section of its own document that held none, a "line ~504" had drifted, a companion named the
/// other document's closure map as the list of what it revised - and a reader following any of
/// them found nothing, or the wrong thing. Whether an existing target says what the citing
/// sentence claims stays a review question (Appendix B).
#[test]
fn design_docs_cross_references_resolve() {
    let text_of = |name: &str| {
        DESIGN_DOCS
            .iter()
            .find(|(doc, _)| doc.strip_prefix("docs/") == Some(name))
            .map(|(_, t)| *t)
    };
    let mut dangling: Vec<String> = Vec::new();
    for (src, text) in DESIGN_DOCS {
        // A reference can wrap across lines, inside a blockquote too, so read the text as one line.
        let flat = text
            .lines()
            .map(|l| {
                let l = l.trim_start();
                l.strip_prefix('>').unwrap_or(l).trim_start()
            })
            .collect::<Vec<_>>()
            .join(" ");
        // Where each named reference's own text begins, so the bare pass below skips it.
        let mut named_at: Vec<usize> = Vec::new();
        for (at, _) in flat.match_indices(".md") {
            let start = flat[..at]
                .char_indices()
                .rev()
                // Digits too: e2e.md is a document, and reading it as "e.md" let its sections be
                // checked against whichever document mentioned it.
                .find(|(_, c)| !(c.is_ascii_lowercase() || c.is_ascii_digit() || *c == '-'))
                .map_or(0, |(i, c)| i + c.len_utf8());
            if start == at {
                continue;
            }
            let name = &flat[start..at + 3];
            let Some(target) = text_of(name) else {
                continue;
            };
            let after = &flat[at + 3..];
            let after =
                after.strip_prefix(')').or_else(|| after.strip_prefix('`')).unwrap_or(after);
            let after = after.strip_prefix("'s").unwrap_or(after);
            if !after.starts_with(' ') {
                continue;
            }
            let after = after.trim_start();
            named_at.push(flat.len() - after.len());
            let listed = ["Sections ", "Section ", "sections ", "section "]
                .iter()
                .find_map(|w| after.strip_prefix(w));
            if let Some(rest) = listed {
                // `Section 4.3, R3, R5`: ids may follow the sections in the same list.
                let tail = check_sections(src, name, target, rest, &mut dangling);
                if let Some(ids) = tail.strip_prefix(", ") {
                    check_ids(src, name, ids, &mut dangling);
                }
                continue;
            }
            // A bare number is a section only when it carries a letter or a dot (`6d`, `4.3`):
            // a plain `7` after a document name is too often something else to read as one.
            if let Some((token, _)) = section_token(after) {
                if token.contains(|c: char| c == '.' || c.is_ascii_lowercase()) {
                    check_sections(src, name, target, after, &mut dangling);
                }
                continue;
            }
            check_ids(src, name, after, &mut dangling);
        }
        // A bare `Section N` is this document's own.
        let own = src.strip_prefix("docs/").unwrap_or(src);
        for word in ["Section ", "Sections ", "section ", "sections "] {
            for (pos, _) in flat.match_indices(word) {
                let inside_a_word =
                    flat[..pos].chars().next_back().is_some_and(|c| c.is_ascii_alphabetic());
                if named_at.contains(&pos) || inside_a_word {
                    continue;
                }
                check_sections(src, own, text, &flat[pos + word.len()..], &mut dangling);
            }
        }
    }
    dangling.sort();
    dangling.dedup();
    assert!(
        dangling.is_empty(),
        "references that land nowhere (a reference into another document names it):\n  {}",
        dangling.join("\n  ")
    );
}

/// The design documents, which make "guarded by <test>" claims of their own - test-plan tables in
/// resolution.md / resolution-identity.md, and the compliance ledger in architecture.md. Those
/// claims are the same shape of promise as this registry and were rotting the same way: five names
/// in resolution.md's table pointed at tests that had been renamed years of commits earlier.
const DESIGN_DOCS: &[(&str, &str)] = &[
    ("docs/principles.md", PRINCIPLES_DOC),
    ("docs/architecture.md", include_str!("../../../docs/architecture.md")),
    ("docs/resolution.md", include_str!("../../../docs/resolution.md")),
    (
        "docs/resolution-identity.md",
        include_str!("../../../docs/resolution-identity.md"),
    ),
    ("docs/proposal-workflow.md", include_str!("../../../docs/proposal-workflow.md")),
    ("docs/federation.md", include_str!("../../../docs/federation.md")),
    // Names no tests yet - nothing in it is built. Listed now so that the first "guarded by <test>"
    // sentence it grows is checked from the day it is written, rather than on the day someone
    // remembers this list exists.
    ("docs/excision.md", include_str!("../../../docs/excision.md")),
    // Same reason as excision.md: specified, unbuilt, and listed before it names a guard rather
    // than after. Unlike excision it reverses something that already ships, so the first test it
    // names will be one that an existing behaviour has to keep passing.
    ("docs/unmerge.md", include_str!("../../../docs/unmerge.md")),
    // Same reason again, with one difference worth naming: this one specifies the surface that
    // three unmet clauses across three principles are all waiting on (P7 demotion, P18
    // trust-weighted recall, P23's effect-less `recall` kind), so the tests it eventually names
    // will be cited from three registry rows rather than one.
    ("docs/consolidation.md", include_str!("../../../docs/consolidation.md")),
    // Listed on the day it was written rather than the day it grows a guard, like the three above.
    // It carries one difference: the invariant it implements, F21, is already a registry row, so the
    // first test it names has somewhere to be cited FROM as well as checked against.
    (
        "docs/negotiated-surface.md",
        include_str!("../../../docs/negotiated-surface.md"),
    ),
    // Listed on the day it was written, like the documents above. The guard it promises is of a
    // different kind: it checks the viewer's source, the way the escaping guard in the viz crate
    // does, so the first test it names will live there rather than beside the engine.
    ("docs/inspector.md", include_str!("../../../docs/inspector.md")),
    // Listed the day it was written. Its guards will live in the CLI crate, where the lifecycle
    // decision is a pure function over what launchctl and the socket report.
    ("docs/daemon-lifecycle.md", include_str!("../../../docs/daemon-lifecycle.md")),
    // Listed the day it was written. Its guards span two crates - the ledger is the store's, the
    // repayment the engine's - so the store and engine tests join SOURCES as they are named.
    ("docs/crash-recovery.md", include_str!("../../../docs/crash-recovery.md")),
    // Listed the day it was written. Its guards will live in the CLI crate, beside the lifecycle's,
    // since the bridge and `connect` are CLI subcommands the desktop app calls.
    ("docs/client-connect.md", include_str!("../../../docs/client-connect.md")),
    // Listed the day it was written. Its guards live beside the capture hook's, in the CLI crate.
    ("docs/recall.md", include_str!("../../../docs/recall.md")),
    // Listed the day it was written. Its guards live in the MCP crate's tests and the CLI's hook.
    ("docs/usage.md", include_str!("../../../docs/usage.md")),
    // Listed the day it was written. Its guards will split between the CLI (profiles, principals)
    // and the MCP crate, where the remote policy table and its every-tool-is-classified test live.
    ("docs/remote-server.md", include_str!("../../../docs/remote-server.md")),
    // Listed the day it was written. Its guards will split between the viz crate, where the read
    // tier's path policy table and its every-path-is-classified test live, and the CLI (the relay).
    ("docs/remote-viewer.md", include_str!("../../../docs/remote-viewer.md")),
    // Listed the day it was written. Its guards live in the app workspace, which this test cannot
    // reach; the shell's source joins SOURCES so the test names it cites are still checked.
    ("docs/settings-page.md", include_str!("../../../docs/settings-page.md")),
    // Four documents that were never listed: the prompts (built, with a PR table), the
    // compatibility contracts, the sync-correctness defects and the store migration. None named a
    // test when listed, so the first guard any of them cites is checked from that day.
    ("docs/prompts.md", include_str!("../../../docs/prompts.md")),
    ("docs/compatibility.md", include_str!("../../../docs/compatibility.md")),
    ("docs/sync-correctness.md", include_str!("../../../docs/sync-correctness.md")),
    ("docs/store-migration.md", include_str!("../../../docs/store-migration.md")),
    // Listed the day it was written. Its guards will split between the CLI (setup, first contact on
    // the daemon) and the app workspace, whose source SOURCES already scans.
    ("docs/onboarding.md", include_str!("../../../docs/onboarding.md")),
    ("docs/e2e.md", include_str!("../../../docs/e2e.md")),
    (
        "docs/semantic-retrieval.md",
        include_str!("../../../docs/semantic-retrieval.md"),
    ),
    ("docs/dreaming.md", include_str!("../../../docs/dreaming.md")),
    // Listed the day it was written. Its guards are source tripwires in the viz crate, the kind
    // inspector.md's D1 guard set, plus a token test that reads the three stylesheets.
    ("docs/design-system.md", include_str!("../../../docs/design-system.md")),
    // Listed when its step 3 was split: other documents now name its sections (compatibility.md
    // names the join's wire), and those names are read against it rather than as their own.
    ("docs/pairing.md", PAIRING_DOC),
    // Listed the day it was written. Its guards will split between the viz crate (the viewer's words
    // and the site's twins) and the app workspace, whose source SOURCES already scans.
    ("docs/i18n.md", include_str!("../../../docs/i18n.md")),
];

/// Sources scanned for the declared test names. Embedded at compile time, so this test performs no
/// IO and cannot go stale against a moved file without failing to build.
const SOURCES: &[&str] = &[
    // This file too: a document may name one of the registry's own guards (principles.md Appendix
    // B names the cross-reference check), and that claim is held to the same standard.
    include_str!("principle_coverage.rs"),
    include_str!("principle_scenarios.rs"),
    include_str!("policy_cases.rs"),
    include_str!("recall_eval.rs"),
    include_str!("read_path_cost.rs"),
    include_str!("principles_page.rs"),
    include_str!("../src/lib.rs"),
    include_str!("../src/types.rs"),
    include_str!("../src/proposal_types.rs"),
    include_str!("../src/observe.rs"),
    include_str!("../src/curation.rs"),
    include_str!("../src/propose.rs"),
    include_str!("../src/review.rs"),
    include_str!("../src/proposals.rs"),
    include_str!("../src/gate.rs"),
    include_str!("../src/diffs.rs"),
    include_str!("../src/forwarding.rs"),
    include_str!("../src/belief.rs"),
    include_str!("../src/projection.rs"),
    include_str!("../src/maintenance.rs"),
    include_str!("../src/read.rs"),
    include_str!("../src/search.rs"),
    include_str!("../src/graph.rs"),
    include_str!("../src/tests/mod.rs"),
    include_str!("../src/tests/folds.rs"),
    include_str!("../src/tests/ingest.rs"),
    include_str!("../src/tests/curation.rs"),
    include_str!("../../supragnosis-core/src/lib.rs"),
    include_str!("../../supragnosis-core/src/provenance.rs"),
    include_str!("../../supragnosis-core/src/signing.rs"),
    include_str!("../../supragnosis-core/src/apps.rs"),
    include_str!("../../supragnosis-core/src/observation.rs"),
    include_str!("../../supragnosis-core/src/belief.rs"),
    include_str!("../../supragnosis-core/src/graph.rs"),
    include_str!("../../supragnosis-core/src/query.rs"),
    include_str!("../../supragnosis-core/src/store.rs"),
    include_str!("../../supragnosis-core/src/secret.rs"),
    include_str!("../../supragnosis-core/src/embed.rs"),
    include_str!("../../supragnosis-core/src/events.rs"),
    include_str!("../../supragnosis-core/src/tests.rs"),
    include_str!("../../supragnosis-store/src/lib.rs"),
    include_str!("../../supragnosis-store/src/redb_store.rs"),
    include_str!("../../supragnosis-store/tests/port_conformance.rs"),
    include_str!("../../supragnosis-sync/src/lib.rs"),
    include_str!("../../supragnosis-sync/src/http/mod.rs"),
    include_str!("../../supragnosis-sync/src/http/tls.rs"),
    include_str!("../../supragnosis-sync/src/http/wire.rs"),
    include_str!("../../supragnosis-sync/src/http/server.rs"),
    include_str!("../../supragnosis-sync/src/http/handlers.rs"),
    include_str!("../../supragnosis-sync/src/http/client.rs"),
    include_str!("../../supragnosis-sync/src/http/tests.rs"),
    include_str!("../../supragnosis-mcp/tests/mcp_surface.rs"),
    include_str!("../../supragnosis-mcp/tests/usage.rs"),
    include_str!("../../supragnosis-mcp/tests/sync_round.rs"),
    include_str!("../../supragnosis-cli/src/hub.rs"),
    include_str!("../../supragnosis-cli/tests/lifecycle_exit.rs"),
    include_str!("../../supragnosis-cli/src/invite.rs"),
    include_str!("../../supragnosis-cli/src/join.rs"),
    include_str!("../../supragnosis-cli/src/pair.rs"),
    include_str!("../../supragnosis-viz/tests/http.rs"),
    include_str!("../../supragnosis-viz/tests/design_tokens.rs"),
    include_str!("../../supragnosis-viz/tests/landing.rs"),
    include_str!("../../supragnosis-viz/tests/principles.rs"),
    include_str!("../../supragnosis-viz/tests/type_band.rs"),
    include_str!("../../supragnosis-viz/tests/words.rs"),
    include_str!("../../supragnosis-viz/tests/controls.rs"),
    include_str!("../../supragnosis-viz/tests/screens.rs"),
    include_str!("../../supragnosis-viz/tests/settle.rs"),
    include_str!("../../supragnosis-viz/tests/places.rs"),
    include_str!("../../supragnosis-viz/tests/type_scale.rs"),
    include_str!("../../supragnosis-viz/tests/shapes.rs"),
    include_str!("../../supragnosis-viz/tests/tooltips.rs"),
    include_str!("../../supragnosis-viz/tests/list.rs"),
    include_str!("../../supragnosis-viz/tests/titlebar.rs"),
    include_str!("../../supragnosis-viz/tests/scale.rs"),
    include_str!("../../supragnosis-viz/tests/icons.rs"),
    include_str!("../../supragnosis-viz/tests/notices.rs"),
    include_str!("../../supragnosis-viz/tests/review.rs"),
    include_str!("../../supragnosis-viz/tests/place.rs"),
    include_str!("../../supragnosis-viz/tests/key.rs"),
    include_str!("../../supragnosis-viz/tests/empty.rs"),
    include_str!("../../supragnosis-viz/tests/holds.rs"),
    include_str!("../../supragnosis-viz/tests/keys.rs"),
    include_str!("../../supragnosis-viz/src/lib.rs"),
    include_str!("../../supragnosis-viz/src/server.rs"),
    include_str!("../../supragnosis-viz/src/routes.rs"),
    include_str!("../../supragnosis-viz/src/read_api.rs"),
    include_str!("../../supragnosis-viz/src/act_api.rs"),
    include_str!("../../supragnosis-viz/src/resolve_api.rs"),
    include_str!("../../supragnosis-cli/src/main.rs"),
    include_str!("../../supragnosis-cli/src/config.rs"),
    include_str!("../../supragnosis-cli/src/embedding.rs"),
    include_str!("../../supragnosis-cli/src/engine_setup.rs"),
    include_str!("../../supragnosis-cli/src/sync_wiring.rs"),
    include_str!("../../supragnosis-cli/src/store_cmds.rs"),
    include_str!("../../supragnosis-cli/src/connect_cli.rs"),
    include_str!("../../supragnosis-cli/src/setup_cli.rs"),
    include_str!("../../supragnosis-cli/src/pairing_cli.rs"),
    include_str!("../../supragnosis-cli/src/serve.rs"),
    include_str!("../../supragnosis-cli/src/managers.rs"),
    include_str!("../../supragnosis-cli/src/daemon_ctl.rs"),
    include_str!("../../supragnosis-cli/src/service.rs"),
    include_str!("../../supragnosis-cli/src/fed.rs"),
    include_str!("../../supragnosis-cli/src/json_contract.rs"),
    include_str!("../../supragnosis-cli/src/lifecycle.rs"),
    include_str!("../../supragnosis-cli/src/bridge.rs"),
    include_str!("../../supragnosis-cli/src/connect.rs"),
    include_str!("../../supragnosis-cli/src/connect/json_edit.rs"),
    include_str!("../../supragnosis-cli/src/connect/clients.rs"),
    include_str!("../../supragnosis-cli/src/connect/capture.rs"),
    include_str!("../../supragnosis-cli/src/hook.rs"),
    include_str!("../../supragnosis-cli/src/setup.rs"),
    include_str!("../../supragnosis-embed/src/lib.rs"),
    include_str!("../../supragnosis-embed/src/fastembed_provider.rs"),
    include_str!("../../supragnosis-cli/tests/golden_stores.rs"),
    include_str!("../../supragnosis-cli/tests/daemon_exit.rs"),
    include_str!("../../supragnosis-cli/tests/embed_reset.rs"),
    // The agent surface's own unit tests (design-system.md Section 29.15).
    include_str!("../../supragnosis-mcp/src/lib.rs"),
    include_str!("../../supragnosis-mcp/src/dto.rs"),
    include_str!("../../supragnosis-mcp/src/usage.rs"),
    include_str!("../../supragnosis-mcp/src/sync.rs"),
    include_str!("../../supragnosis-mcp/src/tools.rs"),
    include_str!("../../supragnosis-mcp/src/handler.rs"),
    include_str!("../../supragnosis-mcp/src/resources.rs"),
    include_str!("../../supragnosis-mcp/src/reply.rs"),
    // The desktop shell is its own workspace, but its tests are named by client-connect.md and
    // daemon-lifecycle.md like any other guard, so its source is scanned too.
    include_str!("../../../app/src/apps.rs"),
    include_str!("../../../app/src/cli.rs"),
    include_str!("../../../app/src/daemon.rs"),
    include_str!("../../../app/src/menu.rs"),
    include_str!("../../../app/src/proxy.rs"),
    include_str!("../../../app/src/settings.rs"),
    include_str!("../../../app/src/splash.rs"),
    include_str!("../../../app/src/tray.rs"),
    include_str!("../../../app/src/welcome.rs"),
    include_str!("../../../app/src/window.rs"),
    include_str!("../../../app/src/main.rs"),
    include_str!("../../../app/src/tests.rs"),
    include_str!("../../../app/src/page_tests.rs"),
];

/// One row per principle in `docs/principles.md`, in order, each carrying the clauses that
/// principle actually demands. The name is the document's own (see
/// [`every_principle_declares_its_evidence`]); the clauses come from architecture.md Section 14,
/// which already partitions each principle into what is satisfied and what is owed - in prose.
/// This is that partition as data, so the owed half cannot be read past.
const REGISTRY: &[(u8, &str, &[Clause])] = &[
    (1, "Assertion-Belief Separation", &[
        c("the graph is a projection: re-deriving it from the log reproduces it exactly",
          Evidence::Scenario(&[
            "observations_carry_assertions_in_log",
            "p1_reprojection_rederives_without_touching_the_log",
            "incremental_write_equals_replay",
            // The clause says "the graph"; the guard above reads entities. Relations were the half
            // nobody checked, and they diverged - observe stamped an edge with the attestation of the
            // call that wrote it while reprojection used the authoring attestation, so a replay could
            // move an edge's tier with no change in the log. Both run one fold now, and this is the
            // half of the claim that had no evidence.
            "incremental_write_equals_replay_for_relations",
        ])),
        // The clause above says re-deriving the graph from the log reproduces it. That is only true
        // while nothing writes a row the log never knew about, which was a convention and is now a
        // type. The convention did hold - the whole workspace has exactly two calls to the projection
        // writes, both inside the folds - but the author's own store still carries 35 entity rows no
        // observation asserts, from an era when something did reach for the handle. They survive every
        // re-projection, never cross the sync wire, and a replay cannot reproduce them.
        //
        // No test can guard this: it would have to enumerate callers that do not exist yet.
        c("no API may write a fact that did not pass through an assertion directly into the graph",
          Evidence::Structural(
            "The store port is split: `AssertionStore` appends to the log and reads the graph, and \
             `KnowledgeStore: AssertionStore` adds `put_entity`/`add_relation`. The engine holds the \
             full trait and is the only thing that does - `Engine::store()` hands out the narrow one, \
             so the sync crate applying replicated events, the MCP tools and the CLI cannot reach the \
             projection writes. Knowledge enters through a fold or not at all.",
        )),
        c("a generator proposes; nothing but a verdict commits",
          Evidence::Scenario(&["merge_suggestions_never_commit"])),
        // A read may reuse the rows it already loaded, but only where reusing them is
        // indistinguishable from reading again - otherwise the projection stops being a function
        // of the log and starts being a function of when it was looked at.
        c("a read is answered from the log as it stands, not from a stale view of it",
          Evidence::Scenario(&[
            "a_read_context_reuses_rows_only_while_that_changes_nothing",
            "a_shared_context_answers_what_separate_reads_answer",
            "a_read_walks_the_log_once",
            "a_read_does_not_query_the_store_per_item",
        ])),
        // Half a refusal and half a permission, so the guard asserts both: a non-assertion is
        // refused before the log, and notation variance is NOT (normalizing is the projection's job).
        c("ingest validates well-formedness and nothing beyond it",
          Evidence::Scenario(&["formless_assertions_are_rejected_before_logging"])),
    ]),
    (2, "Provenance First, Identity as Delegation Chain", &[
        c("an attestation carries its acting host, principal, workspace and time, and an unstated \
           confidence stays unstated",
          Evidence::Scenario(&[
            "confidence_out_of_range_is_rejected",
            "unstated_confidence_is_distinct_from_full_confidence",
            // A workspace re-key carries acting host / principal / observed_at / confidence
            // verbatim, where a re-ingest through observe would restamp them all.
            "p2_a_workspace_rekey_carries_provenance_that_a_reingest_would_restamp",
            // Attribution follows the authoring attestation (earliest effective HLC), not the
            // sort-first host or the latest observed_at of an absorbed union.
            "p2_proposal_attribution_names_the_authoring_attestation",
        ])),
        c("a peer's claimed tier is stored verbatim, because the log is audit",
          Evidence::Scenario(&["f13_sync_apply_stores_senders_self_declared_tier_verbatim"])),
        c("at least one attestation, refused at ingest at the schema level",
          Evidence::Scenario(&[
            "p2_an_observation_without_an_attestation_is_refused_at_ingest",
            "an_unattested_observation_is_refused",
          ])),
        // P2's third and fourth Enforcement bullets had no clause (2026-10 closure review).
        c("a query result can carry its provenance: a hit dereferences to its observation, with its \
           attestations and delegation chain",
          Evidence::Scenario(&["mcp_resource_graph_surface"])),
        c("a relayed attestation is authenticated by its origin's signature, not by the relay",
          Evidence::Scenario(&[
            "signature_roundtrip_verifies_and_tamper_fails",
            "apply_verifies_rejects_and_stays_idempotent",
          ])),
        // The second Enforcement bullet's other half: clause 1 records the chain, and nothing reads
        // its absence (2026-12-15 principle audit, M4).
        c("an observation with no delegation chain is treated lower in trust evaluation",
          Evidence::Deferred(
            "not built: evaluated_tier reads the claimed tier and the sync stamp, never \
             on_behalf_of, so a chain-less observation ranks by its tier alone, and with one \
             person behind every agent there is no one else to rank it below. Revisit when a \
             second principal shares a workspace or an import brings in observations without a \
             chain (M4 Phase 5)",
        )),
    ]),
    (3, "Supersede, Don't Delete", &[
        c("a re-arrival merges monotonically and drops nothing, in any order",
          Evidence::Scenario(&[
            "absorb_union_is_order_independent_and_idempotent",
            "p3_a_new_spelling_accumulates_and_never_displaces",
            "log_retains_all_attestations_on_reobservation",
            // The same demand asked of the port rather than of one backend: absorb is what
            // `add_observation` promises, so an adapter that replaced the row would satisfy every
            // engine-level test above and still destroy provenance.
            "reobservation_absorbs_attestations_and_lineage",
            "reobservation_converges_regardless_of_arrival_order",
            // The live-set door supersedes only within one workspace: a cross-workspace re-key
            // keeps both rows live, so the unscoped view drops nothing a scoped view still shows.
            "p3_a_rekey_keeps_the_source_row_live_in_the_unscoped_view",
            // A renamed name leaves the unscoped view only once every row has its copy, and the
            // workspace list still names it (workspace-rename.md D3).
            "p3_a_renamed_name_leaves_the_unscoped_view_only_with_every_row_copied",
        ])),
        c("a destruction demand leaves an absorbing tombstone that propagates and refuses re-ingest",
          Evidence::Deferred(
            "M4 Phase 5 - the first multi-principal deployment is the first time such a demand can \
             arrive from someone who is not the operator (architecture.md Section 14)",
        )),
        c("every encoding the log has ever used stays readable",
          Evidence::Scenario(&[
            // Append-only cuts both ways: a row that stops parsing is destroyed in effect. While one
            // store held every era, this was a permanent read shim inside that adapter. The store
            // changed, so the demand moved rather than lapsed: the encodings this build cannot read
            // are still readable by the release that wrote them, and the guard below makes skipping
            // that release fail loudly instead of starting empty beside a full store - which is the
            // only way the old rows could actually be lost.
            "a_legacy_store_is_recognised_by_its_rocksdb_marker",
            "an_unmigrated_store_is_refused_with_the_way_out",
            // The redb era: a store a real release wrote, read back whole by this build
            // (compatibility.md Section 5). Before it, every format test built its rows with the
            // structs under test, so an encoding change passed them all.
            "the_format_2_store_v0_4_7_wrote_reads_whole",
        ])),
        c("a relation accumulates attestations the way an entity and an observation do",
          Evidence::Scenario(&[
            "p3_a_relation_accumulates_its_attestations",
            "p3_a_merged_edge_counts_the_support_of_every_row",
          ])),
        // Named by three documents and tracked by none until now: P3 demands it here, P15 demands
        // both directions of it, and proposal-workflow.md counts "entity-merge / split" as one of
        // the five gated intents. The implementation shipped five kinds with the split half missing,
        // so a merge is the only canon change with no way back.
        c("entity merge preserves history, so un-merge is possible",
          Evidence::Scenario(&[
            "p3_a_merged_split_reverses_the_merge_it_names",
            // The reversal is worth nothing if the band immediately asks to undo it, so the
            // suppression guard is part of this clause holding rather than a separate nicety.
            "p19_a_split_pair_is_never_suggested_again",
        ])),
        c("a re-materialization concurrent with an observe cannot interleave",
          Evidence::Scenario(&["p3_a_reproject_and_an_observe_do_not_interleave"])),
    ]),
    (4, "Bi-Temporality", &[
        // Capture is the half that cannot be added retroactively, so it is the half that must be
        // guarded now even though the query logic is not built.
        c("both time axes are captured at ingest, into the log and the projection",
          Evidence::Scenario(&["relation_valid_interval_is_captured_in_log_and_projection"])),
        c("as_of_valid / as_of_recorded time travel, and the asserted close of a disproven \
           relation's valid interval",
          Evidence::Deferred(
            "M3c - blocked on the explicit negative assertion Principle 5 does not model yet. \
             Capture is complete for what ingest writes, but not for a row a workspace re-key or \
             migrate copies: the copy keeps the source's observed_at verbatim, as P2 requires, \
             and records no time of its own, so as_of_recorded could not place it. A recorded_at \
             on the copy is owed. Revisit when as_of_recorded is built",
        )),
    ]),
    (5, "Open World Assumption", &[
        c("absence is a well-formed answer, never an error",
          Evidence::Scenario(&[
            "p5_absent_entity_is_none_not_error",
            // Asked of every read on the port, on every adapter: the clause is about the storage
            // layer's whole surface, and one entity lookup is one of eight places it could break.
            "absence_reads_as_absence_never_as_error",
            // And at the agent surface: get_entity and get_proposal answer found:false.
            "mcp_protocol_surface_end_to_end",
        ])),
        c("absent is distinguished from unavailable, rather than collapsing into an empty result",
          Evidence::Scenario(&[
            "merge_band_reports_whether_it_could_run_and_over_how_much",
            "p5_a_diff_for_an_unenforced_kind_reports_uncomputable_not_empty",
        ])),
        // The answer alphabet and the refuse-or-unknown rule (2026-10 revision) had no clause.
        c("each value of the answer alphabet stays its own - unavailable, uncomputable, withheld \
           and truncated never collapse into not found",
          Evidence::Scenario(&[
            "merge_band_reports_whether_it_could_run_and_over_how_much",
            "p5_a_diff_for_an_unenforced_kind_reports_uncomputable_not_empty",
            "wire_auth_rejects_bad_token_and_unshared_workspace",
            "a_brief_is_fenced_bounded_and_writes_nothing",
          ])),
        c("a destroyed id answers as destroyed, recording the act and never the content",
          Evidence::Deferred(
            "M4 Phase 5 with excision (excision.md E2) - no tombstone exists, so the alphabet's \
             destroyed value has nothing to answer for yet",
        )),
        c("an id outside the caller's grants answers as unknown, and a named scope outside them is \
           refused by name",
          Evidence::Structural(
            "since 0.11.0 the only caller with grants is a sync peer, and the sync API takes \
             workspaces, never ids: one the hub does not share with it is refused by name \
             (wire_auth_rejects_bad_token_and_unshared_workspace); the remote surface that took \
             ids was removed (remote-server.md Section 13)",
          )),
    ]),
    (6, "Contradiction Is Signal", &[
        c("a conflict that trust does not settle surfaces as contested instead of resolving silently",
          Evidence::Scenario(&[
            "p6_kind_conflict_surfaces_contested_and_console_confirm_settles_it",
            "p6_contradictory_merge_cycle_is_convergent_and_surfaced",
            "contested_iff_top_tier_ties",
        ])),
        c("a contradiction between relations is surfaced too",
          Evidence::Deferred(
            "M3c/M5 - relations coexist rather than conflict until an explicit negative assertion \
             exists to contradict them with",
        )),
        c("a defeated assertion stays in the log and is reinstated by re-resolution",
          Evidence::Scenario(&["p23_demotion_overrides_below_base"])),
    ]),
    (7, "Forgetting as Demotion, Consolidation as Re-Projection", &[
        c("consolidation generates candidates and commits none of them",
          Evidence::Scenario(&[
            "merge_suggestions_never_commit",
            "name_variants_stop_being_offered_once_a_merge_is_open",
            "p7_curation_generates_candidates_and_commits_nothing",
        ])),
        c("forgetting happens as retrieval demotion at idle, never as deletion",
          Evidence::Deferred(
            "M6 ([consolidation.md](../../../docs/consolidation.md)) - the generate side landed early \
             with M3.5, and Section 8 step 1 has now landed too: the weight is computed and \
             reported as `demotion_candidates`. The clause stays unmet because nothing \
             consumes it - `fuse_rrf` still fuses by rank position alone (step 2), and a \
             weight that ranks nothing forgets nothing")),
        // The 2026-10 revision of the probabilistic-consolidation bullet (consolidation.md C10/C11).
        c("a generated summary is never stored by the server",
          Evidence::Scenario(&["a_brief_is_fenced_bounded_and_writes_nothing"])),
        c("a consolidation output enters the log only as a gated candidate's derived, lowest-trust, \
           lineage-bearing enrichment",
          Evidence::Deferred(
            "M5 with the extractor port - the proposal-workflow.md 14.1 enrichment path is unbuilt, \
             and consolidation.md C11 carries the same debt",
        )),
    ]),
    (8, "Clarity", &[
        // The clause with teeth is a refusal, checked on both entry points: a passing-path test
        // cannot tell an enforced validator from a deleted one.
        c("a type cannot enter the vocabulary without a natural-language definition",
          Evidence::Scenario(&["p8_a_type_definition_without_a_description_is_refused_on_both_paths"])),
        c("a description already captured, an entity's or a relation's, is never erased by a later \
           omission, and a blank description is an omission",
          Evidence::Scenario(&["p8_description_survives_reobservation_without_one"])),
        c("a relation type reads its direction from its name, and relates_to is the one catch-all, \
           treated as not yet classified",
          Evidence::Deferred(
            "M5 with the induction track - a relation name is a review judgment with no predicate, \
             and no fold treats relates_to as unclassified; it is an ordinary kind everywhere",
        )),
    ]),
    (9, "Coherence", &[
        c("conflicting definitions of one type surface as contested",
          Evidence::Scenario(&["type_def_conflict_surfaces_contested"])),
        // A structural contradiction is a bug, unlike a contradiction between assertions - so it
        // blocks the merge rather than merely surfacing.
        c("a name defined on both T-Box axes is surfaced, and blocks a tbox_change merge",
          Evidence::Scenario(&[
            "type_axis_collision_is_a_signal",
            "p23_a_blocked_merge_verdict_does_not_reach_canon",
        ])),
        c("subtype cycles and domain/range coherence are checked",
          Evidence::Deferred(
            "Revisit when subtyping is introduced - no subtype hierarchy exists in the T-Box, so \
             this clause has nothing to bite on yet",
        )),
        c("inference rules are tested for non-derivation of contradictions",
          Evidence::Deferred(
            "Revisit when the first inference rule lands - the system derives nothing from the \
             T-Box today, so there is no rule for a test to hold",
        )),
    ]),
    (10, "Extendibility / Open-Closed", &[
        c("the domain vocabulary extends through the log without touching the core model",
          Evidence::Scenario(&[
            "types_fold_orders_by_hlc_not_observed_at",
            "p10_define_type_refuses_a_core_meta_type_name",
          ])),
        // Three 0.x eras changed the assertion encoding; `migrate` is that path honored rather
        // than promised.
        c("a change to the core model comes with a migration path",
          Evidence::Scenario(&[
            "legacy_id_rows_never_cross_the_wire",
            "p14_migration_rekeys_an_act_without_duplicating_it",
          ])),
    ]),
    (11, "Minimal Commitment, Induced Schema", &[
        c("second-order structure is a derived view identified by its member set, coexisting with \
           binary relations rather than replacing them",
          Evidence::Scenario(&[
            "hypergraph_recovers_co_assertion",
            "hypergraph_dedup_by_member_set_accumulates_sources",
            "p15_hypergraph_membership_forwards_accepted_merges",
        ])),
        c("promoting a recurring context is an ordinary gated assertion that carries its lineage",
          Evidence::Scenario(&["p11_reify_asserts_group_with_lineage"])),
        // P11 fixes the T-Box's scope at the workspace, and this registry had no row for it - so the
        // demand had no guard, and the all-workspaces glossary merged same-named types out of
        // unrelated workspaces without anything noticing. The clause omission is the more useful half
        // of that finding: the completeness test couples to the PRINCIPLE set, so a principle can be
        // present while one of its demands is missing entirely.
        c("the T-Box is scoped to the workspace - an all-workspaces read is a union of glossaries, \
           not one glossary",
          Evidence::Scenario(&["p11_the_all_workspaces_glossary_does_not_merge_across_workspaces"])),
        c("type candidates are induced from repeated co-occurrence",
          Evidence::Deferred(
            "M5 with the Extractor port - the substrate exists, but naming an induced type is \
             probabilistic and belongs with the extractor (IR6)",
        )),
        // Five of P11's ten Enforcement bullets had no clause (2026-10 closure review).
        c("no schema blocks ingest: free text alone is an observation, an untyped entity is a \
           Concept, and an undefined kind is kept as written",
          Evidence::Scenario(&["p22_free_text_alone_is_knowledge_and_no_schema_blocks_ingest"])),
        c("the escape hatch is complete: Concept, relates_to and free-form properties",
          Evidence::Deferred(
            "M5 with the induction track - Entity.properties has no ingest path (the projection \
             writes null and only carries a value forward), so one leg of the tripod is missing",
        )),
        c("corroboration counts independent principals, not repetitions",
          Evidence::Deferred(
            "M6 condensation track - a hyperedge's sources counts observations, not \
             delegation-chain principals (consolidation.md C9)",
        )),
    ]),
    (12, "Minimal Encoding Bias", &[
        c("a storage concept cannot reach the domain model",
          Evidence::Structural(
            "supragnosis-core declares no store/embedder dependency in its Cargo.toml, so the \
             violation is unrepresentable rather than merely discouraged. Shares its enforcement \
             with Principle 20.",
        )),
    ]),
    (13, "Rigidity - OntoClean", &[
        c("essence is distinguished from role, and a role cannot subsume an essence",
          Evidence::Deferred(
            "Revisit when subtyping is introduced - there is no subtype hierarchy for the \
             distinction to constrain, so define_type treats it as a written guideline \
             (architecture.md Section 14)",
        )),
    ]),
    (14, "Stable Identifiers", &[
        c("identifiers are content-derived, collision-resistant and independent of notation",
          Evidence::Scenario(&[
            "length_prefix_blocks_boundary_collision",
            "observation_id_includes_assertions",
            "relation_id_is_notation_independent",
            "node_id_derives_from_public_key_and_is_stable",
        ])),
        c("an identifier stays resolvable after the thing it names is merged away",
          Evidence::Scenario(&[
            "get_entity_forwards_a_merged_id",
            // A renamed name's rows and entities stay readable by id and name their counterpart,
            // and the name itself reads the new one (workspace-rename.md D3).
            "p14_a_read_naming_a_renamed_name_answers_from_the_new_one",
            // A write naming it is filed in the new name, under the id it has there (D4).
            "p14_a_write_naming_a_renamed_name_lands_in_the_new_one",
            // The agent's tools and resources say so in their answers.
            "a_renamed_workspace_answers_from_its_new_name",
          ])),
        c("one content counts once even when a re-keying leaves it under two ids",
          Evidence::Scenario(&[
            // Content-address dedup normally makes this automatic. `migrate` is the case where one
            // content wears two ids on purpose (the old row stays, P3), so the same rule has to be
            // applied by hand or the folds report one act as two.
            "p14_migration_rekeys_an_act_without_duplicating_it",
        ])),
        c("an identity or a signature, once made, verifies under every later build",
          Evidence::Scenario(&[
            // compatibility.md Section 4: pinned for inputs no release wrote (every optional field
            // absent, and every one present), and re-verified on rows a release did write.
            "encodings_that_cross_versions_keep_their_known_answers",
            "the_format_2_store_v0_4_7_wrote_reads_whole",
        ])),
        c("every entity and observation id the system hands out is a dereferenceable supragnosis:// URI",
          // The entity resource answers what get_entity does, and an unknown id is said as unknown.
          Evidence::Scenario(&["mcp_resource_graph_surface"])),
        c("a proposal id is a dereferenceable supragnosis:// URI as well",
          // Read where it lives, as get_proposal answers it.
          Evidence::Scenario(&["mcp_resource_graph_surface"])),
        // The mechanical-enforcement bullet, missing since the 2026-08 closure review.
        c("a field added to the identity, attestation-order, re-arrival-merge or signing functions \
           is a compile error until it is classified",
          Evidence::Structural(
            "`Assertions::hash_into`, `attestation_signing_bytes` (with `SyncMeta`), the \
             `provenance_order` key and `absorb` destructure their inputs with no `..`, so a new \
             field fails to compile in exactly the functions that must decide whether it is \
             identity, an attestation axis, a merge target, or inside the signed bytes",
        )),
        c("the wire envelope and the well-formedness check are forced the same way",
          Evidence::Structural(
            "`check_event` destructures `AttestationEvent`, and `check_well_formed` and \
             `Assertions::is_empty` destructure `Assertions`, with no `..` - so a field the wire \
             envelope gains fails to compile in each until it is decided whether it is identity, \
             signed, checked at ingest or counted, as the identity and signing functions above are \
             forced",
          )),
    ]),
    (15, "Resolution Is Substrate's Job", &[
        // P15 says a wrong merge is more expensive than a wrong split "though, by Principle 3, both
        // must be reversible". The merge half shipped long ago; this is the other one, and the
        // re-merge case is where content addressing (P14) turned out to bite - unmerge.md Section 7.
        c("a merge and a split are both reversible",
          Evidence::Scenario(&["p15_separated_entities_can_be_merged_again"])),
        c("the substrate proposes identity candidates rather than leaving them to the operator",
          Evidence::Scenario(&[
            "merge_suggestions_never_commit",
            "name_variant_ladder_catches_orthographic_duplicates_without_an_embedder",
        ])),
        c("a proposed identity is committed by the gate, never by the generator",
          Evidence::Scenario(&["p15_hypergraph_membership_forwards_accepted_merges"])),
        c("top-band candidates merge automatically",
          Evidence::Deferred(
            "M4+ - deliberately not done; the auto-merge executor needs I15 re-validation, and it \
             would be the executor's verdict, never an agent's: since v0.13.0 the agent surface \
             refuses an identity merge until I9 is built (proposal-workflow.md Section 10 [impl])",
        )),
        // Resolution is scoped to the workspace, as the T-Box is (P11): a merge across two
        // workspaces belonged to no workspace's canon (design-system.md Section 29.15).
        c("resolution is scoped to the workspace - a merge joins entities of one workspace, and an \
           all-workspaces read is the union of each workspace's resolution",
          Evidence::Scenario(&[
            "p15_a_merge_never_crosses_a_workspace",
            "p15_a_gate_act_names_only_its_own_workspaces_observations",
            "p15_a_split_names_only_its_own_workspaces_merge",
            "p15_the_all_workspaces_view_is_the_union_of_each_workspaces_fold",
          ])),
        c("identity across workspaces is expressed only through an explicit alignment assertion",
          Evidence::Deferred(
            "no alignment assertion exists, for entities or for types (P11), so nothing yet says two \
             workspaces' entities are one. Revisit when a bridge claim is built",
          )),
    ]),
    (16, "Topology-Independent Convergence", &[
        c("one observation set converges to one state regardless of order, partitioning or duplication",
          Evidence::Scenario(&[
            "p16_canonical_name_selection_is_arrival_order_free",
            "p16_partitioned_and_duplicated_delivery_converges",
            "absorb_converges_under_random_arrival_orders",
            "two_nodes_converge_under_any_exchange_order",
            "cross_node_reprojection_converges",
            "i8_blocking_check_conclusion_is_arrival_order_independent",
            // architecture.md Section 14 already called this the P16 determinism guard; it was
            // never declared here. It also covers the tied-HLC branch, where convergence rests on
            // the id tiebreak rather than on recency.
            "aliases_accumulate_and_converge",
            // The newest fold on the read path, declared here on the day it landed rather than the
            // day someone audits it. Its convergence is what decides which side of P16's two-layer
            // split it may live on: a weight that inherited arrival order could only ever be a
            // node-local retrieval aid (consolidation.md Section 4).
            "p16_the_recall_weight_is_the_same_on_any_arrival_order",
        ])),
        c("a query response is reproducible, and ties and truncation break on a stable key",
          Evidence::Scenario(&[
            "p16_search_ties_break_by_id_and_repeat_identically",
            // P16 names a hash map's iteration order leaking into a response as a violation on its
            // own. The adapters did not agree on one order - InMemory enumerated a HashMap, Cozo a
            // Datalog result - and the defence was to prove no fold depended on the order. The port
            // now promises the order instead (ascending id, stated on the trait), so the divergence
            // is closed where it arose and every adapter is held to it by one suite.
            "enumerations_are_ordered_by_id",
            // Kept, and not made redundant by that promise: "no answer depends on enumeration order"
            // is the stronger property, and it is what would make a later re-ordering safe. The
            // promise removes a hazard; this guard is why removing it is allowed to be cheap.
            "read_surfaces_do_not_depend_on_enumeration_order",
            "traverse_bounds_depth_and_truncates_nearest_first",
            "traverse_passes_through_an_unprojected_endpoint",
            "search_truncation_is_reproducible",
            // Every similarity ranking sorts with `partial_cmp`, where a NaN compares equal to all
            // and lands wherever the sort leaves it. The score is held finite at its one source.
            "cosine_similarity_basics",
        ])),
        c("a response labels the surface that answered, so a retrieval aid is told apart from the \
           convergence surface",
          Evidence::Scenario(&[
            "hybrid_search_adds_semantic_recall",
            "keyword_recall_finds_the_terms_in_any_order",
          ])),
        c("a terminal state is absorbing, so a conclusion is never overturned by a later verdict",
          Evidence::Scenario(&[
            "i16_merge_absorbs_over_conflicting_reject_in_any_order",
            "i8_blocking_check_conclusion_is_arrival_order_independent",
          ])),
    ]),
    (17, "Knowledge Sovereignty", &[
        c("sharing is opt-in per workspace and enforced at the sync boundary, federated retrieval included",
          Evidence::Scenario(&["export_respects_share_list_and_vv"])),
        // The clause used to read "the local read surface is reachable only by the local
        // principal" and cite these same tests - an over-claim: none of them touches the MCP
        // streamable-http daemon, which is a local surface these guards do not confine. What the
        // tests actually evidence is the viewer socket and the sync bind; the daemon has its own
        // row below, in the state it is actually in.
        c("the viewer socket and the sync bind admit only the local principal or an \
           authenticated peer",
          Evidence::Scenario(&[
            "p17_socket_directory_denies_foreign_users_before_the_socket_mode",
            "bind_guard_enforces_f10",
            "loopback_hosts_and_origins_pass_foreign_ones_refused",
        ])),
        // Repaid by the auth layer, not by the socket: MCP clients reach the daemon over HTTP, so
        // the viewer's repair (move to a unix socket, let its 0600 mode be the access control) does
        // not transfer. What transfers is the FILE MODE - the token lives at ~/.supragnosis/mcp.token
        // under the same 0600, so the surface is confined to one OS user either way.
        c("the MCP daemon admits only the local principal - loopback TCP is host-local, not \
           single-user",
          Evidence::Scenario(&[
            "only_the_exact_token_is_admitted",
            "digest_equality_separates_digests_that_differ_anywhere",
        ])),
        c("a workspace boundary is not crossed by a derived suggestion either",
          Evidence::Scenario(&["p17_candidates_never_span_workspaces_in_the_all_view"])),
        // The fourth enforcement demand, which had no row here at all until the excision spec asked
        // what happens when a secret is already in the log and found the answer was "nothing"
        // (excision.md Section 8). The hook refuses rather than rewrites: P1 forbids transforming an
        // assertion before the log, and rewriting would move the content address (P14).
        c("credential-shaped text is refused at every local ingest door, and the refusal does not \
           repeat it",
          Evidence::Scenario(&[
            "p17_a_credential_is_refused_at_ingest_without_being_echoed",
            "detect_secret_finds_credentials_without_firing_on_prose",
            "a_finding_never_carries_the_secret",
            // The door only governs what arrives after it. Rows that predate it, or landed while it
            // was off, are found by the same detector over the stored log and reported without being
            // quoted - the honest state while there is no way to remove them (excision.md 8.2).
            "p17_the_log_is_scanned_for_secrets_that_predate_the_door",
        ])),
        // Opened by remote-viewer.md for the hub's read tier, which 0.11.0 removed; the door that
        // stays is federated retrieval over sync.
        c("a remote search over sync reaches only a workspace the two nodes share: the query is not \
           sent for any other, and the hub refuses one it does not share",
          Evidence::Scenario(&[
            "a_remote_search_does_not_leave_for_an_unshared_workspace",
            "wire_auth_rejects_bad_token_and_unshared_workspace",
        ])),
    ]),
    (18, "Writes Are an Attack Surface", &[
        c("a claimed tier is the receiver's to evaluate, and no wire claim or agent verdict can \
           mint a human's direct act",
          Evidence::Scenario(&[
            "evaluated_tier_caps_remote_claimed",
            "verdict_ceiling_by_surface_marker",
            "p18_agent_surface_promotion_caps_at_host_signed",
            "p18_an_agent_surface_verdict_cannot_grant_human_confirmed",
            // The stamp-dropping operator paths (re-key, migration) clamp a carried claim to its
            // pre-strip evaluation - `evaluated_tier` trusts a stamp-less claim at face value, so
            // without the clamp one CLI act promotes a synced claim past HostSigned. The gate events
            // do not follow a re-created row either, so both carry a merged demotion as the clamp.
            "p18_rekey_and_migration_clamp_a_synced_claim_to_its_evaluation",
            "p18_a_rekey_or_a_migration_carries_a_demotion_not_a_promotion",
        ])),
        c("the reserved surface-marker namespace is refused at every local ingest door",
          Evidence::Scenario(&[
            "p18_reserved_surface_namespace_is_refused_at_every_ingest_door",
            "surface_markers_live_under_the_reserved_prefix",
        ])),
        c("origin is provable and tampering detectable, and a signature is not mistaken for \
           well-formedness",
          Evidence::Scenario(&[
            "signature_roundtrip_verifies_and_tamper_fails",
            "apply_rejects_signed_but_malformed_event",
        ])),
        c("untrusted text never becomes markup in the console that reviews it",
          Evidence::Scenario(&["viz_source_escapes_untrusted_names"])),
        c("derived assertions without lineage are quarantined, retrieval is trust-weighted, and \
           contamination can be traced back and cleaned",
          Evidence::Deferred(
            "M5 with the extraction port - the tier weights belief today, not the ranked recall \
             surfaces, because `fuse_rrf` fuses by rank position and takes no per-item term. The \
             retrieval half is specified with M6's weight ([consolidation.md](../../../docs/consolidation.md) \
             Section 4.3); the quarantine and lineage-cleanup halves stay here")),
        c("a replicated verdict marker is evaluated against the canon policy, not honored as sent",
          Evidence::Deferred(
            "M4 Phase 5 - the surface ceiling reads the marker off the log, so a console marker that \
             arrives over sync is honored on the receiver. That is deliberate (making it depend on \
             how the verdict arrived would make the effective tier differ per node over one log, a \
             P16 violation) and sound only under the single-principal premise; the principal-to-key \
             binding in the canon policy is what replaces marker trust (resolution.md Section 6, \
             federation.md F13/Phase 5)",
        )),
        c("a lineage entry names a record by its full id: observe refuses any other string, \
           since nothing could trace it back",
          Evidence::Scenario(&["p18_observe_refuses_a_lineage_entry_that_is_not_a_full_id"])),
    ]),
    (19, "Deterministic Core, Probabilistic Edge", &[
        c("a failing probabilistic edge degrades and never blocks a write, and says so rather than \
           degrading silently",
          Evidence::Scenario(&[
            "embed_failure_degrades_without_blocking_ingest",
            "merge_band_reports_whether_it_could_run_and_over_how_much",
            // semantic-retrieval.md SR1: a model that is not there is a degrade with a reason.
            "a_missing_model_degrades_to_keyword_and_says_why",
        ])),
        // The degrade above is only honest if "no vectors" and "vectors lost" are distinguishable.
        // They were not: both embedding fields carry `#[serde(skip)]` - deliberately, so a vector
        // never rides out through the MCP surface - which means an adapter that persists a row by
        // serializing it accepts every vector and stores none. A third adapter did exactly that, and
        // every semantic read answered the same empty result a vector-less backend gives. The clause
        // exists because the failure is invisible from the outside unless something asks.
        c("a vector the store accepted is a vector the store returns - a dropped retrieval aid must not \
           be reported as a backend that has none",
          Evidence::Scenario(&[
            "a_stored_vector_survives_the_round_trip",
            "semantic_recall_ranks_by_similarity_and_skips_unembedded",
            "semantic_entity_recall_ranks_by_similarity",
        ])),
        c("a probabilistic component's output enters as an assertion carrying its confidence, \
           never as fact",
          Evidence::Deferred(
            "M5 with the extractor port - there is no extractor; an agent's own observe is the only \
             path, and nothing pins how an extraction would be annotated",
        )),
        c("embedding similarity only generates identity candidates; a merge commits only through a \
           verdict",
          Evidence::Scenario(&["merge_suggestions_never_commit"])),
    ]),
    (20, "Hexagonal Purity", &[
        c("dependencies point inward only",
          Evidence::Structural(
            "The dependency rule is the crate graph: core names no adapter, so an inward-pointing \
             violation is a Cargo.toml diff rather than a behavior a test could miss. Workspace \
             lints additionally forbid unsafe_code and deny clippy::all.",
        )),
        c("all engine logic runs against an in-memory adapter",
          Evidence::Structural(
            "`Engine::new` takes `Arc<dyn KnowledgeStore>`, and `InMemoryStore` implements the port \
             and is held to the same conformance suite as the file-backed adapter (every case runs \
             on both), so every engine path is reachable without IO",
        )),
    ]),
    (21, "Narrow, LLM-Legible Surface", &[
        c("a failure tells the caller how to correct itself, since the caller is a model with no \
           human beside it",
          Evidence::Scenario(&["p23_the_gate_surface_refuses_a_malformed_proposal"])),
        c("the surface stays at one tool per recurring intent",
          Evidence::Deferred(
            "Revisit when a tool is proposed for addition - narrowness is a judgment (13 tools) with no executable predicate; the \
             registry records it as unguarded rather than pretending the count is the property",
        )),
        c("long-running work is non-blocking, and mediation asks through elicitation",
          Evidence::Deferred("M4 remainder - MCP Tasks and elicitation are not exposed (architecture.md Section 7)")),
        c("no query-language passthrough exists; the pinned tool list would show one",
          Evidence::Scenario(&["the_tool_list_is_the_pinned_contract"])),
    ]),
    (22, "Knowledge as a By-Product", &[
        // client-connect.md Section 12 and recall.md: the capture hook. After a commit the agent
        // made, Claude Code hands it the facts of the commit and the question; at a session's or a
        // subagent's start, the workspace's newest records. The person asks for neither.
        c("a commit the agent made asks it for the decision behind the change, and a session starts \
           knowing what the workspace holds, with the person asking for neither",
          Evidence::Scenario(&[
            "a_commit_that_landed_asks_for_the_decision_behind_it",
            "a_session_starts_with_the_newest_records_as_evidence",
            "a_subagent_starts_with_the_newest_records",
          ])),
        // docs/prompts.md: curation reaches the person where they already work, as decisions
        // (open proposals, contested points) beside the reading - and the reading is never stored.
        c("curation surfaces as decisions where the person reads, never as a document to maintain",
          Evidence::Scenario(&["a_brief_is_fenced_bounded_and_writes_nothing"])),
        c("observe has minimal friction: free text alone is an observation",
          Evidence::Scenario(&["p22_free_text_alone_is_knowledge_and_no_schema_blocks_ingest"])),
    ]),
    (23, "Gate to Canon", &[
        c("a proposal is itself an observation, and its state is a deterministic fold with merge \
           absorbing",
          Evidence::Scenario(&[
            "i16_merge_absorbs_over_conflicting_reject_in_any_order",
            "p23_a_proposal_alone_changes_nothing_only_the_verdict_commits",
        ])),
        c("no merge without a diff: what a verdict would overturn is computed before it is cast",
          Evidence::Scenario(&[
            "p23_an_open_gate_proposal_carries_a_diff_without_moving_the_canon",
            "p23_a_merge_proposal_names_the_references_it_would_rewire",
            // A kind whose diff cannot be computed, having no effect, is not merged at all.
            "p23_no_merge_without_an_effect",
        ])),
        // The fold is the enforcement point on purpose: a replicated verdict arrives as an
        // observation and never passes through review_proposal, so a gate living there is no gate.
        c("blocking checks are enforced by the fold, and reach the same conclusion on every node",
          Evidence::Scenario(&[
            "p23_a_blocked_merge_verdict_does_not_reach_canon",
            "p23_a_well_formed_merge_passes_its_checks_and_commits",
            "i8_blocking_check_conclusion_is_arrival_order_independent",
            // A rename's checks read the payload, and its conditions the prefix before its verdict.
            "p23_a_decided_rename_stays_merged_when_rows_land_in_the_old_name_later",
            "p23_nothing_is_copied_into_a_renamed_name_so_a_decided_rename_stays_merged",
            "p23_nothing_is_copied_into_a_name_whose_rename_was_undone",
        ])),
        // The state fold and the effect folds must give ONE answer to "did this merge commit":
        // a blocked gate merge that still granted tiers to its present targets was exactly the
        // two-fold disagreement this clause exists to forbid.
        c("a merge the fold calls blocked has no commit effect - the grant fold and the state fold agree",
          Evidence::Scenario(&["p23_a_blocked_gate_merge_grants_nothing"])),
        c("the write surface refuses a proposal the fold could never resolve",
          Evidence::Scenario(&[
            "p23_the_gate_surface_refuses_a_malformed_proposal",
            // Same demand on the re-key surface: a proposal event carried into a workspace whose
            // targets cannot exist there would be permanently blocked - so it is not carried.
            "p23_a_rekey_does_not_carry_proposal_events_into_the_new_workspace",
            // The rename act refuses what the fold would not decide, and its config courtesies.
            "p23_a_rename_refuses_the_default_differently_shared_names_open_proposals_and_chains",
            // The preview answers the same checks before the act, each its own sentence, and the
            // console's routes preview, cast and undo it.
            "p23_the_rename_preview_answers_what_the_act_would_do_and_writes_nothing",
            "the_console_previews_renames_and_undoes_a_workspace",
        ])),
        c("a reviewer is shown the informative checks - blast radius and the payload's trust profile",
          Evidence::Deferred(
            "M4+ with the review-economics layer - only the blocking checks are computed, so the \
             routing rules of proposal-workflow.md Section 9 (impact radius decides what needs a \
             human) have no input to read. Recorded as still open in architecture.md Section 14 \
             without a clause here. Impact radius is also the standing example of a check that is \
             NOT monotone in the growing log, so it cannot ship before the fixed base of I7",
        )),
        c("a merged verdict has the commit effect its kind promises",
          Evidence::Scenario(&[
            "p23_demotion_overrides_below_base",
            // A rename copies, reprojects, then marks; an undo lifts the marker.
            "p23_a_rename_copies_then_marks_and_an_undo_lifts_the_marker",
            // A rename that arrives reads once the reproject that follows it has run.
            "p23_a_rename_that_arrives_reads_after_the_reproject_that_follows_it",
        ])),
        c("every proposal kind the surface accepts has a commit effect",
          Evidence::Deferred(
            "M4 Phase 5 / M5 - tbox_change and recall have no effect, which is assigned rather than \
             accidental (proposal-workflow.md Section 13); until each has one the surfaces open it \
             and no merge of it counts (design-system.md Section 29.22). What a merged \
             recall must then do is specified in \
             [consolidation.md](../../../docs/consolidation.md) Section 6 - retract and floor, \
             never delete, which is what separates it from excision",
        )),
        c("a verdict binds to the base it reviewed, and a stale or withdrawn proposal cannot merge",
          Evidence::Deferred(
            "M4 Phase 5 - the fold checks only the blocking gate of 7.1's validity conditions: a \
             proposal never pins its base (I7), Stale is never computed, a verdict is not bound to \
             a base (I12), and a merge verdict cast after a withdrawal still folds to merged (no \
             Open-state check), so one that arrives replicated commits; the local review surface \
             refuses one, its own clause below. Recorded in architecture.md Section 14 and the \
             [impl] note in proposal-workflow.md Section 4",
        )),
        c("self-attestation is computed from the proposer and reviewer",
          Evidence::Characterized(
            &["i9_self_attested_is_blanket_true_until_principal_check_lands"],
            "M4 Phase 5 - the fold hardcodes self_attested: true, which is honest as a solo-mode \
             blanket label but will mislabel reviewed merges the moment there are two principals",
        )),
        // Split out of the clause above, where it used to hide behind the self-attestation debt.
        // The local mechanism is the surface marker read off the log (resolution.md Section 6):
        // the fold demotes a recall merge without the console marker to a comment, whichever path
        // it arrived by, and the agent surface refuses to cast one. The principal-signed act that
        // replaces marker trust under multi-principal federation stays F20's owed clause.
        c("a recall verdict is not delegable: a recall merge cast anywhere but the human console \
           decides nothing, and the agent surface refuses to cast one; a rename's merge counts only \
           when the console's Rename act stamps it, and an agent neither opens nor merges one",
          Evidence::Scenario(&[
            "i17_the_agent_surface_refuses_a_recall_merge_and_the_log_is_unchanged",
            "i17_a_recall_merge_without_the_console_marker_never_folds_to_merged",
            "p23_a_rename_is_the_persons_act_and_an_unstamped_merge_decides_nothing",
          ])),
        // Three of P23's bullets had no clause of their own (2026-10 closure review).
        c("a T-Box change passes the gate - a tbox_change merge defines the type - and direct \
           define_type is the solo-exception shortcut",
          Evidence::Deferred(
            "M4 Phase 5 - define_type appends a definition directly and tbox_change has no commit \
             effect (federation.md F18), tolerable only while one principal holds the workspace",
        )),
        c("no proposal state blocks or delays an observe",
          Evidence::Scenario(&["p23_a_blocked_gate_merge_grants_nothing"])),
        c("a rejection is not a negation, and no verdict deletes an assertion",
          Evidence::Scenario(&[
            "proposal_open_verdict_fold",
            "i16_merge_absorbs_over_conflicting_reject_in_any_order",
            "p23_a_proposal_alone_changes_nothing_only_the_verdict_commits",
          ])),
        // Split out of the base-binding clause above, whose fold half stays owed: on this node's
        // own write path, 7.1 (d) holds for a withdrawal, and a rejection stays provisional (I16).
        c("the review surface refuses a merge on a withdrawn proposal, and a rejected one still \
           takes a late merge",
          Evidence::Scenario(&[
            "p23_a_merge_on_a_withdrawn_proposal_is_refused_and_a_rejected_one_still_merges",
          ])),
        // The narrower rule that holds until I9's principal check is built (proposal-workflow.md
        // Section 10 [impl]): on this node's write path, entity identity is the person's call.
        c("the agent surface refuses to merge an entity_merge or an entity_split, and the person's \
           console merge still commits it",
          Evidence::Scenario(&[
            "p23_the_agent_surface_refuses_an_entity_merge_or_split_and_the_console_still_merges",
          ])),
        // A rename's payload check never changes once a rename is decided (I16), so the names every
        // surface reads as all workspaces are refused there, and by the re-key and the migration.
        c("a name every surface reads as all workspaces is no rename's new name and no copy's target",
          Evidence::Scenario(&["p23_a_name_every_surface_reads_as_all_is_no_rename_or_copy_target"])),
        c("a reject or a withdrawal that would change nothing is refused with the reason, and so \
           is a withdrawal of a blocked merge, which could not close it",
          Evidence::Scenario(&[
            "p23_a_reject_or_withdrawal_that_changes_or_closes_nothing_is_refused",
          ])),
        c("the agent surface refuses to withdraw a proposal the person opened at the console",
          Evidence::Scenario(&[
            "p23_the_agent_surface_does_not_withdraw_a_proposal_the_person_opened",
          ])),
    ]),
    (24, "Operational Posture", &[
        c("a subsystem that cannot come up leaves the node serving, and says what it disabled",
          Evidence::Scenario(&["config_parses_and_rejects_typos"])),
        c("the workaround reaches the operator's own surface, not only a startup log",
          Evidence::Scenario(&["a_configuration_workaround_reaches_the_operator_surface"])),
        c("a workaround narrows without asking only toward sharing less, never toward more",
          Evidence::Scenario(&[
              "a_node_is_never_its_own_peer_through_either_path",
              "a_key_in_another_spelling_is_named_and_ignored",
              // insecure_tls (retired) and plain HTTP to another machine are ignored, which can only
              // make a link fail, never send the bearer unverified (sync-correctness.md 10).
              "the_bearer_only_crosses_the_network_encrypted_to_a_verified_host",
          ])),
        c("refusal is reserved for proceeding being worse: a wrong answer, an unauthorized surface, \
           or a configuration other than the one written",
          Evidence::Scenario(&[
              "bind_guard_enforces_f10",
              // An unknown key refuses rather than parsing clean and doing nothing (N8).
              "config_parses_and_rejects_typos",
              "an_unmigrated_store_is_refused_with_the_way_out",
              // A store a later release changed is "a store this build cannot read" in the newest
              // direction: refused unchanged rather than served with rows dropped and fields
              // stripped (compatibility.md Section 3.3).
              "a_store_a_later_release_raised_is_refused_unchanged",
              // An act on an id of a renamed name would land nowhere visible, so it is refused
              // with the id to act on instead (workspace-rename.md D4).
              "p24_an_act_on_an_id_of_a_renamed_name_is_refused_with_its_counterpart",
          ])),
        c("a workaround applies to the running state and never rewrites the operator's file",
          Evidence::Structural(
            "the workarounds are pure functions over the parsed configuration - \
             `drop_self_admission` returns notes and `PeerDirectory::derive` filters the id - and \
             none is handed the configuration path, so the file is not something they can reach",
        )),
        c("two conflicting settings resolve by a stated precedence that names what it ignored",
          Evidence::Scenario(&["config_parses_and_rejects_typos"])),
        c("a refused maintenance act says why, and is not reported as a storage failure",
          Evidence::Scenario(&["p24_a_refused_copy_says_why_and_is_not_a_storage_failure"])),
    ]),
];

/// Which clauses answer each Enforcement bullet of `docs/principles.md`, per principle. The first
/// entry is the principle's headline statement - for a clause that follows from it rather than from
/// a bullet - and the rest are the bullets in document order, each naming its clauses by 1-based
/// position in [`REGISTRY`].
///
/// The registry was coupled to the principle set and not to what each principle says: a principle
/// could gain a bullet, or keep one from the start, with no clause anywhere answering it. The 2026-08
/// closure review found the first such hole (P14's compile-forced enumeration) and the 2026-10 review
/// counted 92 bullets against 81 clauses, with whole demands unanswered - P5's answer alphabet, P11's
/// loose ingest, P16's monotonicity. A table keyed by bullet position fails the build the moment a
/// bullet is added, removed or reordered, which is when the mapping should be read again.
const BULLETS: &[(u8, &[&[u8]])] = &[
    (1, &[&[], &[1, 4], &[1], &[2, 3], &[5]]),
    (2, &[&[], &[3], &[1, 6], &[4], &[2, 5], &[1]]),
    (3, &[&[], &[1, 3], &[1, 4, 6], &[5], &[2]]),
    (4, &[&[], &[1], &[2], &[2]]),
    (5, &[&[], &[1], &[1, 2], &[2, 3, 4], &[5]]),
    (6, &[&[], &[3], &[1, 2]]),
    (7, &[&[], &[2], &[3, 4], &[2], &[1]]),
    (8, &[&[], &[1, 2], &[3]]),
    (9, &[&[], &[1, 2, 3], &[4]]),
    (10, &[&[], &[2], &[1], &[1]]),
    (11, &[&[], &[4], &[6], &[4], &[3], &[5], &[2], &[1], &[2], &[7], &[1, 4]]),
    (12, &[&[], &[1], &[1]]),
    (13, &[&[], &[1], &[1]]),
    (14, &[&[], &[1, 3], &[2], &[5, 6], &[4, 7, 8]]),
    (15, &[&[], &[2], &[1, 3, 4], &[1], &[5, 6]]),
    (16, &[&[], &[1], &[2], &[2, 3], &[1], &[4]]),
    (17, &[&[], &[1], &[1, 4], &[2, 3, 6], &[5]]),
    // C4 (untrusted text never becomes markup in the review console) answers the headline - every
    // write is an attack surface, including the one that reaches the person deciding on it.
    (18, &[&[4], &[1, 5], &[5, 7], &[5], &[1, 2], &[1, 3, 6]]),
    (19, &[&[], &[1, 2], &[3], &[4]]),
    (20, &[&[], &[1], &[2]]),
    (21, &[&[], &[2], &[1], &[3], &[4]]),
    (22, &[&[], &[3], &[1], &[2]]),
    (
        23,
        &[
            &[],
            &[5, 8, 12, 13],
            &[1],
            &[1, 3, 4, 7, 15, 17, 18],
            &[2, 6, 9],
            &[14],
            &[10, 16, 19],
            &[11],
        ],
    ),
    (24, &[&[], &[1, 2], &[4, 7], &[3], &[5], &[6]]),
];

/// The Enforcement bullets `docs/principles.md` declares, counted per principle: top-level items
/// (two-space indent) after an `**Enforcement` label, including P11's extension list. Nested items
/// belong to the bullet above them.
fn documented_bullets() -> Vec<(u8, usize)> {
    let mut out: Vec<(u8, usize)> = Vec::new();
    let mut in_enforcement = false;
    for line in PRINCIPLES_DOC.lines() {
        if let Some(rest) = line.strip_prefix("### Principle ") {
            let n = rest.split('.').next().and_then(|n| n.trim().parse::<u8>().ok());
            if let Some(n) = n {
                out.push((n, 0));
            }
            in_enforcement = false;
        } else if line.starts_with("## ") || line.starts_with("---") {
            in_enforcement = false;
        } else if line.contains("**Enforcement") {
            in_enforcement = !out.is_empty();
        } else if in_enforcement && line.starts_with("  - ") {
            if let Some(last) = out.last_mut() {
                last.1 += 1;
            }
        }
    }
    out
}

/// Every Enforcement bullet is answered by at least one clause, and every clause answers a bullet or
/// the headline. Both directions: a bullet with no clause is a demand nothing tracks, and a clause no
/// bullet asks for is a check the document never states.
#[test]
fn every_enforcement_bullet_answers_to_a_clause() {
    let documented = documented_bullets();
    assert_eq!(
        documented.len(),
        REGISTRY.len(),
        "parsed {} principles' bullets, the registry has {} rows",
        documented.len(),
        REGISTRY.len()
    );
    assert_eq!(BULLETS.len(), REGISTRY.len(), "BULLETS needs one row per principle");
    let mut broken: Vec<String> = Vec::new();
    for (((n, name, clauses), (dn, count)), (bn, rows)) in
        REGISTRY.iter().zip(&documented).zip(BULLETS)
    {
        assert_eq!((n, n), (dn, bn), "rows out of order: registry P{n}, doc P{dn}, BULLETS P{bn}");
        if rows.len() != count + 1 {
            broken.push(format!(
                "P{n} ({name}): the document has {count} Enforcement bullets, BULLETS maps {} - a \
                 bullet was added, removed or reordered; read the mapping again",
                rows.len().saturating_sub(1)
            ));
            continue;
        }
        let mut cited = vec![false; clauses.len()];
        for (b, ids) in rows.iter().enumerate() {
            if b > 0 && ids.is_empty() {
                broken.push(format!("P{n} bullet {b}: no clause answers it"));
            }
            for id in *ids {
                match cited.get_mut(usize::from(*id).wrapping_sub(1)) {
                    Some(c) => *c = true,
                    None => broken.push(format!("P{n} bullet {b}: no clause {id}")),
                }
            }
        }
        for (i, c) in cited.iter().enumerate() {
            if !c {
                broken.push(format!(
                    "P{n} clause {} (\"{}\") answers no bullet and not the headline",
                    i + 1,
                    clauses[i].demands
                ));
            }
        }
    }
    assert!(
        broken.is_empty(),
        "Enforcement bullets and clauses disagree:\n  {}",
        broken.join("\n  ")
    );
}

/// The principles `docs/principles.md` actually declares, as (number, short name) in document
/// order. A heading reads `### Principle 4. Bitemporal - Two Time Axes (Bi-Temporality)`, and the
/// short name is the trailing parenthetical - the same string the registry carries, so the two
/// cannot drift without saying so.
fn documented_principles() -> Vec<(u8, &'static str)> {
    let mut out = Vec::new();
    for line in PRINCIPLES_DOC.lines() {
        let Some(rest) = line.trim_end().strip_prefix("### Principle ") else {
            continue;
        };
        let Some((num, title)) = rest.split_once('.') else {
            continue;
        };
        let Ok(n) = num.trim().parse::<u8>() else {
            continue;
        };
        let short = title
            .trim()
            .strip_suffix(')')
            .and_then(|t| t.rfind('(').map(|i| &t[i + 1..]))
            .unwrap_or_else(|| {
                panic!("P{n}: the heading must end with the short name in parentheses: {line:?}")
            });
        out.push((n, short));
    }
    out
}

/// Whether a declared scenario name names a test that actually runs. Declared worst-first: one name
/// can match in several sources, and [`declares`] keeps the best match, so a helper sharing a name
/// with a real test does not mask the test.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Declared {
    /// No `fn <name>(` anywhere in [`SOURCES`] - renamed, deleted, or a typo here.
    NotFound,
    /// The function exists but carries no test attribute, so `cargo test` never calls it. A guard
    /// that does not run is not evidence, and this is the state that used to pass unnoticed.
    NotATest,
    /// A test, but `#[ignore]`d - it compiles and is skipped, which is the same nothing.
    Ignored,
    /// A test that runs under a plain `cargo test`.
    Running,
}

/// Classifies `name` by reading the attribute block directly above its definition. Comment lines
/// are walked through (a doc comment may sit between the attribute and the `fn`); anything else
/// ends the block, so this never reaches up into a neighbouring item's attributes.
fn declares(name: &str) -> Declared {
    let needle = format!("fn {name}(");
    let mut best = Declared::NotFound;
    for src in SOURCES {
        if !src.contains(&needle) {
            continue;
        }
        let lines: Vec<&str> = src.lines().collect();
        for (i, line) in lines.iter().enumerate() {
            if !line.contains(&needle) {
                continue;
            }
            let mut attrs: Vec<&str> = Vec::new();
            for prev in lines[..i].iter().rev() {
                let prev = prev.trim();
                if prev.starts_with("#[") {
                    attrs.push(prev);
                } else if !prev.starts_with("//") {
                    break;
                }
            }
            let found = if attrs.iter().any(|a| a.starts_with("#[ignore")) {
                Declared::Ignored
            } else if attrs.iter().any(|a| *a == "#[test]" || a.starts_with("#[tokio::test")) {
                Declared::Running
            } else {
                Declared::NotATest
            };
            best = best.max(found);
        }
    }
    best
}

/// Every principle in the document carries an evidence state, exactly once, under the document's
/// own number and name. A principle cannot be added to `principles.md` and left unchecked here,
/// an existing one cannot be dropped, and a row cannot go on standing for a principle that was
/// renumbered or replaced underneath it.
#[test]
fn every_principle_declares_its_evidence() {
    let documented = documented_principles();
    assert!(
        documented.len() > 1,
        "parsed {} principles out of docs/principles.md - the heading format changed and this \
         registry is no longer reading the document it claims to mirror",
        documented.len()
    );
    for (i, (n, name)) in documented.iter().enumerate() {
        assert_eq!(
            *n,
            i as u8 + 1,
            "docs/principles.md must number its principles contiguously from 1: heading {i} is \
             P{n} ({name})"
        );
    }
    assert_eq!(
        REGISTRY.len(),
        documented.len(),
        "docs/principles.md declares {} principles, the registry has {} rows - a principle was \
         added or removed and has no evidence state",
        documented.len(),
        REGISTRY.len()
    );
    for ((n, name, clauses), (dn, dname)) in REGISTRY.iter().zip(&documented) {
        assert_eq!(
            (n, name),
            (dn, dname),
            "the registry must mirror docs/principles.md: registry says P{n} ({name}), the \
             document says P{dn} ({dname})"
        );
        assert!(
            !clauses.is_empty(),
            "P{n} ({name}) declares no clause - say what it demands before saying how it is checked"
        );
        for cl in *clauses {
            assert!(
                cl.demands.len() > 20,
                "P{n} ({name}): a clause must state the demand it is evidence for, not a label: \
                 {:?}",
                cl.demands
            );
        }
    }
}

/// Every declared scenario test exists AND runs. This is what makes the registry a guard rather
/// than a comment: rename, delete, un-`#[test]` or `#[ignore]` one and the principle it was
/// standing for reports as unguarded here, instead of silently losing its evidence.
#[test]
fn declared_scenarios_exist() {
    let mut broken: Vec<String> = Vec::new();
    for (n, name, clauses) in REGISTRY {
        for cl in *clauses {
            // Characterization tests are held to the same standard as guards: a record of the
            // interim that does not run records nothing.
            let (tests, kind) = match &cl.evidence {
                Evidence::Scenario(t) => (*t, "Scenario"),
                Evidence::Characterized(t, _) => (*t, "Characterized"),
                Evidence::Structural(_) | Evidence::Deferred(_) => continue,
            };
            assert!(
                !tests.is_empty(),
                "P{n} ({name}) files \"{}\" as {kind} but names no test - use Deferred instead",
                cl.demands
            );
            for t in tests {
                let why = match declares(t) {
                    Declared::Running => continue,
                    Declared::NotFound => "no such function (renamed, deleted, or a typo here)",
                    Declared::NotATest => "exists but has no #[test] attribute, so it never runs",
                    Declared::Ignored => "is #[ignore]d, so a plain `cargo test` skips it",
                };
                broken.push(format!("P{n} ({name}) \"{}\" -> {t}: {why}", cl.demands));
            }
        }
    }
    for fam in FAMILIES {
        for (n, clauses) in fam.rows {
            let id = format!("{}{n}", fam.prefix);
            for cl in *clauses {
                let (tests, kind) = match &cl.evidence {
                    Evidence::Scenario(t) => (*t, "Scenario"),
                    Evidence::Characterized(t, _) => (*t, "Characterized"),
                    Evidence::Structural(_) | Evidence::Deferred(_) => continue,
                };
                assert!(
                    !tests.is_empty(),
                    "{id} files \"{}\" as {kind} but names no test - use Deferred instead",
                    cl.demands
                );
                for t in tests {
                    let why = match declares(t) {
                        Declared::Running => continue,
                        Declared::NotFound => "no such function (renamed, deleted, or a typo here)",
                        Declared::NotATest => {
                            "exists but has no #[test] attribute, so it never runs"
                        }
                        Declared::Ignored => "is #[ignore]d, so a plain `cargo test` skips it",
                    };
                    broken.push(format!("{id} \"{}\" -> {t}: {why}", cl.demands));
                }
            }
        }
    }
    assert!(
        broken.is_empty(),
        "declared scenario tests that are not running evidence:\n  {}",
        broken.join("\n  ")
    );
}

/// The invariant axis of the same coupling, for every family: an invariant written into a design
/// document has no evidence state until someone gives it one, and this fails until they do.
///
/// The hole this closes is not hypothetical. F21 was added to federation.md and nothing anywhere
/// objected, because the only completeness check read the principles document - and the fix was
/// then made for federation alone, while ten other documents kept invariant tables nothing read.
/// Numbers are compared as sets rather than in document order, because two tables (I17 among the
/// I rows, N11/N12 among the N rows) list an invariant out of sequence on purpose.
#[test]
fn every_invariant_declares_its_evidence() {
    for fam in FAMILIES {
        let documented = documented_rows(fam.text, fam.prefix);
        assert!(
            !documented.is_empty(),
            "parsed no {} rows out of {} - the row format changed and this registry is no longer \
             reading the document it claims to mirror",
            fam.prefix,
            fam.doc
        );
        let mut sorted = documented.clone();
        sorted.sort_unstable();
        let expected: Vec<u8> = (1..=documented.len() as u8).collect();
        assert_eq!(
            sorted, expected,
            "{} must number its {} invariants contiguously from 1 (found {:?})",
            fam.doc, fam.prefix, documented
        );
        let mut registered: Vec<u8> = fam.rows.iter().map(|(n, _)| *n).collect();
        let before = registered.len();
        registered.sort_unstable();
        registered.dedup();
        assert_eq!(
            before,
            registered.len(),
            "{}: a {} row is registered twice",
            fam.doc,
            fam.prefix
        );
        assert_eq!(
            registered, sorted,
            "{} declares {} invariants {:?}, the registry has {:?} - an invariant was added or \
             removed and has no evidence state",
            fam.doc, fam.prefix, sorted, registered
        );
        for (n, clauses) in fam.rows {
            assert!(!clauses.is_empty(), "{}{n} declares no clause", fam.prefix);
            for cl in *clauses {
                assert!(
                    cl.demands.len() > 20,
                    "{}{n}: a clause must state the demand it is evidence for, not a label: {:?}",
                    fam.prefix,
                    cl.demands
                );
            }
        }
    }
}

/// A backtick-quoted identifier in a design document, and whether the document excused it from
/// existing. The excuse has to live in the document (a table row whose Status names a milestone),
/// not in an allowlist here - an exemption a reader of the document cannot see is how the claims
/// drifted in the first place.
struct DocClaim {
    doc: &'static str,
    line_no: usize,
    name: &'static str,
    planned: bool,
}

/// Test names claimed by the design documents. A claim is any backtick-quoted lower-snake-case
/// identifier with at least three underscores - measured against every document in [`DESIGN_DOCS`],
/// that shape has no false positives (field names like `origin_host_id` and type names like
/// `HumanConfirmed` fall outside it) and catches all 27 real claims, in prose and tables alike.
/// The sentence a name sits in, inside a paragraph already joined from its wrapped lines.
///
/// A boundary is a period followed by whitespace and then a capital, a backtick or a bold marker.
/// That leaves the two shapes this corpus is full of intact: a version (`v0.2.0`) has no whitespace
/// after its internal periods, and `e.g.` is followed by a lowercase word. A sentence ending in a
/// version still splits, because the period before the space is followed by the next capital.
/// Where the rule guesses wrong it splits too eagerly, which narrows the window - the safe
/// direction for an escape hatch.
fn sentence_of<'a>(paragraph: &'a str, name: &str) -> &'a str {
    let bytes = paragraph.as_bytes();
    let mut bounds = vec![0usize];
    for k in 0..bytes.len() {
        if bytes[k] != b'.' {
            continue;
        }
        let mut j = k + 1;
        while bytes.get(j).is_some_and(u8::is_ascii_whitespace) {
            j += 1;
        }
        let starts_sentence =
            bytes.get(j).is_some_and(|c| c.is_ascii_uppercase() || *c == b'`' || *c == b'*');
        if j > k + 1 && starts_sentence && paragraph.is_char_boundary(j) {
            bounds.push(j);
        }
    }
    bounds.push(paragraph.len());
    bounds
        .windows(2)
        .map(|w| &paragraph[w[0]..w[1]])
        .find(|s| s.contains(name))
        .unwrap_or(paragraph)
}

fn doc_claims() -> Vec<DocClaim> {
    let mut out = Vec::new();
    for (doc, text) in DESIGN_DOCS {
        let lines: Vec<&str> = text.lines().collect();
        // Prose wraps, so a sentence's milestone often sits on a different line than the name it
        // qualifies. The unit that matches how the document reads is the paragraph: the contiguous
        // run of non-blank lines around this one.
        let paragraph = |i: usize| -> String {
            let start = lines[..i].iter().rposition(|l| l.trim().is_empty()).map_or(0, |p| p + 1);
            let end = lines[i..]
                .iter()
                .position(|l| l.trim().is_empty())
                .map_or(lines.len(), |p| i + p);
            lines[start..end].join(" ")
        };
        for (i, line) in lines.iter().enumerate() {
            // A document may claim a test that does not exist yet, but only by saying where it
            // comes from, and the scope of that excuse is the unit that can actually qualify the
            // name. In a table that is the Status column - the last non-empty cell - so a milestone
            // mentioned in the Pins prose cannot excuse a `landed` row. In running prose it is the
            // **sentence** the name sits in, which is what "the M5 test `x` lands there" was always
            // meant to allow. Paragraph scope allowed more than that: any milestone anywhere in the
            // block excused every name in it, and three dead guards deleted by one breaking change
            // sat behind that for 24 days, each in a `Guarded by <test>` sentence of its own under a
            // heading that happened to say M3b.
            let milestoned = |s: &str| ["M3", "M4", "M5", "M6"].iter().any(|m| s.contains(m));
            let is_row = line.trim_start().starts_with('|');
            let row_planned = is_row
                && line.rsplit('|').map(str::trim).find(|c| !c.is_empty()).is_some_and(milestoned);
            let para = if is_row { String::new() } else { paragraph(i) };
            for piece in line.split('`').skip(1).step_by(2) {
                let underscores = piece.bytes().filter(|b| *b == b'_').count();
                let shaped = underscores >= 3
                    && piece.starts_with(|c: char| c.is_ascii_lowercase())
                    && piece
                        .bytes()
                        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_');
                if shaped {
                    let planned =
                        if is_row { row_planned } else { milestoned(sentence_of(&para, piece)) };
                    out.push(DocClaim { doc, line_no: i + 1, name: piece, planned });
                }
            }
        }
    }
    out
}

/// Every test a design document names must be a test that runs. `architecture.md` Section 14 is
/// built out of "guarded by <test>" sentences and the resolution documents carry test-plan tables;
/// until this existed, both were prose that agreed with the tree only while someone remembered to
/// re-read them. The CI job was added for exactly this reason on the Rust side - this is the same
/// guarantee for the claims the documents make.
#[test]
fn design_docs_name_tests_that_run() {
    let claims = doc_claims();
    assert!(
        claims.len() > 20,
        "found only {} test-name claims across the design documents - the scan shape broke and \
         this test is now vacuous",
        claims.len()
    );
    let mut broken: Vec<String> = Vec::new();
    for c in &claims {
        match declares(c.name) {
            Declared::Running => {}
            // A named-but-absent test is legitimate only where the document says it is future work.
            Declared::NotFound if c.planned => {}
            state => broken.push(format!(
                "{}:{} names `{}` - {}",
                c.doc,
                c.line_no,
                c.name,
                match state {
                    Declared::NotFound =>
                        "no such test (renamed or deleted). Fix the name, or say where it comes \
                         from: the milestone belongs in the row's Status column, or in the same \
                         sentence as the name when the claim is prose",
                    Declared::NotATest => "exists but has no #[test] attribute, so it never runs",
                    Declared::Ignored => "is #[ignore]d, so a plain `cargo test` skips it",
                    Declared::Running => unreachable!(),
                }
            )),
        }
    }
    assert!(
        broken.is_empty(),
        "design documents claiming guards that do not run:\n  {}",
        broken.join("\n  ")
    );
}

/// A non-scenario state must carry its justification. "Structural" with no stated mechanism, or
/// "Deferred" with no repayment milestone, is an unguarded principle wearing a label - the exact
/// move this registry exists to make impossible.
#[test]
fn structural_and_deferred_states_are_justified() {
    // A milestone, or a stated trigger. "Revisit" alone and "incremental" used to pass, and they
    // named no point at which the debt comes due - 12 clauses sat behind them (Appendix B.1).
    let repayment_named = |why: &str| {
        ["M3", "M4", "M5", "M6"].iter().any(|m| why.contains(m)) || why.contains("Revisit when ")
    };
    for (n, name, clauses) in REGISTRY {
        for cl in *clauses {
            let d = cl.demands;
            match &cl.evidence {
                Evidence::Scenario(_) => {}
                Evidence::Structural(why) => assert!(
                    why.len() > 60,
                    "P{n} ({name}) \"{d}\": Structural needs the mechanism that makes violation \
                     unrepresentable"
                ),
                // An unmet clause owes the same two things whether or not a test pins it: a reason,
                // and the milestone that ends it.
                Evidence::Characterized(_, why) | Evidence::Deferred(why) => {
                    assert!(
                        why.len() > 60,
                        "P{n} ({name}) \"{d}\": an unmet clause needs a reason and a repayment point"
                    );
                    assert!(
                        repayment_named(why),
                        "P{n} ({name}) \"{d}\": an unmet clause must name where it is repaid, so \
                         this file and architecture.md Section 14 cannot disagree about what is owed"
                    );
                }
            }
        }
    }
    for fam in FAMILIES {
        for (n, clauses) in fam.rows {
            let id = format!("{}{n}", fam.prefix);
            for cl in *clauses {
                let d = cl.demands;
                match &cl.evidence {
                    Evidence::Scenario(_) => {}
                    Evidence::Structural(why) => assert!(
                        why.len() > 60,
                        "{id} \"{d}\": Structural needs the mechanism that makes violation unrepresentable"
                    ),
                    Evidence::Characterized(_, why) | Evidence::Deferred(why) => {
                        assert!(
                            why.len() > 60,
                            "{id} \"{d}\": an unmet clause needs a reason and a repayment point"
                        );
                        assert!(
                            repayment_named(why),
                            "{id} \"{d}\": an unmet clause must name where it is repaid"
                        );
                    }
                }
            }
        }
    }
}

// ---- the principles page (design-system.md Section 11a, U12, U13) -------------------------------

/// The pages live in `site/` and are read when the test runs, not compiled in, so the write mode below
/// and the check that follows it read the same files: the English page and its Korean twin, which
/// the registry's regions are written into in its own language (docs/i18n.md Section 4, LG4).
fn principles_pages() -> [(std::path::PathBuf, Lang); 2] {
    let site = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../site");
    [
        (site.join("principles/index.html"), Lang::En),
        (site.join("ko/principles/index.html"), Lang::Ko),
    ]
}

#[derive(Clone, Copy, PartialEq)]
enum Lang {
    En,
    Ko,
}

/// The words the registry's regions say, in each page's language (docs/i18n.md Section 4): a key, its
/// English for one and for more, and its Korean, `{name}` filled with a count. A clause itself stays in
/// the registry's words, and the Korean page marks it `lang="en"`.
const PAGE_WORDS: &[(&str, &str, &str, &str)] = &[
    ("tested", "tested by {n} named test", "tested by {n} named tests", "이름 붙은 테스트 {n}개로 검사"),
    ("construction", "holds by construction", "holds by construction", "구조로 성립"),
    (
        "pinned",
        "owed, today's behavior pinned by {n} test",
        "owed, today's behavior pinned by {n} tests",
        "남은 과제, 오늘의 동작을 테스트 {n}개가 고정",
    ),
    ("owed", "owed", "owed", "남은 과제"),
    ("tallyClauses", "{n} clause", "{n} clauses", "조항 {n}개"),
    ("tallyTested", "{n} tested", "{n} tested", "테스트됨 {n}개"),
    ("tallyConstruction", "{n} by construction", "{n} by construction", "구조로 성립 {n}개"),
    ("tallyOwed", "{n} owed", "{n} owed", "남은 과제 {n}개"),
    ("byPrinciple", "Clauses by principle", "Clauses by principle", "원칙별 조항"),
    (
        "ledgerCount",
        "<b>{all}</b> clauses across <b>{principles}</b> principles: <b>{tested}</b> tested by name, <b>{construction}</b> hold by construction, <b>{owed}</b> owed. Each column is a principle and each block one of its clauses, written here from the coverage registry.",
        "",
        "원칙 <b>{principles}</b>개의 조항 <b>{all}</b>개: 이름 붙은 테스트로 검사 <b>{tested}</b>개, 구조로 성립 <b>{construction}</b>개, 남은 과제 <b>{owed}</b>개. 열 하나가 원칙 하나이고 블록 하나가 그 조항 하나이며, 커버리지 레지스트리에서 그대로 옮겨 적었습니다.",
    ),
    (
        "heroCount",
        "<b>{all}</b> clauses: <b>{tested}</b> tested by name, <b>{construction}</b> hold by construction, <b>{owed}</b> owed.",
        "",
        "조항 <b>{all}</b>개: 이름 붙은 테스트로 검사 <b>{tested}</b>개, 구조로 성립 <b>{construction}</b>개, 남은 과제 <b>{owed}</b>개.",
    ),
    ("howHeld", "How each one is held", "", "각 조항을 지키는 방법"),
    ("legendTested", "Tested by name", "", "이름 붙은 테스트로 검사"),
    ("legendConstruction", "Holds by construction", "", "구조로 성립"),
    ("legendPinned", "Owed, today's behavior pinned", "", "남은 과제, 오늘의 동작 고정"),
    ("legendOwed", "Owed", "", "남은 과제"),
];

/// A page word in `lang`, its placeholders filled; English takes the entry for one when `n` is 1 and
/// the entry has one.
fn page_word(lang: Lang, key: &str, values: &[(&str, usize)]) -> String {
    let (_, one, other, ko) = PAGE_WORDS
        .iter()
        .find(|w| w.0 == key)
        .unwrap_or_else(|| panic!("no page word `{key}`"));
    let n = values.iter().find(|(k, _)| *k == "n").map(|(_, v)| *v);
    let mut s = match lang {
        Lang::Ko => ko.to_string(),
        Lang::En if n == Some(1) || other.is_empty() => one.to_string(),
        Lang::En => other.to_string(),
    };
    for (k, v) in values {
        s = s.replace(&format!("{{{k}}}"), &v.to_string());
    }
    s
}

fn page_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn page_unescape(s: &str) -> String {
    s.replace("&quot;", "\"")
        .replace("&#x27;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&")
}

/// A clause's state as the page draws it: its block's class, in the order the ledger stacks them
/// from the bottom.
fn page_state(e: &Evidence) -> (u8, &'static str) {
    match e {
        Evidence::Scenario(_) => (0, "t"),
        Evidence::Structural(_) => (1, "s"),
        Evidence::Characterized(..) => (2, "p"),
        Evidence::Deferred(_) => (3, "o"),
    }
}

/// The words a clause's list item says about its state.
fn page_state_words(e: &Evidence, lang: Lang) -> String {
    match e {
        Evidence::Scenario(t) => page_word(lang, "tested", &[("n", t.len())]),
        Evidence::Structural(_) => page_word(lang, "construction", &[]),
        Evidence::Characterized(t, _) => page_word(lang, "pinned", &[("n", t.len())]),
        Evidence::Deferred(_) => page_word(lang, "owed", &[]),
    }
}

fn page_clauses(n: u8) -> Vec<&'static Clause> {
    let clauses = REGISTRY.iter().find(|(p, _, _)| *p == n).map(|(_, _, c)| *c).unwrap_or(&[]);
    let mut out: Vec<&Clause> = clauses.iter().collect();
    out.sort_by_key(|c| page_state(&c.evidence).0);
    out
}

/// A principle's count of clauses by state, a list in either language.
fn page_tally(n: u8, lang: Lang) -> String {
    let cl = page_clauses(n);
    let count = |k: &[u8]| cl.iter().filter(|c| k.contains(&page_state(&c.evidence).0)).count();
    let parts: Vec<String> =
        [("tallyTested", &[0][..]), ("tallyConstruction", &[1]), ("tallyOwed", &[2, 3])]
            .iter()
            .filter(|(_, k)| count(k) > 0)
            .map(|(key, k)| page_word(lang, key, &[("n", count(k))]))
            .collect();
    format!("{}: {}", page_word(lang, "tallyClauses", &[("n", cl.len())]), parts.join(", "))
}

/// The chapters of principles.md and the principles under each, in document order.
fn page_chapters() -> Vec<(u8, Vec<u8>)> {
    let mut out: Vec<(u8, Vec<u8>)> = Vec::new();
    for line in PRINCIPLES_DOC.lines() {
        if let Some(rest) = line.strip_prefix("## Chapter ") {
            let n: u8 =
                rest.split(' ').next().and_then(|s| s.parse().ok()).expect("a chapter number");
            out.push((n, Vec::new()));
        } else if line.starts_with("## ") {
            out.push((0, Vec::new()));
        } else if let Some(rest) = line.strip_prefix("### Principle ") {
            let n: u8 = rest
                .split('.')
                .next()
                .and_then(|s| s.trim().parse().ok())
                .expect("a principle number");
            out.last_mut().expect("a principle sits in a chapter").1.push(n);
        }
    }
    out.retain(|(n, ps)| *n > 0 && !ps.is_empty());
    out
}

/// What the page's marked regions hold, written from the registry: the ledger, each chapter's part of
/// it, and each principle's clauses, in the page's language.
fn page_regions(lang: Lang) -> Vec<(String, Vec<String>)> {
    let cells = |n: u8, tag: &str| -> String {
        page_clauses(n)
            .iter()
            .map(|c| format!("<{tag} class=\"cell {}\"></{tag}>", page_state(&c.evidence).1))
            .collect()
    };
    let chapters = page_chapters();
    let mut out = Vec::new();
    let mut ledger = vec![
        format!(
            "<div class=\"sky\" role=\"group\" aria-label=\"{}\">",
            page_word(lang, "byPrinciple", &[])
        ),
        "  <div class=\"cols\">".to_string(),
    ];
    for (_, ps) in &chapters {
        ledger.push(format!("    <div class=\"grp\" data-n=\"{}\">", ps.len()));
        for p in ps {
            ledger.push(format!(
                "      <a class=\"col\" href=\"#p{p}\" data-p=\"{p}\" aria-label=\"P{p}, {}\">{}</a>",
                page_tally(*p, lang),
                cells(*p, "span")
            ));
        }
        ledger.push("    </div>".to_string());
    }
    ledger.push("  </div>".to_string());
    ledger.push("  <div class=\"labs\" aria-hidden=\"true\">".to_string());
    for (_, ps) in &chapters {
        let spans: String = ps.iter().map(|p| format!("<span>{p}</span>")).collect();
        ledger.push(format!("    <div class=\"grp\" data-n=\"{}\">{spans}</div>", ps.len()));
    }
    ledger.push("  </div>".to_string());
    ledger.push("  <div class=\"chn\" aria-hidden=\"true\">".to_string());
    for (n, ps) in &chapters {
        ledger
            .push(format!("    <div class=\"grp\" data-n=\"{}\"><span>{n}</span></div>", ps.len()));
    }
    ledger.push("  </div>".to_string());
    ledger.push("</div>".to_string());
    let all: Vec<&Clause> = REGISTRY.iter().flat_map(|(_, _, c)| c.iter()).collect();
    let count = |k: &[u8]| all.iter().filter(|c| k.contains(&page_state(&c.evidence).0)).count();
    let counts = [
        ("all", all.len()),
        ("principles", REGISTRY.len()),
        ("tested", count(&[0])),
        ("construction", count(&[1])),
        ("owed", count(&[2, 3])),
    ];
    ledger.push(format!("<p class=\"count\">{}</p>", page_word(lang, "ledgerCount", &counts)));
    let legend: String = [
        ("t", "legendTested"),
        ("s", "legendConstruction"),
        ("p", "legendPinned"),
        ("o", "legendOwed"),
    ]
    .iter()
    .map(|(class, key)| {
        format!("<li><i class=\"cell {class}\"></i>{}</li>", page_word(lang, key, &[]))
    })
    .collect();
    ledger.push(format!("<ul class=\"legend\">{legend}</ul>"));
    out.push(("ledger".to_string(), ledger));
    // the hero's count, beside the link to the ledger that lists them (design-system.md step 67)
    out.push((
        "count".to_string(),
        vec![format!(
            "<p class=\"p-count\">{} <a href=\"#how-held\">{}</a></p>",
            page_word(lang, "heroCount", &counts),
            page_word(lang, "howHeld", &[])
        )],
    ));
    for (n, ps) in &chapters {
        let cols: String = ps.iter().map(|p| format!("<span>{}</span>", cells(*p, "i"))).collect();
        out.push((
            format!("chapter:{n}"),
            vec![format!("<div class=\"mini\" aria-hidden=\"true\">{cols}</div>")],
        ));
    }
    for (p, _, _) in REGISTRY {
        let mut lines = vec![
            "<details class=\"clauses\">".to_string(),
            format!("  <summary><span class=\"bar\" aria-hidden=\"true\">{}</span><span class=\"tally\">{}</span></summary>", cells(*p, "i"), page_tally(*p, lang)),
            "  <ul class=\"cl\">".to_string(),
        ];
        for c in page_clauses(*p) {
            let (_, class) = page_state(&c.evidence);
            let words = page_state_words(&c.evidence, lang);
            // a clause is the registry's own English; on the Korean page it says so (WCAG 3.1.2)
            let clause = match lang {
                Lang::En => page_escape(c.demands),
                Lang::Ko => format!("<span lang=\"en\">{}</span>", page_escape(c.demands)),
            };
            lines.push(format!(
                "    <li><i class=\"cell {class}\"></i><span>{clause}<span class=\"st\">{words}</span></span></li>"
            ));
        }
        lines.push("  </ul>".to_string());
        lines.push("</details>".to_string());
        out.push((format!("clauses:{p}"), lines));
    }
    out
}

/// Replaces each marked region of `page` with what the registry writes; the begin marker's indent is
/// the region's.
fn page_with_regions(page: &str, lang: Lang) -> Result<String, String> {
    let mut out = page.to_string();
    for (name, lines) in page_regions(lang) {
        let begin = format!("<!-- registry:{name} -->");
        let end = format!("<!-- /registry:{name} -->");
        let b = out.find(&begin).ok_or_else(|| format!("the page has no `{begin}` marker"))?;
        let e = out[b..]
            .find(&end)
            .map(|i| b + i)
            .ok_or_else(|| format!("the page has no `{end}` marker"))?;
        let indent: String = out[..b].rsplit('\n').next().unwrap_or("").to_string();
        let body: String = lines.iter().map(|l| format!("\n{indent}{l}")).collect();
        out = format!("{}{begin}{body}\n{indent}{}", &out[..b], &out[e..]);
    }
    Ok(out)
}

fn clause_holds(n: u8, text: &str) -> Option<bool> {
    REGISTRY
        .iter()
        .find(|(p, _, _)| *p == n)
        .and_then(|(_, _, cl)| cl.iter().find(|c| c.demands == text))
        .map(|c| c.evidence.holds())
}

/// Every `attr="N">text</span>` in the page: the principle a span names and its text.
fn page_spans(page: &str, attr: &str) -> Vec<(u8, String)> {
    let open = format!("{attr}=\"");
    let mut out = Vec::new();
    let mut rest = page;
    while let Some(i) = rest.find(&open) {
        rest = &rest[i + open.len()..];
        let q = rest.find('"').expect("a closed attribute");
        let Ok(n) = rest[..q].parse::<u8>() else {
            continue;
        };
        let body = &rest[q + 2..];
        let end = body.find("</span>").expect("a closed span");
        let text = page_unescape(&body[..end]);
        let text = text.strip_prefix(&format!("P{n}: ")).unwrap_or(&text).to_string();
        out.push((n, text));
    }
    out
}

/// docs/design-system.md U12: the ledger, its counts and every principle's clauses are written from
/// this registry, and the build fails when the page differs. `SUPRAGNOSIS_WRITE_PAGE=1` rewrites the
/// page's marked regions instead of failing, so a change that moves a clause's state carries the
/// page's new ledger with it.
#[test]
fn the_principles_page_reads_the_registry() {
    for (path, lang) in principles_pages() {
        let page = std::fs::read_to_string(&path).expect("the principles page");
        let want = page_with_regions(&page, lang).unwrap_or_else(|e| panic!("{e}"));
        if std::env::var("SUPRAGNOSIS_WRITE_PAGE").as_deref() == Ok("1") {
            std::fs::write(&path, &want).expect("rewrite the page");
            continue;
        }
        assert!(
            page == want,
            "{} does not show the registry as it is - rerun with SUPRAGNOSIS_WRITE_PAGE=1 to \
             rewrite its marked regions, and review the diff",
            path.display()
        );
        for (n, _) in documented_principles() {
            assert!(
                page.contains(&format!("id=\"p{n}\" aria-labelledby=\"t-p{n}\"")),
                "{} has no block for P{n}",
                path.display()
            );
        }
    }
}

/// docs/i18n.md Section 4, its D8, for the regions' words: every entry holds both languages with the
/// same named placeholders, and no Korean placeholder is followed directly by a particle that would
/// change with the last sound of the word before it.
#[test]
fn the_principles_pages_words_hold_both_languages() {
    const PARTICLES: &[char] = &['을', '를', '이', '가', '은', '는', '과', '와', '로', '으'];
    let names = |s: &str| {
        let mut v: Vec<String> = s
            .split('{')
            .skip(1)
            .filter_map(|p| p.split_once('}').map(|(n, _)| n.to_string()))
            .collect();
        v.sort();
        v
    };
    for (key, one, other, ko) in PAGE_WORDS {
        assert!(!one.is_empty() && !ko.is_empty(), "{key}: a language is empty");
        for en in [one, other].into_iter().filter(|s| !s.is_empty()) {
            assert_eq!(names(en), names(ko), "{key}: the placeholders differ");
        }
        for (i, _) in ko.match_indices('}') {
            assert!(
                !ko[i + 1..].starts_with(PARTICLES),
                "{key}: a particle follows a placeholder in {ko:?}"
            );
        }
    }
}

/// docs/design-system.md U12 and U13: what a figure shows as working is a clause that holds, what it
/// shows as owed is one that does not, every Appendix A row has its entry whose owed tag follows the
/// clauses it rests on, and every figure has its case.
#[test]
fn the_principles_page_shows_held_clauses_as_held_and_owed_ones_as_owed() {
    let mut bad = Vec::new();
    for (path, lang) in principles_pages() {
        let page = std::fs::read_to_string(&path).expect("the principles page");
        let before = bad.len();
        // U13: on the Korean page a clause it names stays in the registry's English, marked so
        if lang == Lang::Ko {
            for attr in ["data-clause=\"", "data-owed=\""] {
                for (i, _) in page.match_indices(attr) {
                    if !page[..i].ends_with("<span lang=\"en\" ") {
                        let line = page[..i].lines().count();
                        bad.push(format!(
                            "line {line}: a clause without lang=\"en\" before {attr}"
                        ));
                    }
                }
            }
        }
        for (n, text) in page_spans(&page, "data-clause") {
            match clause_holds(n, &text) {
                Some(true) => {}
                Some(false) => {
                    bad.push(format!("P{n} is shown as held but the registry owes it: {text}"))
                }
                None => bad.push(format!("P{n} has no clause \"{text}\"")),
            }
        }
        let owed = page_spans(&page, "data-owed");
        assert!(
            !owed.is_empty(),
            "the page shows no owed clause, which the registry does not support"
        );
        for (n, text) in owed {
            match clause_holds(n, &text) {
                Some(false) => {}
                Some(true) => bad.push(format!(
                    "P{n} is tagged owed but the registry holds it - drop the tag: {text}"
                )),
                None => bad.push(format!("P{n} has no clause \"{text}\"")),
            }
        }
        // Appendix A: one entry per row, with the same principles on its two sides together.
        let appendix = &PRINCIPLES_DOC[PRINCIPLES_DOC.find("## Appendix A").expect("Appendix A")..];
        let appendix = &appendix[..appendix.find("\n## ").unwrap_or(appendix.len())];
        let mut rows: Vec<Vec<u8>> = Vec::new();
        for line in appendix
            .lines()
            .filter(|l| l.starts_with("| ") && !l.starts_with("| Tension") && !l.starts_with("|--"))
        {
            let cell = line.trim_start_matches("| ").split(" |").next().unwrap_or("");
            let mut nums: Vec<u8> = Vec::new();
            let b = cell.as_bytes();
            let mut i = 0;
            while i < b.len() {
                if b[i].is_ascii_digit() && (i == 0 || !b[i - 1].is_ascii_alphanumeric()) {
                    let j = (i..b.len()).find(|&j| !b[j].is_ascii_digit()).unwrap_or(b.len());
                    nums.push(cell[i..j].parse().expect("a number"));
                    i = j;
                } else {
                    i += 1;
                }
            }
            nums.sort_unstable();
            rows.push(nums);
        }
        let mut entries: Vec<Vec<u8>> = Vec::new();
        let mut rest = page.as_str();
        while let Some(i) = rest.find("<li data-a=\"") {
            let li = &rest[i..rest[i..].find('>').map(|e| i + e).expect("a closed tag")];
            let attr = |name: &str| -> Option<String> {
                let k = format!("{name}=\"");
                li.find(&k)
                    .map(|s| li[s + k.len()..][..li[s + k.len()..].find('"').unwrap()].to_string())
            };
            let mut nums: Vec<u8> = format!(
                "{} {}",
                attr("data-a").unwrap_or_default(),
                attr("data-b").unwrap_or_default()
            )
            .split_whitespace()
            .map(|s| s.parse().expect("a principle number"))
            .collect();
            nums.sort_unstable();
            let rests = page_unescape(&attr("data-rests").unwrap_or_default());
            let mut all_hold = true;
            for r in rests.split('|').filter(|r| !r.is_empty()) {
                let (p, text) = r.split_once(": ").expect("P<n>: <clause>");
                let n: u8 = p.trim_start_matches('P').parse().expect("a principle number");
                match clause_holds(n, text) {
                    Some(h) => all_hold &= h,
                    None => {
                        bad.push(format!("a tension rests on P{n}'s missing clause \"{text}\""))
                    }
                }
            }
            if rests.is_empty() {
                bad.push(format!("the tension over {nums:?} names no clause it rests on"));
            }
            let tagged = li.contains(" data-owed");
            if tagged == all_hold {
                bad.push(format!(
                    "the tension over {nums:?} is {}tagged owed, but its clauses {}",
                    if tagged { "" } else { "not " },
                    if all_hold { "all hold" } else { "are not all held" }
                ));
            }
            entries.push(nums);
            rest = &rest[i + 1..];
        }
        let (mut r, mut e) = (rows.clone(), entries.clone());
        r.sort();
        e.sort();
        if r != e {
            bad.push(format!(
                "Appendix A's rows {rows:?} and the page's tensions {entries:?} differ"
            ));
        }
        // Every figure has its case, and a case no test replays is held by the clauses its figure names.
        let at = page
            .find("<script type=\"application/json\" id=\"cases\">")
            .expect("the cases block");
        let body = &page[at..][page[at..].find('>').unwrap() + 1..];
        let cases: serde_json::Value =
            serde_json::from_str(&body[..body.find("</script>").unwrap()])
                .expect("the cases are JSON");
        for (n, _) in documented_principles() {
            let figure = page.contains(&format!("data-scene=\"{n}\""))
                || page.contains(&format!("data-demo=\"{n}\""));
            if !figure {
                bad.push(format!("P{n} has no figure"));
            }
            if cases
                .get(format!("p{n}"))
                .and_then(|c| c.get("replay"))
                .and_then(serde_json::Value::as_bool)
                .is_none()
            {
                bad.push(format!("P{n}'s figure has no case saying whether a test replays it"));
            }
        }
        if bad.len() > before {
            bad.insert(before, format!("in {}:", path.display()));
        }
    }
    assert!(
        bad.is_empty(),
        "the principles page and the registry disagree:\n  {}",
        bad.join("\n  ")
    );
}
