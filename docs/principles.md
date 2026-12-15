# supragnosis - Design Principles

> This document is the **normative document** of supragnosis. Every design/implementation/review
> decision must be justified against these principles, and an expedient decision that conflicts
> with a principle is not permitted without a revision of this document. If `architecture.md` is
> "what we build and how", this document is "why it must be built that way".
>
> Each clause is stated in the order **Principle -> Rationale -> Enforcement in supragnosis (what it mandates)**.
>
> **Enforcement says what is required, not what is built.** An Enforcement clause is in the
> imperative even where the mechanism does not exist yet, so this document must never be read as a
> status report: several clauses here (quarantine of lineage-less derived assertions, the
> self-approval check, the non-delegable recall verdict, the extraction port) are mandates awaiting a
> milestone. What is actually built is answered in exactly two places, and they are tested against
> each other: the per-clause evidence states of the coverage registry (Appendix B.1) and the deferral
> ledger in [architecture.md](architecture.md) Section 14. Where this document instead asserts a
> FACT about the system, that assertion is subject to correction like any other - two such claims
> (that a `query` passthrough tool exists) were wrong and have been fixed.
>
> **What this document governs, and what it does not.** Its subject is knowledge: what an assertion
> is, how it is modelled, who may see it, how it is agreed, and (Chapter 6) the process that carries
> it. It does not govern the engineering of the software around that process, and a decision there
> needs no principle here: the desktop app's own security posture (content policy, navigation, its
> update path), release and supply-chain practice (pinned actions, signing, notarization, dependency
> audit), the compatibility contracts between releases ([compatibility.md](compatibility.md) - a
> pinned contract is a promise about change, which Principles 10 and 14 inform but do not own), and
> the client configuration the CLI writes ([client-connect.md](client-connect.md)). Each of those
> documents states its own invariants. The boundary is drawn so that a decision outside it is not
> made to cite a principle it does not follow from - and so that a decision inside it that cites
> none is read as the signal it is: a principle is missing. That signal is how Chapter 6 came to
> exist.
>
> **A revision declares what it does.** Every revision from the 2026-10 closure review on says
> whether it *tightens* (adds
> a demand), *loosens* (permits what a clause forbade), *reinterprets* (fixes which of two readings
> governs) or *corrects a fact*. A loosening or a reinterpretation names the decision or document
> that forced it, so the direction of adaptation - the document following the implementation, or
> the reverse - is on record, the way a Characterized clause in the registry (Appendix B.1) records
> a gap without endorsing it. A tightening may wait for a milestone; a loosening may not ride on
> convenience, and a document that reads a clause differently from this one has not revised it
> until the reading is written here.
>
> Revision: 2026-07 - bitemporality made explicit (4), delegation chain (2), forgetting/consolidation (7),
> contamination defense (18), schema induction (11), MCP long-running tasks/confirmation flow (21).
> See Appendix C references for rationale.
> Revision: 2026-07 (2nd) - Chapter 5 Governance added, Principle 23 (Gate to Canon) added.
> Concrete design in [proposal-workflow.md](proposal-workflow.md).
> Revision: 2026-07 (3rd) - Observation merge norm (3): boundaries of event identity and the
> re-arrival merge rule made explicit. Query-response determinism (16): the scope of Principle 16
> extended to the read path (ordering/truncation). Valid-interval capture (4): the default
> interpretation stated to be an approximation, and capture of retroactive observations required at
> the ingest surface. Absorbing property of tombstones (3), confidence convention (2), extension of
> knowledge sovereignty to the query surface (17), trust tier as the receiver's evaluation (18),
> non-delegability of the recall verdict (23).
> Revision: 2026-07 (4th) - Two layers of query determinism (16): reproducibility and convergence
> distinguished, and retrieval aids (embedding/ANN indexes) excluded from the convergence norm (with guards).
> Preservation of unspecified confidence (2): an unspecified value is not substituted with a default.
> Revision: 2026-07 (5th) - Well-formedness of assertions (1): the boundary of ingest validation
> (well-formedness only, no content censorship) made explicit. Mechanical enforcement of structural
> evolution (14): field enumeration in the identity/total-order/merge functions must force review at
> the compile level when a field is added.
> Revision: 2026-07 (6th) - Substrate of induction (11): the substrate of schema induction made
> explicit as the second-order structure of co-occurrence (hyperedges). Hyperedges are a deterministic
> input to systematization (induction 11 / resolution 15 / consolidation 7 / contradiction
> localization 6 / health metrics 22) but not its judge - commitment goes through the existing gates
> (deterministic resolution, proposal 23, human confirmation 18).
> Revision: 2026-07 (7th) - Consolidation and curation (7/11/23): a consolidation/curation pass only
> GENERATES - it emits read-only curation signals (a pure projection) and candidate proposals, and never
> commits to the canon. A change to the current belief is surfaced as a deterministic belief diff and
> applied only through a proposal verdict (an appended observation, never a destructive edit). A
> human-facing curation console is a gated confirmation surface: its "accept" routes through the verdict
> path, not a direct write, and a recall (retraction) acceptance stays a human's direct act. Concrete
> design in [proposal-workflow.md](proposal-workflow.md) Section 14.
> Revision: 2026-07 (8th) - Federation feedback from M4 Phases 1-2 (implementation -> norms). Enrichment
> relation on the attestation union (3): an attestation may be superseded only by a strictly-more-
> informative version of itself (the sync stamp) - element-wise upgrade keeps the join a semilattice, so
> convergence is unchanged. Canonical signing/wire encodings join the compile-forced enumerating
> functions (14): a new field must explicitly decide signed-versus-derived. Convergence points split
> (16, in federation.md): fold-projections converge continuously with the log; materialized projections
> converge at re-materialization (HLC-ordered replay). Concrete design in
> [federation.md](federation.md) Sections 3/8a.
> Revision: 2026-07 (9th) - Belief resolution (M3a). The resolution policy (1/15) is fixed as a
> replaceable pure strategy whose specification must state its confidence-combining rule (2) - the
> default consumes tiers, not confidence. The tier that resolution and display consume is the
> receiver's **evaluation** (18), never a claimed value - a wire claim can never evaluate above the
> transport-provable tier. Contested beliefs are surfaced where trust ties (6) - a conflict a higher
> tier resolves stays queryable but does not demand mediation (review economics, Appendix A). Tier
> promotion to human-confirmed requires a human-direct surface (18) - the same mechanism family as
> the recall verdict's non-delegability (23/I17). Concrete design in [resolution.md](resolution.md).
> Revision: 2026-07 (10th) - Evidence states of the coverage registry (B.1): the unit of declaration
> is the clause (a principle is a conjunction of demands, and one verdict per principle hides the
> unmet demands behind the met ones), and a fourth state, Characterized, is added - a running test
> that pins non-compliant behavior is a record, not an endorsement, and with only three states it
> had nowhere to live but Scenario, where it counted as evidence the clause was met.
> Revision: 2026-10 (closure review) - *reinterprets* 7: a generated summary is node-local and
> never stored; [consolidation.md](consolidation.md) Section 7.3 had made this reading and the
> document had not followed it. *Tightens* 23: the recall verdict is a principal-signed act, and an
> elicitation response is a claim unless it carries that signature - federation.md F20 already
> demanded this. *Reinterprets* 11 against 23 (reconciles them): the explicit T-Box act IS the gate, and direct
> `define_type` is the solo-exception shortcut, not a second path. *Tightens* 5: the answer
> alphabet is enumerated, and the rule that decides refuse-or-unknown is stated. *Tightens* 21: the
> elicitation channel carries the question, not the proof of who answered. *Corrects facts* in 17
> (there is no stdio surface), 23 (six kinds for five intents; the solo exception is a configured
> premise, not an inferred one), 22 (prompts are the person's half), 4 and 19 (wording that read as a
> mutation and as a score-driven commit). Adds five tensions and a status disclaimer to Appendix A,
> and the scope and revision rules above.
> Revision: 2026-10 (closure follow-up) - *tightens* Appendix B.1: every Enforcement bullet is
> answered by a registry clause and every clause by a bullet, every design document's invariant
> table carries evidence states, and an owed clause names a milestone or a "Revisit when" trigger.
> Revision: 2026-10 (coherence review) - *loosens* 23: a claim-demotion or a recall may be
> self-approved, the correction fast-path that proposal-workflow.md Section 9 and I9 had adopted
> without this document following. *Reinterprets* 23 against 3: a destruction demand is the one act
> outside the gate, and it outranks finality - excision.md E7/E10 had made this reading.
> *Corrects a fact* in the closure-review line, which said there is no stdio surface: the
> store-opening stdio server remains, demoted rather than removed (client-connect.md Section 6), and
> P17's local trust surface now names it beside the bridge and the loopback daemon. *Corrects a
> fact* in 21: its examples named `search`, which is `search_knowledge`, and `assert_relation`, which
> architecture.md Section 7 declined under this principle because `observe` already carries relations.
> *Loosens* 2: the source reference and the confidence are carried when stated, not required. The
> schema has made both optional since M0, a required basis would be the ingest gate Principle 22
> forbids, and an unstated value is preserved as unstated - the rule this principle already gave
> confidence. *Reinterprets* 7's headline, which still said consolidation summarizes, promotes and
> demotes - the 7th revision and the closure review had made it a generator that commits nothing and
> stores no summary. *Reinterprets* the vocabulary, applying 8 to this document: "recall" names only
> the retraction - the `recall` proposal kind and its verdict - and fetching knowledge is "retrieval"
> (a retrieval aid, retrieval demotion, the retrieval weight), earlier revision lines included.
> *Loosens* 23 and 16 with I16: finality is reached at causal stability, not the moment a valid merge
> is in the log. federation.md 7a and F16 had found that a verdict's validity, read off the HLC
> prefix, can be revised by a concurrent earlier-HLC event; the decision rule stays absorbing among
> verdicts. *Reinterprets* 18: the 9th revision line's demand that promotion to human-confirmed be
> a human's direct act governs over the Enforcement's silence, and the Enforcement now carries it -
> resolution.md cited it here. *Tightens* 24 with a third refusal shape, a key this build does not
> know, which the config parser and negotiated-surface.md N8 already applied while crediting a
> refusal this principle did not list. *Loosens* 24's bind example to the rule remote-server.md R1
> generalized: a hub that admits only principals binds off loopback. *Reinterprets* 17: a remote
> workspace-less or `*` read is answered from the caller's grants on every remote surface, never
> filtered afterwards - remote-server.md 4.3 and remote-viewer.md V3 had made this reading, where
> this principle had covered only the network read tier.
> Revision: 2026-10-22 (design-system.md step 51a) - *tightens* 15: identity resolution stays
> inside one workspace. An entity merge joins entities of one workspace, and identity across
> workspaces is an explicit alignment assertion, as Principle 11 already has it for types. The
> curation report had offered the same name in two workspaces as a merge to propose, and such a
> merge belonged to no workspace's canon: Blocked in its own workspace, Merged only in the
> all-workspaces view (proposal-workflow.md I2).
> Revision: 2026-10-23 (proportion review) - a review of the remote server, the viewer relay,
> pairing and the remote window found each two to four times the size its users needed: defenses
> against threats, accidents, releases and platforms no user met, heuristics no measurement asked
> for, and every rule written three times. *Tightens* Appendix A with a tension, assurance against
> proportion. *Loosens* Appendix B.1, forced by that review: a document names no tests of its own,
> and a design step's check table lists only the rules the step changes or puts at risk. *Tightens*
> Appendix B.2: a test reads behavior, not source text. *Corrects a fact* in Appendix A's closing
> paragraph: the hub is kept minimal - a hub-and-spoke meeting point for device sync and pairing,
> with the remote MCP surface and the read tier frozen as built - so the owed mechanisms that serve
> several people on one hub are due when a second person uses one, not on a schedule (architecture.md
> Section 14).
> Revision: 2026-10-24 (remote-server.md Section 13) - *corrects facts*: the remote MCP surface
> (server profiles and principals) and the hub's read tier, frozen the day before, are removed in
> 0.11.0. Where 5, 17 and 24 cite remote-server.md and remote-viewer.md they cite the design as it
> was built; the rules hold for any remote surface, and the one that remains is federated retrieval
> over sync. 24's bind example loses its principal with the code that admits one.
> Revision: 2026-12-15 (workspace-rename.md D1) - *tightens* 23: renaming a workspace is a sixth
> intent, the seventh kind `workspace_rename`. Its merge is the person's direct act, as a recall's,
> and the console's marker proves the path, not a person.
> Revision: 2026-12-15 (v0.13.0, proposal-workflow.md Section 10 [impl]) - *tightens* 15, 19 and
> 23 until I9 is built: merging an `entity_merge` or an `entity_split` is the person's act, and the
> agent surface refuses the merge verdict (a comment, a reject or a withdrawal is still taken). The
> confident band's automatic merge stays owed, as the policy executor's verdict and never an
> agent's; Appendix A's resolution row and the review-routing row say so.

---

## Chapter 1 - The Nature of Knowledge (Epistemology)

Most errors in a system that handles knowledge arise not from the code but from **the premises about
what knowledge is**. This chapter fixes those premises.

### Principle 1. Separation of Assertion and Fact (Assertion-Belief Separation)

**What is stored is not fact but assertion.** The unit recorded in the graph is not "X is the case"
but "host H, at time T, on the basis of S, observed/asserted X". "Fact (the current belief)" is a
**derived view computed** by the resolution layer over the set of assertions, not a unit of storage.

- **Rationale**: People and agents write to the same graph. An agent's assertion can be a
  hallucination, and a person's assertion can be stale. If the judgment that promotes an assertion to
  fact is made at storage time, the basis of that judgment is lost and cannot be undone.
- **Enforcement**:
  - The observation log is the single source of truth, and the entity/relation graph is a
    materialized projection (event sourcing).
  - Resolution policy (latest-wins, confidence-weighted, etc.) must be a **replaceable strategy**;
    changing the policy must allow recomputing a different belief from the same log.
  - No API may write a "fact that did not pass through an assertion" directly into the graph.
  - **Ingest validation goes only as far as well-formedness - rejection is not transformation**: the
    ingest surface may validate and reject whether an assertion holds as an assertion (that the
    referent is non-empty, that a value is within its domain - isomorphic to enforcing the confidence
    range), and because of the permanence of the append-only log (Principle 3) this validation must
    happen before ingest. However, it must not reject an assertion on the grounds of its **content**
    (choice of notation, whether it is true, schema conformance) or transform it before placing it in
    the log - notational fluctuation is preserved verbatim and normalization is the job of the
    projection. An entity assertion with an empty name, or a relation type that is whitespace once
    normalized, is not a "differently-notated assertion" but a **non-assertion** with no referent, so
    rejecting it does not conflict with loose ingest (Principles 11/22) - looseness is tolerance of
    the degree of structuring, not an abandonment of well-formedness.

### Principle 2. Provenance Is a First-Class Citizen, Identity Is a Delegation Chain (Provenance First, Identity as Delegation Chain)

**Knowledge without provenance cannot exist.** Every observation/relation necessarily carries
(host, workspace, observed_at), and carries the source reference and the confidence its asserter
stated - one left unstated is recorded as unstated, never filled in. And **an agent usually acts on
behalf of someone** - the "who" of provenance must be expressible not as a flat host id but as a **delegation
chain** (e.g., `ashon -> claude-code@macbook`).

- **Rationale**: In a multi-host environment, the value of knowledge lies as much in "who said it and
  on what basis" as in the content itself. Provenance is a precondition for trust weighting, conflict
  resolution, audit, and after-the-fact redaction. Moreover, the shared concern of agent-identity
  standardization efforts (A2A, IETF agent-identity drafts) is that "an agent's self-declared identity
  cannot be verified for delegation" - provenance that cannot answer "under **whose authority** did
  this knowledge enter" is only half of provenance.
- **Enforcement**:
  - An observation without provenance is rejected at the ingest stage (schema-level enforcement).
  - The subject field of provenance must be able to express a delegation chain (the acting host +
    the `on_behalf_of` principal). A legacy/external observation with no chain information is recorded
    with the acting host alone, but is treated correspondingly lower in trust evaluation (Principle 18).
  - A query result must always be able to carry provenance - we do not build a query API that cannot
    answer "where did this answer come from".
  - The provenance authenticity of an event that passed through a relay/peer is guaranteed by the
    origin node's signature.
  - **Confidence convention**: confidence is in [0.0, 1.0] and its range is enforced at ingest
    (schema-level). Because self-reported confidence cannot be trusted for calibration - isomorphic to
    the problem of not being able to verify a self-declared identity - confidence is used in
    resolution/ranking only as a sub-signal of the trust tier (Principle 18). The rule for combining
    confidence across multiple attestations is not a replaceable discretion but a mandatory element of
    the resolution-policy specification. **The unspecified value is preserved**: storing an assertion
    that did not specify confidence by substituting a default (particularly 1.0) loses the distinction
    between "did not assert" and "asserted with full marks" - this is capture loss (separation of
    capture and processing, the caveat of Principle 4). The unspecified value is stored as unspecified,
    and its interpretation (what default weight to assign) is deferred to the resolution policy.

### Principle 3. Supersede Instead of Delete (Supersede, Don't Delete)

**Knowledge accumulates append-only, and stale knowledge is not erased but superseded.** Destructive
overwrite is forbidden.

- **Rationale**: Deletion destroys information, whereas superseding adds information ("this superseded
  that" is itself knowledge). Moreover, append-only immutable events are the precondition for
  content-address dedup and topology-independent replication convergence, so if this principle breaks,
  the entire sync model breaks.
- **Enforcement**:
  - The observation log is immutable / content-addressed (blake3). A modification is expressed as a
    new observation, and a withdrawal as an explicit retraction observation.
  - **Re-arrival merge norm**: an observation that arrives again under the same content address is not
    overwritten. Identity fields (content/assertion) have their sameness guaranteed by the id, while
    non-identity fields (provenance attestations, `derived_from` lineage) are merged by **monotonic
    set union** - union is commutative/associative/idempotent, so it converges regardless of arrival
    order (Principle 16). Relay duplication (a fully identical attestation) is naturally deduped by the
    union, while an independent re-observation (an attestation differing in any field) accumulates.
    The union is ordered by one **enrichment relation** (8th revision): an attestation may be
    superseded ONLY by a strictly-more-informative version of itself - identical base fields gaining
    transport metadata (the federation sync stamp) - never by a different attestation, and enrichment
    never runs backwards (a stamp is never lost). An element-wise upgrade order on a set union keeps
    the join commutative/associative/idempotent, so the convergence argument is unchanged; what it
    rules out is double-counting one act as two attestations after backfill stamping
    (federation.md Section 3/Phase 2).
    This norm resolves the point of collision between "provenance is first-class" (Principle 2) and
    "content is identity" (Principle 14) - content is the observation's identity, and provenance is
    the set of attestations about that observation.
  - Entity merge also preserves history - un-merge must be possible.
  - There is exactly one exception, a **destruction demand due to regulation/privacy**, and even in
    this case a tombstone recording "what was destroyed" is left behind. A tombstone is an **absorbing
    state** for that id (the absorbing concept of Principle 16) - a node that holds a tombstone refuses
    re-ingest / sync re-receipt of that id and keeps the tombstone, and the tombstone itself propagates
    via sync. Without this, destroyed knowledge would come back from a peer that still holds it and be
    resurrected.

### Principle 4. Bitemporal - Two Time Axes (Bi-Temporality)

**All knowledge sits on two time axes.** (1) **valid time** - the period during which it was true in
the world (`valid_from`/`valid_to`), (2) **transaction time** - the moment the system came to know it
(`observed_at`). The base premise is that knowledge decays, and decay happens on both axes.

- **Rationale**: "Team lead Kim belongs to Team A" is true only until the reorganization (valid time),
  and we may have learned that fact later (transaction time). A knowledge base with only one axis
  cannot distinguish "what was true at T" from "what we knew at T". The bitemporal model is also the
  standard practice that recent agent-memory systems (Graphiti/Zep, etc.) have converged on - only
  with this distinction is retroactive correction (learning now something that was true in the past)
  expressible.
- **Enforcement**:
  - An observation must always be able to express transaction time, and a relation its valid interval.
    A relation with no valid interval is interpreted as "from the observation time until it is
    disproven". However, this default is an **approximation** that borrows transaction time for valid
    time - a retroactive observation (learning now something that was true in the past) must specify
    `valid_from`/`valid_to`, and the ingest surface must always be able to accept them (separation of
    capture and processing - query logic may be deferred, but if capture is deferred information is
    lost).
  - Support **both kinds of time-travel query**: `as_of_valid(T)` (the world that was true at T) and
    `as_of_recorded(T)` (the system's belief as of T). The append-only log (Principle 3) provides the
    latter for free.
  - When a new observation disproves an existing belief, the old relation is handled not by deletion
    but by a new observation that asserts the close of its valid interval (`valid_to`): the
    projection shows the closed interval, and the log keeps both assertions (Principle 3). Nothing
    sets a field on a stored row.

### Principle 5. Open World Assumption (Open World Assumption)

**Absence from the graph is not falsehood.** Absence is not negation but unknown.

- **Rationale**: Distributed hosts each hold only partial knowledge, and a node before sync is always
  incomplete. The closed world assumption (CWA) holds only in a single complete DB.
- **Enforcement**:
  - Query APIs and inference rules do not treat "absent -> false" inference as the default. When
    negation is needed, it is expressed as an explicit negative assertion.
  - MCP tool responses convey a distinction between "not found" and "is false" - this is reflected in
    the response schema so that an LLM client does not misread absence as negation.
  - **The answers a read may give form an enumerated alphabet, and each value stays its own.**
    *Found.* *Not found* - absent from what this node holds, which is unknown and never false.
    *False* - an explicit negative assertion. *Unavailable* - the store or the transport failed, never
    reported as an empty result (Principle 24, federation.md F12). *Uncomputable* - a derivation this
    build cannot perform, such as a belief diff for a kind with no commit effect. *Withheld* - the
    caller is not granted the scope they named, answered as a refusal that names the scope
    (remote-server.md Section 4.3, R3, R5). *Destroyed* - a tombstone, which records the act and not the content
    (excision.md E2). *Truncated* - a bounded answer says what it left out, because a short list must
    not read as the whole list (prompts.md PR3). A surface that collapses two of these into one
    answer violates this principle, and a surface that needs a value this list lacks adds it here
    rather than locally.
  - **Refuse, or answer unknown?** One rule decides. A refusal is given for a scope the caller named
    and therefore already knows exists - a workspace. An id the caller is not granted is answered
    exactly as an unknown id is, because naming the refusal would tell them the thing exists
    (remote-server.md Section 4.3, remote-viewer.md Section 3.4). Open world toward the caller is also what denies them an
    existence oracle (Principle 17).

### Principle 6. Conflict Is Information (Contradiction Is Signal)

**Contradictory assertions are not suppressed but surfaced.** When hosts A and B make conflicting
assertions, both are preserved along with their provenance, and the resolution layer computes the
current belief while leaving the existence of the contradiction itself queryable.

- **Rationale**: In a multi-host environment, a contradiction is not an error but the most valuable
  signal that "confirmation is needed here". A system that automatically erases one side destroys the
  signal.
- **Enforcement**:
  - Resolution is a choice, not a deletion - a defeated assertion also remains in the log and can be
    reinstated upon re-resolution.
  - Provide an introspection query that lists "points currently in a contradictory state" (an entry
    point that invites a human host's confirmation/mediation).

### Principle 7. Forgetting Is Demotion, Consolidation Is Re-Projection (Forgetting as Demotion, Consolidation as Re-Projection)

**The lifecycle of knowledge does not end at ingest.** Stale or low-value knowledge is forgotten not
by deletion but by **demotion of retrieval priority**, and an idle-time **consolidation** process
re-ranks the accumulated observations and generates from them - curation signals and candidate
proposals - while committing nothing itself. The log is eternal, but retrieval is finite.

- **Rationale**: An append-only log grows without bound, and retrieval without curation is polluted by
  noise. This is the solution that recent agent-memory research has converged on - reprocessing memory
  during idle time (sleep-time) outside the user-response path to improve its representation (a
  computational analogue of memory consolidation during sleep). Separating storage (Principle 3:
  preserve everything) from retrieval (finite attention) keeps the two demands from conflicting.
- **Enforcement**:
  - Forgetting does not touch the observation log - it only adjusts weights in the projection/index
    layer (recency, usage frequency, trust tier). Demoted knowledge is always reachable by an explicit
    query.
  - Consolidation is by default a **deterministic re-projection** (consistent with Principle 16). When
    a probabilistic consolidation such as LLM summarization is used, its output is **generated
    node-local and not stored**: a summary is rebuilt from current state when it is read and labelled
    by its `mode`, because a stored summary settles the conflicts it should report, launders a
    poisoned observation into one confident sentence, and - being an observation - replicates and
    diverges across nodes ([consolidation.md](consolidation.md) Section 7.2). *If* such an output
    enters the log at all, it enters only as the enrichment of a gated candidate (a proposal's
    summary or rationale, proposal-workflow.md Section 14.1), and then as a **derived observation**
    carrying confidence and `derived_from` lineage at the lowest trust (subsumed under Principles
    1/18/19) - never as a fact, and never superseding its sources. **Generation is node-local; only
    commitment replicates** (consolidation.md C11).
  - Consolidation/re-indexing runs off the critical path of user requests (idle/batch).
  - **Consolidation generates, it does not commit.** A consolidation pass may emit (a) read-only
    **curation signals** - duplicate/grab-bag/orphan/contradiction candidates, a pure projection over the
    log + hyperedge second-order structure (Principle 11/16), surfacing them commits nothing and needs no
    gate - and (b) candidate **proposals**. But any change to the current belief goes only through the
    proposal gate (Principle 23): a deterministic **belief diff** is computed and shown, and the change is
    applied solely by an appended **verdict observation** (never a destructive edit - Principle 3). A
    human-facing **curation console** (e.g. the viewer) is therefore a gated confirmation surface - its
    accept casts a verdict, it does not write the projection/log - and a recall (retraction) acceptance is
    a human's direct act (Principle 23, non-delegable). See [proposal-workflow.md](proposal-workflow.md)
    Section 14.

---

## Chapter 2 - Ontology Design (Ontology Engineering)

Apply Gruber's (1995) ontology design principles and OntoClean (Guarino & Welty) to supragnosis's
T-Box/A-Box design.

### Principle 8. Clarity - One Meaning per Concept (Clarity)

**Every type/relation in the T-Box has a single, objective definition and a natural-language
description.** One name used for two meanings, or two names for one meaning, is not permitted.

- **Rationale**: The SRP of ontology. A concept with blurry meaning is used differently by each host,
  and the graph becomes not a set of connections but a graveyard of homonyms.
- **Enforcement**:
  - `define_type` cannot create a type without a natural-language definition (description).
  - A relation type's direction and meaning must be readable from its name (like `depends_on`). A
    catch-all relation of the `related` kind is limited to the single `relates_to`, and its use is
    treated as a temporary state meaning "not yet classified".

### Principle 9. Coherence - Contradiction-Free Inference (Coherence)

**No contradiction may be derivable from the schema and the inference rules.** Unlike Principle 6,
which permits assertion conflicts in the A-Box, the T-Box (schema) and the inference rules themselves
must be logically coherent.

- **Rationale**: A conflict of assertions is a property of the world, but a contradiction in the
  schema is a bug in the system. The two must not be confused.
- **Enforcement**:
  - A T-Box change (`define_type`) must pass a consistency check against the existing schema (cyclic
    subtypes, domain/range conflicts, etc.).
  - Inference rules verify non-derivation of contradictions via unit tests.

### Principle 10. Schema Open to Extension, Closed to Modification (Extendibility / Open-Closed)

**The T-Box is a two-layer structure.** The core ontology (the meta level, such as Observation,
Entity, Relation, Provenance, Host, Workspace) is fixed, while the domain ontology (Project, Decision,
Tool...) is opened for extension without modifying the core.

- **Rationale**: Fixing the whole schema prevents agents from expressing knowledge, while opening all
  of it makes a garbage dump. A solution isomorphic to OOP's Open-Closed: a stable core + extension
  points.
- **Enforcement**:
  - A change to the core ontology demands caution on par with a revision of this principle (a
    migration path is mandatory).
  - Adding a domain type must not invalidate existing observations/entities - a schema change that
    breaks existing data is expressed as a new type + supersede.
  - Bootstrap is "a small default set + extension" (promoting the decision in architecture.md
    section 13 to a principle).

### Principle 11. Minimal Ontological Commitment, Schema Is Induced (Minimal Commitment, Induced Schema)

**Model only the minimum needed for knowledge sharing, and leave the rest open.** Reject the
temptation to build an elaborate classification scheme up front. The default path is for the schema to
be **induced bottom-up from instances and then promoted**, rather than designed from the top.

- **Rationale**: An excessive schema is the same disease as excessive abstraction. Elaboration that is
  never used leaves only maintenance cost behind, and a classification built before actual usage
  patterns demand it is mostly wrong. Ontology-building research in the LLM era has converged in the
  same direction - from hand-crafted hierarchy design toward an approach that induces concepts/relations
  from the instance graph (clustering/generalization).
- **Enforcement**:
  - A new type/relation is added **when actual observations demand it** (the YAGNI of knowledge).
  - Always leave an escape hatch for expressing knowledge of unknown type - ingest it first as
    `Concept` + `relates_to` + free-form properties, and promote it to a type once the pattern hardens.
  - Induction goes as far as a proposal, promotion is explicit: the system (or an LLM extractor) may
    **propose** type candidates from repeated patterns, but T-Box promotion happens only through an
    explicit act that passes the consistency check of Principle 9. Because a T-Box change affects
    the canon, that act is the gate of Principle 23: a `tbox_change` proposal, whose merge is what
    defines the type. The direct `define_type` tool is the single-principal shortcut of Principle
    23's solo exception (federation.md F18) - tolerable only while one principal holds the
    workspace, and not a second path: the gate is a prerequisite of multi-principal operation.
  - **The scope of the T-Box is the workspace** (limited to the domain ontology - the core ontology is
    globally fixed per Principle 10). There is no global domain T-Box: as long as the schema is induced
    from usage, the workspace, which is the population from which it is induced, is the scope of the
    schema. Type connections across workspaces are expressed only through an explicit alignment
    assertion (bridge claim).
  - Prefer "loose ingest that can be refined later" over "a schema that blocks ingest".

**[6th revision] The substrate of induction is the second-order structure of co-occurrence
(Second-Order Structure as Induction Substrate).** If induction goes "as far as a proposal", there
must be an answer to *what* it induces from. That substrate is the **second-order structure** that
observations leave behind: the set of entities co-asserted by a single observation (a hyperedge) is a
derived view that deterministically recovers from the log the "what was said together" (context) that
the binary-relation projection discarded (Principles 1/16), and as "observation about observation"
(meta-knowledge) it is the very supra-gnosis this project promised in its name. This second-order
structure becomes the common reference point not only for schema induction but for systematization as
a whole - resolution (Principle 15), consolidation (Principle 7), contradiction localization
(Principle 6), curation health metrics (Principle 22) - so that the knowledge system raises its own
self-refinement agenda.

- **Enforcement (extension)**:
  - **A reference, not a judge.** A hyperedge only *generates* candidates/proposals; commitment
    (merge/promotion/schema definition/retraction) goes through the deterministic resolution rule
    (Principle 15), the proposal workflow (Principle 23), and human confirmation (Principle 18). If a
    derived view writes to the canon directly, it violates Principles 1/19 - this is not a new
    authority but a **new input** attached to the existing gated flows.
  - **A projection, not storage.** A hyperedge does not replace the binary Relation model (Principles
    10/12) - it coexists as an undirected/untyped/n-ary derived view, and binary paths such as
    traverse remain as they are. It is identified by its member set, and observations are its
    attestations (isomorphic to the identity model of Principles 3/14: multiple observations that
    produced the same member set are deduped and accumulate as attestations).
  - **Induction outputs are also lineage-bearing + low-trust.** A derived observation
    summarized/promoted from a hyperedge carries its source via `derived_from` and starts at the
    lowest trust - so that unverified co-occurrence is not laundered into the canon (Principle 18).
  - **The criterion is deterministic, the priority is discretionary.** Candidate *generation* is a
    deterministic function of the log, so it converges across nodes (Principle 16). The ordering of
    "what to review first" is curation UX, so heuristics are permitted. Because a corroboration
    (repeated co-assertion) signal cannot be verified against self-declaration, only **independent
    sources** (by delegation-chain principal) are counted (Principles 2/18).
  - **Co-occurrence is a weak signal.** Correlation is not identity/causation - repeated co-membership
    is only a hypothesis generator, so candidates are inherently low-confidence (this low-trust
    treatment prevents the classic failure of knowledge-graph induction that over-trusts co-occurrence
    as fact). A mismatch between asserted cohesion (a hyperedge) and emergent cohesion (a structural
    cluster) is not suppressed but left as a signal (Principle 6).

### Principle 12. Minimal Encoding Bias (Minimal Encoding Bias)

**The knowledge model is not tied to a particular store/representation format.** The model is defined
at the knowledge level, and whether the encoding is a B-tree, Datalog or RDF is the adapter's concern.

- **Rationale**: The store choice (architecture.md section 6) is a decision that can change. If
  encoding leaks into the model, the store holds the domain hostage. This has been paid once rather
  than merely asserted: the file-backed store was replaced wholesale (Datalog/RocksDB -> an embedded
  B-tree, architecture.md Section 6) and the knowledge model did not move - the same port, held by
  one conformance suite.
- **Enforcement**:
  - `supragnosis-core` does not depend on any store crate (dependency direction is enforced).
  - It is a violation if a store-specific concept (e.g., a particular index structure) is exposed in
    the domain model / MCP surface. Should the `query` passthrough tool ever be opened it is the
    only permitted exception, and then only documented as an "escape hatch for advanced users";
    whether to open it, and under what authorization guard, is an open decision in architecture.md
    Section 13.

### Principle 13. Distinguishing Essence from Role (Rigidity - OntoClean)

**The is-a hierarchy is used only for essence (rigid).** "Person" is an essence, but "reviewer" is a
role. Roles/states/stages are modeled not as subtypes but as relations or as properties with a valid
time interval.

- **Rationale**: Making a role a subtype creates (isomorphically to a Liskov violation) the
  contradiction that the entity's type must change every time it changes roles. Overuse of is-a is the
  most common path to ontology decay.
- **Enforcement**:
  - Keep the T-Box subtype hierarchy shallow (2-3 levels by default).
  - `define_type` guideline: if the answer to "can this entity stop being that type?" is "yes", it is
    a relation, not a subtype.

---

## Chapter 3 - Connection and Trust (Identity, Federation & Trust)

The reason supragnosis exists is the **connection** of hosts. This chapter fixes the principles for
connection to actually hold, and the defenses against the threats that connection creates.

### Principle 14. Stable Identifiers for Everything (Stable Identifiers)

**Every entity/observation/type has a globally stable identifier** (an application of the Linked Data
principle). The identifier is invariant even when location/store/host changes.

- **Rationale**: Connection across hosts is, in the end, reference. If identifiers are unstable, every
  link in the graph becomes a dangling pointer.
- **Enforcement**:
  - The observation id is a content address (blake3) - since content is identity, path-independent
    dedup holds.
  - The entity id is a resolved canonical id, and even on merge the old id keeps a forwarding to the
    new id (referential integrity).
  - A `supragnosis://` URI must be dereferenceable - whoever knows an id can look up the thing it
    denotes (exposed as an MCP Resource).
  - **Mechanical enforcement of structural evolution**: functions that **define semantics by
    enumerating fields** - such as identity (content-address hash encoding), attestation total order
    (the basis of merge dedup), re-arrival merge (absorb), and **canonical signing/wire encodings**
    (the attestation signing bytes of federation, 8th revision) - are written so that review of those
    functions is forced at the compile level when a field is added to the model (exhaustive
    destructuring, etc. - so that a missing enumeration becomes a compile error). Whether a new field
    is content identity, an attestation-distinguishing axis, a merge target, or **inside the signed
    bytes (origin-asserted) versus outside (receiver-locally derived)** must be an explicit decision,
    not a silent default - an omission manifests as id collapse of distinct assertions (this
    principle), loss of attestation dedup (Principle 3), or a field a relay can forge unnoticed
    (Principle 18), and the diligence of a review is not a guarantee against it.

### Principle 15. Identity Resolution Is the Substrate's Responsibility (Resolution Is Substrate's Job)

**The "problem of calling the same thing by different names" is solved by supragnosis, not the
client.** Hosts speak in their own vocabularies, and the resolution layer makes the connection.

- **Rationale**: Pushing entity resolution onto the client produces as many different resolution
  policies as there are hosts, and the graph shatters into fragments of the same subject. In a system
  whose purpose is connection, resolution is not an add-on feature but a reason for being.
- **Enforcement**:
  - `observe` does not require a canonical id from the client - it lets the client speak by
    name/alias, and the server does the resolution.
  - Resolve conservatively: holding off (keeping the two entities + a candidate link) is better than a
    merge made without conviction. A wrong merge is more expensive than a wrong split (though, by
    Principle 3, both must be reversible).
  - The resolution history (what became what, on what basis) is retained as provenance.
  - **Resolution stays inside a workspace.** An entity merge joins entities of one workspace - the
    population an id is resolved in (Principle 14) and the sharing unit (Principle 17) - so the same
    name in two workspaces is two entities, and an all-workspaces read is the union of each
    workspace's resolution. Identity across workspaces is expressed only through an explicit
    alignment assertion (bridge claim), as type connections are (Principle 11).

### Principle 16. Topology-Independent Convergence (Topology-Independent Convergence)

**Nodes with the same set of observations materialize the same graph.** No matter which path
(hub/peer/hybrid) or in what order events arrived, the result is identical.

- **Rationale**: Without this property, federation becomes N systems each with a different semantics
  per topology. Only with deterministic convergence (CAS dedup + HLC ordering + deterministic
  projection) does the "manner of connection" become a purely operational choice.
- **Enforcement**:
  - No use of nondeterminism (wall clock, arrival order, random numbers) in projection/resolution
    logic. When ordering is needed, use HLC; when randomness is needed, derive the seed from the event.
  - **Query responses must be deterministic too**: search/traversal responses over the same graph
    state must be reproducible down to the sort order and the limit truncation. It is a violation if
    the iteration order of an internal data structure (hash map, row order) leaks into the response -
    ties/truncation are pinned by a stable key (id).
  - **Two layers of query determinism - reproducibility and convergence**: (a) **reproducibility**
    (same query against the same state of the same node -> same response) is the duty of every query
    surface - semantic retrieval (ANN) also upholds this by pinning ties/truncation with a stable key.
    (b) **convergence** (two nodes with the same observation set -> same response) is the duty of the
    deterministic read surfaces (exact lookup, graph traversal, keyword search). A semantic-retrieval
    index (embeddings, ANN graph) is not part of the materialized graph but a **node-local retrieval
    aid** - being an insertion-order-dependent approximate structure, it cannot promise convergence
    across nodes, and need not (the storage/retrieval separation of Principle 7, the retrieval/commit
    separation of Appendix A) - it is not subject to the convergence norm. This exemption, however,
    presumes two guards: when a retrieval result becomes an input to a commit (merge/promotion, etc.), it
    must pass through the deterministic rules again (Principle 19), and a query response must label
    which surface it came from (mode) so that a client can distinguish the convergence surface from the
    retrieval aid.
  - This property is verified continuously by test: maintain a property test that injects the same
    event set in random order/partitioning and checks graph identity.
  - **Convergence and monotonicity are different properties.** Convergence is "order-independent - the
    same set yields the same result", while monotonicity is "stability under set growth - an
    already-reached conclusion is not overturned by further events arriving". A deterministic fold
    gives convergence, but "from when may a conclusion be trusted and derivations stacked on it"
    (finality) holds only when the decision rule forms a semilattice (absorbing state) and is thus
    monotonic. An ordering function (of the first-writer-wins kind) converges but is not monotonic,
    because a late-arriving early-timestamped event can change the conclusion. Therefore a terminal
    state on which derivations accumulate is designed as an absorbing state (proposal-workflow.md I16),
    and where what reaches it is still read off an ordering, it is final only once that ordering can
    no longer change - causal stability (federation.md 7a).

### Principle 17. Knowledge Sovereignty - Selective Sharing (Knowledge Sovereignty)

**It must not be the default that all knowledge goes out.** What to share is decided by the host that
created the knowledge, and the sharing boundary is enforced at the sync layer.

- **Rationale**: Trust in a local-first system comes from "what is mine is under my control". If
  sharing is the default, people stop ingesting sensitive knowledge at all, and the system loses its
  most valuable knowledge.
- **Enforcement**:
  - Sharing is a workspace whitelist opt-in (default: no sharing).
  - Filters/redaction are applied at the sync boundary - what must not leave is filtered out before it
    reaches the peer node (not a delete request after it arrives).
  - **The sharing boundary applies to the remote query surface too**: if only the sync filter is
    blocked while the remote MCP query is left open, the same knowledge goes out through a different
    door. Reads by a remote (non-local) client are governed by the sharing whitelist, and a
    node-wide query - every workspace the node holds - exists only on the local trust surface: the
    one OS user who holds the node's token file and store (the bridge and the loopback daemon,
    architecture.md Section 10, and the store-opening stdio server, client-connect.md Section 6). A
    remote surface answers a workspace-less or `*` read from the caller's grants alone - an omitted
    workspace may name one grant, and `*` is their union computed one workspace at a time, never
    filtered afterwards (remote-server.md Section 4.3, remote-viewer.md V3).
  - Provide a secret-redaction hook at ingest, but this is an aid to, not a replacement for, the
    sharing filter (defense in depth).

### Principle 18. Writes Are an Attack Surface (Writes Are an Attack Surface)

**Every observe is a potential source of contamination.** The integrity of knowledge is not
guaranteed by signatures (transport integrity) alone - a signature only proves "who sent it", not
"whether the content is true". Defense against contamination is done with the defense-in-depth of
trust tiers, lineage tracking, and quarantine.

- **Rationale**: Memory/context contamination is a real-world threat formally listed in the OWASP
  Agentic Top 10 (2026) (ASI06). The typical path: an agent reads a contaminated external document ->
  summarizes and ingests it into the knowledge base -> the contamination becomes persistent ->
  **cross-contamination** propagates into the outputs of other agents that read that knowledge. For
  supragnosis, whose purpose is to connect the knowledge of many hosts, this is not a peripheral
  threat but a frontal one.
- **Enforcement**:
  - **Provenance trust tier**: every observation carries a tier according to the verification level of
    its source (e.g., human-confirmed > signed trusted host > agent extraction from a signed host >
    unverified external source). The tier is reflected in resolution weighting and query ranking.
  - **Mandatory lineage**: an assertion derived from other knowledge/external content (summary,
    inference, extraction) must be traceable via `derived_from` back to the source observation. A
    derived assertion without lineage is not refused ingest (in tension with Principle 22) but marked
    as quarantine at the **lowest trust tier**.
  - **Sanitizability**: when a contaminated source is discovered, it must be possible to trace back
    its entire derived tree by lineage and retract them in bulk (the retraction observation of
    Principle 3) - lineage is the recall list.
  - **Promotion** of the trust tier happens **only explicitly** (human confirmation, independent
    cross-source verification, etc.). Trust does not rise by itself just because time has passed.
    Promotion to human-confirmed is a human's direct act, never delegated to a machine
    (resolution.md Section 6, federation.md F17/F20).
  - **The tier is the receiver's evaluation**: a trust tier is not a stored attribute that an event
    self-declares, but an evaluation the receiving node computes based on provenance (delegation chain,
    signature, verification history at its own node). A tier annotation carried on an observation that
    arrived via sync is only the sending node's evaluation record and does not bind the receiving node
    - a malicious peer's "human-confirmed" self-declaration must not be able to contaminate the trust
    of the receiving graph (isomorphic to the concern of Principle 2 about not being able to verify a
    self-declared identity).

---

## Chapter 4 - System Composition (System Design)

### Principle 19. Deterministic Core, Probabilistic Edge (Deterministic Core, Probabilistic Edge)

**The main body of supragnosis is a deterministic substrate.** Probabilistic components such as
LLM/embedding are replaceable adapters behind ports, and the correctness of the core must not depend
on them.

- **Rationale**: The reason this project exists is the diagnosis that "an LLM is probabilistic and
  therefore cannot be a knowledge base". It is self-contradictory if the core of that solution is
  itself probabilistic again. An LLM is an excellent **extractor/consumer** of knowledge, not a
  **store/judge**.
- **Enforcement**:
  - Extraction (Extractor) / embedding (EmbeddingProvider) are ports. Even without them the system
    operates, though degraded (no embedding -> keyword search).
  - When the output of a probabilistic component becomes knowledge, it must enter as an assertion
    carrying confidence (subsumed under Principle 1) - it is a violation if an LLM extraction result is
    turned into fact without annotation.
  - In entity resolution, embedding similarity goes only as far as candidate generation; merge
    commitment is a verdict observation (Principle 23) - a person's, or a policy executor's automatic
    verdict whose routing premises the fold re-validates (proposal-workflow.md I15). The executor is
    not built, and until I9 is built, the merge is the person's alone: the agent surface refuses
    it (proposal-workflow.md Section 10 [impl]). A similarity score never becomes a merge without a
    verdict observation (resolution-identity.md IR2): a threshold may decide what the executor proposes, and only the verdict changes the canon.

### Principle 20. Purity of the Domain (Hexagonal Purity)

**`supragnosis-core` has zero IO dependencies.** Store/network/embedding are all behind port traits,
and the dependency direction always points from the outside (adapters) to the inside (the domain).

- **Rationale**: The knowledge model is the longest-living asset in this system, while the
  store/protocol are the parts that change first. If things with different lifetimes are not isolated,
  replacing a part becomes a rewrite of the asset. (It is also the structural enforcement mechanism for
  Principle 12.)
- **Enforcement**:
  - It is a violation if an IO crate (tokio, redb, reqwest, etc.) appears in `core`'s `Cargo.toml`.
  - All engine logic must be unit-testable with an in-memory adapter alone.

### Principle 21. A Narrow, Clear Surface for the LLM (Narrow, LLM-Legible Surface)

**MCP tools are few, and each tool expresses one intent.** The default surface is intent-level tools
such as `observe`/`search_knowledge`/`traverse`/`propose`, not the exposure of a general-purpose query
language.

- **Rationale**: The primary user is the LLM agent. An LLM uses narrow, honestly-named tools well, and
  uses an infinitely expressive query language (SPARQL/Datalog) poorly. The design of the tool surface
  is this system's UX.
- **Enforcement**:
  - The criterion for adding a new tool: "is it a recurring intent of the agent?" It is not added
    merely because it is expressible (the API version of Principle 11).
  - Tool descriptions/parameters/error messages are written so that the LLM can self-correct - a
    failure response includes "why it failed and what to do differently".
  - **Long-running work does not block**: work that takes a long time, such as sync/consolidation/bulk
    re-projection, is exposed as a pollable task handle (aligned with the MCP Tasks extension -
    polling-style tasks were fixed as an official extension in the 2026-07 spec). Points that need
    human confirmation (merge approval, contradiction mediation, trust promotion) are expressed via
    MCP's input-request flow (elicitation / multi round-trip), so that the "human mediation" of
    Principles 6/18 is possible at the protocol level. The flow carries the question to the person;
    it does not prove who answered. An answer reaches the server over the same channel as the
    agent's own calls, so a confirmation that grants a tier or decides a recall must still arrive as
    the principal's own signed act (Principles 18/23) - the channel is a convenience, never the
    evidence.
  - `query` (Datalog passthrough) may exist only as an advanced escape hatch under a permission
    guard; its absence is the stricter state, not a gap.

### Principle 22. Knowledge Management Is a By-Product of Work (Knowledge as a By-Product)

**If knowledge ingest becomes a separate labor, the system dies.** supragnosis is designed so that
knowledge accumulates naturally within the flow in which a host works - the output of work becomes
knowledge.

- **Rationale**: The common cause of death of knowledge-management systems that relied on manual
  curation is "no one enters anything". The opportunity of the agent era is that agents can be made to
  shed observations while they work, and seizing this opportunity is what differentiates this project.
- **Enforcement**:
  - `observe` must have minimal friction: free text + optional structured assertions. It does not
    require perfect structuring as a precondition for ingest (resonating with Principle 11).
  - Tool descriptions are written to induce the agent to observe/search voluntarily during work.
    That is the agent's half, and only descriptions can carry it: MCP prompts (`brief`,
    `what-do-we-know-about`, `curate`, `review-proposal` - [prompts.md](prompts.md)) are invoked by
    the person and carry the person's half - what the agents learned reaches them as a reading on
    request, and curation reaches them as decisions beside that reading, never as a document to
    maintain.
  - Curation (type promotion, merge confirmation, contradiction mediation, trust promotion) is
    designed not as separate work but as micro-decisions that surface naturally in query results.

---

## Chapter 5 - Governance (Governance)

Fix the procedure by which multiple subjects agree on a single canon.
Concrete design in [proposal-workflow.md](proposal-workflow.md).

### Principle 23. Gate to Canon (Gate to Canon)

**Ingest is free, and promotion to the canon happens only through a proposal.** The six intents that
affect the canon - tier promotion, tier demotion, entity identity (merge and split, the two directions
of one intent), T-Box change, recall, renaming a workspace - go only through the proposal workflow;
they are the seven proposal kinds. And **a proposal is itself knowledge**: the creation/review/verdict of a
proposal are all observation events, and are governed by this principle just the same.

- **Rationale**: The pattern that code collaboration validated with the PR - placing a reviewable gate
  between an individual's work and the shared canon - holds for knowledge too. However, in knowledge
  the gate must be a **gate of tier**, not a gate of existence (since Principle 22 forbids an ingest
  gate). Wikidata's "open ingest + rank/patrol tier management" is a 20-year precedent for this
  structure. Moreover, making the proposal a separate subsystem would doubly implement
  provenance/convergence/preservation, so expressing the proposal as an observation is correct both
  logically and economically.
- **Enforcement**:
  - It is a violation if there is an API path by which a change affecting the canon bypasses the
    proposal. Conversely, it is also a violation if the proposal procedure blocks or delays observe (no
    bidirectional gating). The one act outside the gate is a destruction demand (Principle 3): it
    removes what the canon rested on rather than changing a tier, so it is held to the recall
    verdict's bar instead of passing through review, and a decision whose record it destroys is
    un-decided (excision.md E7/E10, Appendix A).
  - A proposal's state is a deterministic fold of the event stream (Principle 16). The passage of
    wall-clock time causes no transition, and auto-merge/expiry are also expressed only as explicit
    events.
  - Concurrent verdicts converge via a decision rule that treats a valid merge as an absorbing state.
    Beyond convergence (order-independent), it is **monotonic in the verdicts** - once a valid merge
    is among them, no further verdict cancels the promotion. Whether a verdict is valid is read off
    the log before it, so an event authored concurrently, without seeing it, can still change that
    until the verdict is causally stable; from then on no event's arrival can retroactively cancel
    the promotion (federation.md 7a, F16). A reversal (demotion) is always a new proposal.
  - Before merging, a belief diff (promotions/reversals/new contradictions/blast radius) and check
    results must already be computed - a merge without a diff is a merge without review.
  - A rejection is not a negation (Principle 5). No verdict deletes an assertion (Principle 3).
  - Self-approval is forbidden (by the delegation chain's principal). The solo exception - a
    deployment configured single-principal, which is a premise the node cannot infer from its log,
    since an absent second principal is unknown rather than known absent (Principle 5, federation.md
    F18) - attaches a self-attested marker so that it is distinguished in trust evaluation upon
    federation (Principle 18). The one other exception is correction: a claim-demotion or a recall
    may be approved by its own proposer, because demoting what you introduced destroys nothing
    (Principle 3) and waiting for a second reviewer would widen the window in which the
    contamination is read (proposal-workflow.md Section 9, I9). It relaxes who may approve, not
    how: a recall verdict is still the principal's own act, never an agent's proxy (below).
  - **The recall verdict is non-delegable**: because bulk retraction of a derived tree is the verdict
    with the largest destructive radius, it cannot hold as an agent's proxy verdict through the
    delegation chain ("under the human principal's authority") but must be the human's direct act: a
    principal-signed act (federation.md F20 strength (ii)). An elicitation response (Principle 21) is
    not by itself such an act - it reaches the server over the same channel as the agent's own calls,
    so to the receiver it is a claim that a human answered, and Principle 18 forbids a claimed
    verification level from binding; it qualifies only when it carries the principal's signature
    over the act. Until principals sign their acts, the local deployment tells the two apart by
    surface (resolution.md Section 6), which is the weaker guarantee and is named as such there.
    This blocks the path by which a contaminated agent bulk-retracts without human eyes via proxy
    self-approval (this is exactly the scenario Principle 18 guards against).

---

## Chapter 6 - Operation (Operational Posture)

The chapters above are about knowledge: what it is, how it is modelled, who may see it, how it is
agreed. This one is about the program that carries it. Its subject is not an assertion or a canon but
a process on someone's machine, and the questions it answers - what happens when the configuration is
wrong, what may be worked around without being asked - have their own logic. They are engineering
judgments about an application, not claims about an ontology, and mixing them into Chapter 4 hid that.

### Principle 24. Degrade Loudly, Refuse Only When Proceeding Is Worse (Operational Posture)

**A node keeps serving what it can.** When a subsystem cannot come up, it comes up disabled and says
so; the process does not exit. Refusal is reserved for the cases where continuing would serve
something wrong - knowledge silently absent, or a surface open without authentication.

- **Rationale**: This is an application-development principle rather than a claim about knowledge, and
  it exists because the failure it prevents is social. An upgrade that will not start over a
  configuration mistake teaches operators to fear upgrades, and a knowledge server people are afraid
  to upgrade stops receiving the fixes that make it trustworthy. The cost is asymmetric: a federation
  link that does not come up costs the sync it would have done, while a refusal costs every local
  read the node was serving. Nothing about a missing hub credential makes the local graph unsafe to
  read.
- **Enforcement**:
  - **Degrade, and be loud in the place that is read.** A startup log is not enough - it scrolls
    away, and a degrade nobody can see afterwards has become a silent one, which is what Principle 5
    forbids. Every workaround is reported on the operator's own surface (for federation, the
    `config_notes` of `sync_status`), stating what was ignored and what to change.
  - **Refuse when proceeding would be worse than stopping.** Three shapes qualify. Serving an answer
    that is wrong rather than absent: a store this build cannot read must not come up empty beside it,
    because "no knowledge" and "knowledge unavailable" are different answers (Principle 5). And
    opening a surface the configuration did not authorize: a non-loopback bind without TLS, or with
    nothing admitted - no node and no open invitation - refuses, because degrading
    there would serve in the open. The listener refuses, not the node: what else it serves stays up
    and says why the listener is down. *(Revised 2026-10-22 by the author for pairing.md, decision D5: an
    invitation the person has just made admits its holder's preview and join, and nothing
    else.)* And running a configuration other than the one written: a key this build does not
    know refuses, because a misspelled key parses clean and does nothing, and where it sits in an
    allowlist entry that silence decides who may connect (negotiated-surface.md N8).
  - **Narrow without asking only in the direction the safety principle already prefers.** A
    configuration mistake may be worked around by sharing *less* - the asymmetry Principle 17 relies
    on - and never by sharing more. Dropping an allowlist entry that admits this node is permitted
    because it can only remove a credential; adding a grant to make a config consistent is not, at
    any volume of logging.
  - **The operator's file is theirs.** A workaround applies to the running state; it does not rewrite
    what they wrote. A mistyped id stays in the file to be corrected, because silently repairing it
    would also silently discard the intent behind it.
  - **A precedence rule is allowed when it is stated.** Two conflicting settings may resolve by a
    documented precedence that names what it ignored. What Principle 5 forbids is degrading in
    silence, not choosing at all - and refusing to choose is a poor trade when the alternative is a
    node that will not start.

---

## Appendix A - Tensions Between Principles and Priorities

Principles can be in tension with each other. Guidance for judgment upon conflict:

| Tension | Judgment |
|------|------|
| Loose ingest (11, 22) vs schema clarity (8, 9) | **Prioritize ingest**, but leave a refinement path. Knowledge that never came in cannot be refined either. |
| Loose ingest (22) vs contamination defense (18) | **Do not block ingest; defend with trust.** Suspicious knowledge comes in too, but is quarantined at the lowest tier - not locking the door but attaching a label. |
| Preservation (3, 6) vs privacy (17) | **Privacy wins.** A destruction demand is the only exception to Principle 3 and leaves a tombstone. |
| Preservation (3) vs forgetting (7) | Not a conflict - **the log is eternal and retrieval is finite.** Forgetting is the allocation of attention, not of storage. |
| Aggressiveness of resolution (15) vs conservatism | **Conservatism is the default.** Auto-merge only in the confident band, and only as the policy executor's verdict, which is owed; when ambiguous, hold off with a candidate link. Until I9 is built every entity merge and split is the person's act (proposal-workflow.md Section 10 [impl]). |
| Minimal tool surface (21) vs expressiveness | **Minimal is the default.** An expressiveness demand is first validated by composing existing tools, and promoted only when it is a repeated pattern. |
| Deterministic core (19) vs semantic search quality | Use the probabilistic element only **to widen retrieval**, and commit deterministically. |
| Availability (24) vs failing fast on a bad config | **Degrade loudly.** A node that will not start over a configuration mistake costs every local read; the mistake costs only the subsystem it broke. Refuse only where continuing would serve a wrong answer, an unauthorized surface, or a configuration other than the one written. |
| Gate (23) vs minimal friction (22) | **The gate is on promotion only, not on ingest.** Even when review is backlogged, knowledge already exists and circulates at a low tier. |
| Review rigor (23) vs reviewer's attention | **Most is automatic, only a few go to a human.** Only new contradictions/high-impact/structural changes/recall force human review, and an entity merge or split until I9 is built. A workspace rename is the person's console act and never waits in review (workspace-rename.md D1). |
| Explicit promotion act (11) vs the gate (23) | **The gate is the act.** A `tbox_change` merge defines the type; direct `define_type` is the solo-exception shortcut (federation.md F18), not a second path. |
| Gate and finality (23, I16) vs a destruction demand (3, 17) | **Destruction wins.** Excision does not pass through the gate, which governs tier and not existence, and a decision whose opening row or only valid verdict is excised is un-decided with its effects. Finality is a theorem about a log that only grows; excision is the one act that shrinks it. The person sees which decisions fall before the act (excision.md E7/E10). |
| Un-merge must be possible (3, 15) vs merge as an absorbing state (23, I16) | **Both hold.** A split is a new proposal and is not absorbing (unmerge.md S1/S8); the merge stays in the log and only its forwarding is removed. |
| Honesty about absence (5) vs no existence oracle (17) | **Unknown, not refused, for an id outside the grants.** Open world toward the caller is also what hides existence; a refusal is for a scope the caller named (Principle 5, remote-viewer.md 3.4). |
| Human mediation at the protocol level (21) vs receiver-evaluated trust (18) | **The channel carries the question, the signature carries the answer.** An elicitation response alone grants nothing above the agent surface's ceiling (federation.md F20). |
| Assurance (18, 24) vs proportion | **Guard what a person meets now.** A defense against a threat, an accident, an older release or a platform that no current user meets is written as owed, with the event that brings it due, and is not built: it costs every later change and protects no one yet. The exception is what keeps a secret, or knowledge a person did not share, from leaking - that is built with the surface it guards, in its smallest form. |
| Convergence (16) vs node-local trust evaluation (18) | **Not a conflict.** Evaluation is a function of the attestation alone, and the surface marker and the canon policy are in the log (F16), so one log gives one canon; what differs between nodes is which events they admit (F6) - the set, not the fold. |

The judgments above are norms, not a status report. Several of the mechanisms they name - the
quarantine tier, the tombstone, retrieval demotion, the auto-merge band, the informative checks that
route review - are owed, and the registry (Appendix B.1) and [architecture.md](architecture.md)
Section 14 say which. A tension whose resolving mechanism is unbuilt is resolved on paper only, and
until the mechanism exists the conservative side holds by default: nothing is removed, demoted or
merged automatically, and "privacy wins" is a promise the system cannot yet keep. The mechanisms that
serve several people on one hub - the multi-principal gate and canon policy, signed acts, excision's
cross-principal path - are due when a second person uses a hub: the hub is kept minimal, and until
then deployment is one person's machines (architecture.md Section 14).

## Appendix B - Review Checklist

Questions to apply quickly during design/PR review:

- Does this change write a fact without going through an assertion? (Principle 1)
- Does ingest validation reject/transform an assertion's content beyond well-formedness? Conversely,
  is there a path by which a non-assertion (empty referent) gets placed in the permanent log?
  (Principle 1)
- Is there a path that stores without provenance? Does the delegation chain break? (Principle 2)
- Does it destructively overwrite something? Does a re-arrival of the same content address overwrite
  non-identity fields (attestation/lineage)? (Principle 3 merge norm)
- Is there a path by which the receiving node trusts a trust tier/confidence self-declared by another
  node without re-evaluation? (Principles 2/18)
- Is there logic that confuses valid time with transaction time? (Principle 4)
- Is there logic that interprets absence as negation? (Principle 5)
- Does forgetting/consolidation touch the observation log? (Principle 7)
- Does a consolidation/curation pass commit to the canon directly, bypassing the proposal gate and the
  belief diff? Does a curation UI mutate the projection/log instead of casting a gated verdict
  observation, or accept a recall on an agent's behalf? (Principles 7, 19, 23)
- Is something modeled as a subtype actually a role? (Principle 13)
- Does adding a model field force compile-time review of the identity/total-order/merge functions?
  (Principle 14)
- Did nondeterminism enter the projection? (Principle 16, verified by property test)
- Does derived knowledge have `derived_from` lineage? Is there an ingest path with no trust tier?
  (Principle 18)
- Is a candidate induced from a hyperedge/co-occurrence reflected in the canon without a gate
  (deterministic resolution/proposal/human confirmation)? Is the induction output missing
  lineage/low-trust? (Principle 11 second-order structure, 15, 18, 23)
- Is there a path by which trust promotion happens implicitly? (Principle 18)
- Does resolution or display consume a claimed tier instead of the receiver-evaluated effective
  tier? Can an agent-surface verdict grant human-confirmed? Is a conflict resolved without staying
  queryable? (Principles 6/18, resolution.md R4/R7/R8)
- Did an IO dependency creep into `core`? (Principle 20)
- Is the new MCP tool really a recurring intent? Does long-running work block? (Principle 21)
- Does this feature demand extra labor from the host? (Principle 22)
- Does a change affecting the canon bypass the proposal? Did wall-clock/nondeterminism enter the
  proposal state? (Principle 23)
- Is there a path that makes self-approval possible, outside the solo and correction exceptions?
  (Principle 23)
- Do we measure retrieval quality? - search/retrieval changes are verified with a regression eval set in the
  style of a memory benchmark (LongMemEval-like). (Principle 19 and Appendix A: the probabilistic
  element only widens retrieval, so how far it widens it is measured, not assumed.)
- Does this change assert something about the system that another document contradicts? The coverage
  registry checks that a clause declares evidence, never that prose is true, so a document disagreeing
  with a document is invisible to every gate. It has happened twice: a store removal left three design
  documents describing the store it removed, and a federation section claimed a default the invariant
  one page later reversed. The one kind of disagreement a gate can see is a reference that lands
  nowhere - a section or invariant that does not exist, where a bare section number is the citing
  document's own, so a reference into another document names it: `design_docs_cross_references_resolve`
  fails it.
- Does a comment state a premise more strongly than the code guarantees? The recurring shape is a
  comment that is right about the common case and silent about the path that breaks it - "taking the
  first is not a choice between candidates" was true of an observed entity and false after a merge
  that compares no workspaces. A premise worth stating is worth naming the case that ends it.

### B.1 - A checklist is not an enforcement

The list above holds exactly as long as a reviewer remembers it. That is the same weakness as a
principle whose only guard is a test nobody runs, and this project has already been bitten by it: a
Principle 16 determinism guard sat failing about one run in eight, unnoticed, because CI ran no
Rust tests. **A guarantee that nothing checks is a guarantee only on paper.**

So each principle is broken into **clauses** (one line per demand - a principle is a conjunction,
and a per-principle verdict hides the unmet demands behind the met ones), each clause carries a
declared **evidence state**, and the declaration is itself tested
(`crates/supragnosis-engine/tests/principle_coverage.rs`). There are four states and deliberately
no fifth:

| State | Meaning | Obligation |
|---|---|---|
| `Scenario` | Named tests demonstrate the clause holds | The tests must exist and run; renaming, deleting, or ignoring one reports the clause as unguarded |
| `Structural` | Violation is unrepresentable by construction (a crate graph, an exhaustive `match`) | Must state the mechanism - "structural" without one is an untested clause wearing a label |
| `Characterized` | The clause does NOT hold; named running tests pin the current behavior so that repaying it must rewrite them | The tests must exist and run, and the repayment milestone must be named - a passing characterization test is a record, not an endorsement |
| `Deferred` | The clause is **not guaranteed**: either it does not hold, or it holds only incidentally and nothing checks it | Must name the repayment milestone, so the registry and [architecture.md](architecture.md) Section 14 cannot drift apart on what is owed |

Rules this imposes:

- **A new principle cannot be added without declaring how it is checked.** The completeness test
  fails until it is - the same compile-forced enumeration Principle 14 applies to model fields,
  turned on the principles themselves.
- **Every Enforcement bullet is answered by a clause, and every clause answers a bullet.** The
  coupling above reaches the principle set and not what each principle says, so a principle could
  gain a bullet - or keep one from the start - with nothing answering it. The 2026-10 review counted
  92 bullets against 81 clauses, with whole demands unanswered. The registry now maps each bullet
  to the clauses that answer it (or a clause to the principle's headline statement), in both
  directions, and a bullet added, removed or reordered fails the build until the mapping is read
  again. Every invariant table of the design documents is held the same way: a document whose rows
  have no evidence state fails the build. The registry is the one place a rule meets its tests: a
  document does not repeat their names in a "Guarded by" list of its own, which drifts from the
  registry the first time a test is renamed, and a design step's check table lists the rules the
  step changes or puts at risk, not each rule it agrees with. Lists written before 2026-10-23 go
  when their document is next revised.
- **A checklist item migrates to a scenario test once it becomes mechanizable.** Appendix B is where
  a question lives while it is still a judgment; the registry is where it goes when it stops being
  one. Items that stay judgments (is this tool really a recurring intent?) legitimately stay here.
- **`Deferred` is a debt, not a category.** It names a milestone and is expected to move. Where no
  milestone owns it, it names the event that brings it due - "Revisit when <trigger>" - and nothing
  less: "Revisit" alone and "incremental" used to pass, and twelve clauses sat behind them with no
  point at which anything would ask again.
- **`Deferred` covers "unchecked", not only "unmet".** This wording was too narrow at first and
  three clauses had nowhere honest to sit: they hold today because no code violates them, which
  `Scenario` cannot claim (there is no test) and "does not hold" misdescribes. Filing them as
  not-guaranteed is the accurate reading and needs no fifth state - an unchecked guarantee is a
  guarantee on paper, which is the whole argument of this section. `holds()` stays false for them
  deliberately: the registry reports what is *assured*, not what happens to be true this week.

The registry deliberately does not assert a coverage ratio. Pinning a number invites editing the
number; what it enforces is that no principle is silently unaccounted for.

### B.2 - Policy is a constraint on change, so test the change

Scenario tests (`principle_scenarios.rs`) answer *does the feature work*: do X, expect Y. Necessary,
but it cannot tell "the rule held" apart from "the rule was never exercised" - a final state looks
the same either way.

Most principles here are not statements about a state, they are statements about a **difference**:
nothing may be forgotten (P3), the log may only grow (P1/P3), a generator may not commit (P7/I18), a
proposal may not move the canon before its verdict (P23), a writer may not raise its own tier (P18).
Those are only checkable across an act. So policy cases (`policy_cases.rs`) are written as:

> **given** the knowledge that already existed, **when** this act is applied, **then** the difference
> satisfies this clause.

Each case snapshots the store before and after, asserts a named clause about the delta, and on
failure prints both states - because a policy violation is legible only as a before/after, never as
a bare `assertion failed`. The recurring predicates (`changed_nothing`, `log_unchanged`,
`log_appended`, `forgot_nothing`) are reusable on purpose: a principle that cannot be phrased as a
constraint on change usually wants a scenario test instead, and noticing which one it is clarifies
what the principle actually claims.

Two-step cases are the sharpest form. "A proposal alone changes nothing; only the verdict commits"
is one act that must produce no delta followed by one that must - and the interesting assertion is
the first, which a state-only test would never think to make.

**A test reads behavior, not source.** A test that searches a file for a line of its code passes on
code that is broken and fails on code that is only rewritten: it pins the spelling, not the rule.
The viewer's script and the app's shell grew hundreds of them, and a refactor of either cost dozens
of edits to tests that had caught nothing. A test of the rule - a pure function called, a page
rendered, a request answered - is written instead. A text check stays only where the text is itself
the contract: a document's words, a stylesheet's tokens, a wire format. Existing ones are replaced
as their code is next changed, not all at once.

## Appendix C - References

- T. R. Gruber, *Toward Principles for the Design of Ontologies Used for
  Knowledge Sharing* (1995) - Principles 8-12.
- N. Guarino & C. Welty, *OntoClean* - Principle 13.
- T. Berners-Lee, *Linked Data Design Issues* (2006) - Principle 14.
- Event Sourcing / CRDT / local-first literature - Principles 1, 3, 16.
- Bitemporal data modeling (valid/transaction time); its application in agent memory is
  Zep/Graphiti (*Zep: A Temporal Knowledge Graph Architecture for Agent Memory*,
  arXiv:2501.13956) - Principle 4.
- Sleep-time compute / memory consolidation / selective forgetting research (2025-2026) - Principle 7.
- OWASP Top 10 for Agentic Applications 2026, ASI06 "Memory & Context
  Poisoning"; memory-contamination attack/defense research - Principle 18.
- Agent identity/delegation standardization: A2A (Linux Foundation), IETF drafts (AIMS, WIMSE,
  Agentic JWT), the C2PA signed-provenance model - Principle 2.
- Surveys of LLM-based knowledge-graph/ontology induction (arXiv:2510.20345, etc.) - Principle 11.
- MCP spec 2026-07-28 (Tasks extension, multi round-trip input) - Principle 21.
- Code review/PR workflow; Wikidata's statement rank + patrol model; branch-style
  knowledge stores (TerminusDB, Dolt) - Principle 23.
- The multi-host principles of Chapters 1/3/4/5 are supragnosis's own extension.
