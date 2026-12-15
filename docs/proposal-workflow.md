# supragnosis - Proposal Workflow Design

> A workflow that manages "promotion to canon" in knowledge shared across
> multiple parties (humans + agents) - the Pull Request of knowledge.
>
> - Normative basis: the concretization of [principles.md](principles.md) Principle 23 (the gate to canon).
> - Status: design note. See Section 13 for implementation milestones.
> - Core goal: **each step must not logically contradict the principles.** To that end,
>   all steps are first fixed as invariants (Section 2), and the flow is built on top of them.

---

## 1. Problem and Analogy

Observation (observe) is free (Principle 22). But if every assertion is treated with
equal weight, the graph becomes a junkyard (Principle 18). Therefore a gate is needed
between **an individual's assertion** and the **shared canon**, and the workflow of
that gate is the proposal.

Correspondence with a git PR:

| git | supragnosis | Difference |
|-----|-------------|------------|
| commit | observation | equally immutable, append-only |
| branch | a host's/workspace's local belief | arises naturally without an explicit branch |
| PR | proposal | **a gate for promotion, not for writing** |
| diff | belief diff (Section 5) | a comparison of belief change, not a line comparison |
| CI | checks (Section 6) | consistency/contradiction/impact analysis |
| merge | loading a promotion event (Section 8) | a rise in trust tier, not copying code |
| revert | demotion proposal | a new event, not a rewind (Principle 3) |

**The decisive difference**: in git there is no code on main until merge, but in
supragnosis an assertion **already exists** regardless of a proposal (at a low trust
tier). A proposal is not a gate of existence but a **gate of tier**. This difference is
the key to satisfying Principle 22 (minimal friction) and Principle 18 (contamination
defense) at the same time.

---

## 2. Invariants

Every step of the flow is forbidden to violate the invariants below. Each invariant is
a direct consequence of a principle.

| # | Invariant | Basis principle |
|---|-----------|-----------------|
| I1 | **A proposal is also knowledge.** The creation/update/review/verdict of a proposal are all loaded as observation events. There is no separate side store. | 1, 3 |
| I2 | **State is a fold.** A proposal's current state is a deterministic function that folds the event stream belonging to that proposal in HLC order. Storing the state separately is a violation. The events that belong to a proposal are those filed in its own workspace: a verdict filed in another workspace belongs to no proposal and decides nothing, and an all-workspaces read is the union of each workspace's fold, never a fold across them. *(Revised by design-system.md step 51a: a verdict cast from the all-workspaces view was filed in the node default and decided there, so one proposal read Open in its workspace and Merged in the view.)* | 16 |
| I3 | **Concurrent verdicts converge and are monotonic.** The conclusion is a function of the verdict set (it does not depend on HLC arrival order): if even one valid merge exists the conclusion is Merged, and reject becomes the conclusion only when none exists. Merged is an absorbing state: once a valid merge is among the verdicts, no further verdict overturns it, and its validity is final at causal stability (I16). A conflicting verdict decides nothing and stays in the log - equivalent to a comment (7.1). Every node reaches the same conclusion. | 16 |
| I4 | **No wall clock.** The mere passage of time causes no state transition. Expiry/auto-merge must be expressed as an explicit event (loaded by a policy executor). | 16, 18 |
| I5 | **Rejection is not negation.** Rejecting a proposal means "not promoting", not "the assertion is false". A rejected assertion continues to exist at its original tier. | 5 |
| I6 | **Merge is additive.** A merge does not copy/modify the assertion; it only appends a promotion event. Cancellation, too, is done via a new demotion event (no rewind). | 3 |
| I7 | **The base is fixed.** A proposal records the canon frontier (version vector) at the time it opens, and the diff and checks are computed against that base. If the base moves (touched set changes), the proposal becomes stale and cannot be merged without re-checking. | 16, 9 |
| I8 | **Checks are pure functions.** Check result = f(proposal, base frontier). Given the same input, the same result on any node - always reproducible by re-running. | 16, 19 |
| I9 | **No self-approval.** The authority principal of a verdict (the principal of the delegation chain) must differ from the authority principal of the proposal. For an agent to approve, on behalf of its delegator, a proposal that same delegator authored is self-approval. The principal comparison is based on **canonical identity** (resolved entity id or signing key), and a verdict between unresolved principals is treated as suspected self-approval and forces human review. **Exception: claim-demotion/recall permit self-approval** - demoting what you yourself introduced is low-risk thanks to Principle 3 (on par with reverting your own commit) and is consistent with the fast-path (Section 9). **However, a recall's verdict cannot be delegated** (I17) - self-approval is a matter of the principal acting directly, and does not hold for a proxied verdict cast by an agent. | 2, 15, 18, 23 |
| I17 | **A recall verdict is a human's direct act.** A recall's verdict cannot become valid through proxied loading via a delegation chain - it is valid only through a human principal's own signed act (federation.md F20 strength (ii)); an elicitation response qualifies only when it carries that signature, because the channel alone cannot prove who answered (Principle 18). The fold inspects the verdict's provenance and invalidates (demotes to comment) a proxied recall verdict. This blocks the path where a contaminated agent opens a recall via an `on_behalf_of` chain and immediately self-approves it by proxy, mass-withdrawing a derivation tree without human eyes - the clause that keeps Section 9's "recall is always human review" from being vacuous even in the face of delegation. claim-demotion is not subject to this constraint because its blast radius is at the granularity of an assertion bundle (the fast-path is preserved). A workspace rename's merge is the person's direct act in the same way: it counts only when cast at the console by the Rename act, and the agent surface neither opens nor merges one ([workspace-rename.md](workspace-rename.md) D1). The console marker proves the path, not a person - any process of the OS user that reaches the console's socket can cast it, the limit HumanConfirmed has (federation.md F20 strength (i), resolution.md R8). | 18, 19, 23 |
| I10 | **Loading is not gated.** No part of the proposal procedure blocks or delays observe. | 22 |
| I11 | **HLC causal propagation.** On the creation/ingest/sync of an observation, the HLC is updated causally. The fold's prefix-based determination (referential integrity, "first valid verdict") depends on this property; without it, multi-node convergence does not hold. | 16 |
| I12 | **Verdicts are bound to base.** A verdict references the base frontier it reviewed. A verdict inconsistent with the current base is invalidated and demoted to a comment, and revise (re-pinning the base) automatically invalidates prior verdicts that are **not yet finalized (merge/quorum met)** (resetting the quorum count). An approval of a stale diff does not leak into a merge. However, a revise that arrives after a valid merge has already been finalized cannot move the base and is demoted to a comment - finality beats revise (the monotonicity of I16). | 9, 16 |
| I13 | **The fold recomputes blocking checks.** Whether the blocking gate for merge validity passes is recomputed by the fold rather than trusting the `check_reported` event (I8 guarantees reproducibility). `check_reported` is merely a UX cache/advisory; a forged "pass" cannot promote contamination. | 18, 19 |
| I14 | **Merge effects are idempotent.** Duplicate loading of the same effect is harmless, and entity-merge canonicalizes by canonical id order so concurrent duplicate proposals do not diverge. | 3 |
| I15 | **The fold re-validates the routing conditions of an automatic verdict.** A policy executor's (automatic) verdict is valid only when the fold recomputes its routing premises (zero new contradictions, impact radius at or below the threshold) at the merge-time state and they pass - even if a contaminated/buggy executor auto-merges a high-impact proposal, the fold invalidates it. This does not apply to human verdicts. | 16, 18, 19 |
| I16 | **Finality is monotonic in the verdicts, and reached at causal stability.** Merged is the absorbing element of the decision rule: once a valid merge is among the verdicts, no further verdict, reject or revise can cancel it (I3, I12). Whether a verdict is valid (7.1) is read off the log before it, so an event authored concurrently - without seeing the verdict (I11) - can still revise that until the verdict is causally stable (federation.md 7a, F16); from then on, no event's arrival can cancel the promotion. A reject conclusion is a provisional state meaning "absence of a valid merge" (a late-arriving valid merge is promoted to Merged), and a reversal of a promotion is always expressed as a new proposal (claim-demotion, etc.). Since derived knowledge accumulates only on top of Merged, making Merged the absorbing state is the only arrangement that prevents retroactive invalidation (a reject-absorbing choice would make Merged provisional and tear derivations down again). *(Revised by design-system.md step 51a: one exception, once. A proposal an earlier build took although it named something outside its own workspace - a merge across workspaces, a gate act on another workspace's observation, a split filed away from its merge - reads Blocked from then on, since referential integrity now reads the proposal's own workspace (Section 6). The author's store held none.)* *(Revised by design-system.md step 56: a second exception, once. A merge of a `tbox_change` or a `recall`, kinds with no commit effect, is not valid (7.1 (f)), so a proposal an earlier build merged that way reads open, or rejected if a reject was cast, from then on. It had changed nothing. The author's store held none.)* | 16, 3 |
| I18 | **Consolidation generates, never commits.** A consolidation/curation pass (Principle 7) may only emit read-only curation signals and candidate proposals; it never loads a `verdict_cast` or a merge effect directly. The sole commit path to canon is the proposal verdict (I1/I3/I6), so "generate != commit" is mechanical rather than a discipline. A human-facing curation console (the viewer, or an agent via elicitation) casts its accept as a `verdict_cast` observation - it does not write the projection/log - and a recall acceptance stays a human's direct act (I17). | 7, 19, 23 |

---

## 3. Domain Model

### 3.1 Canon

Canon = the workspace's "shared belief view". A kind of materialized projection, it is
the current belief computed **only from assertions whose trust tier is at or above a
threshold**.

The all-workspaces view is not a canon. It is the union of the workspaces' canons, each computed
from its own workspace alone, so nothing is decided in it that no workspace decided. *(Added by
design-system.md step 51a.)*

- Canon is not a stored artifact but a view (Principle 1). Changing the tier threshold
  over the same log computes a different canon.
- Each workspace has a canon policy (tier threshold, verdict authority, auto-merge
  rules), and this policy itself is versioned knowledge (Section 10).

### 3.2 Proposal

An entity added to the core ontology (the meta level of Principle 10).

| Field | Description |
|-------|-------------|
| `id` | Stable identifier (`supragnosis://proposal/{id}`) |
| `kind` | Proposal kind (3.3) |
| `payload` | List of references to target assertions/entities/types (based on observation ids) |
| `target` | Target workspace (canon) and requested tier |
| `rationale` | Proposal rationale (natural language) |
| `base` | Canon frontier at the time it opens (version vector) - the reference point of I7 |
| `proposer` | Provenance including the delegation chain (Principle 2) |

### 3.3 Proposal Kinds (six intents, seven kinds)

Per Principle 23, the following six intents are reflected into canon **only through a
proposal**, as seven kinds - merge and split are the two directions of one intent.

1. **claim-promotion** - promotion of the trust tier of an assertion bundle (the most common case)
2. **claim-demotion** - tier demotion (a de facto revert, including contamination response)
3. **entity-merge / entity-split** - finalizing/canceling an identity resolution (the "human confirmation" path of Principle 15; the split is [unmerge.md](unmerge.md))
4. **tbox-change** - adding/revising a type/relation in the canon T-Box (the "explicit promotion" of Principle 11)
5. **recall** - bulk retraction of the derivation tree from a contamination source (the sanitization of Principle 18)
6. **workspace-rename** - a "renamed to" marker on a workspace, filed in it with `into` naming the new name, and lifted by the same act with `into` naming itself ([workspace-rename.md](workspace-rename.md) D1). One console act opens and decides it, after copying the workspace's records into the new name; it changes no entity's identity

Each kind shares the same state machine and differs only in its check suite (Section 6).

Consolidation (Principle 7) is **not a kind of its own** but a **source** that emits proposals of these
kinds: a duplicate -> entity-merge, stale/low-value knowledge -> claim-demotion, an induced type ->
tbox-change, a contamination source -> recall. It generates candidates, never commits (I18). See
Section 14.

### 3.4 Events (all are observations - I1)

| Event | Meaning |
|-------|---------|
| `proposal_opened` | Proposal creation (pins the base frontier) |
| `proposal_revised` | Modifying payload/rationale (re-pins base) |
| `check_reported` | Recording a check result (a derived observation, reproducible - I8) |
| `review_commented` | Review comment (not a verdict) |
| `verdict_cast` | Verdict: `merge` / `reject` (the deciding event - I3) |
| `proposal_withdrawn` | Withdrawal by the proposer |
| merge effects | `tier_promoted` / `entities_merged` / `type_defined` / `claims_retracted`, etc. - loaded as the consequence of a verdict(merge) |

Because every event is an observation, proposals federate straight over the sync layer
(Principle 16), and reviewing on any node converges. There is no separate replication
protocol for the proposal system.

---

## 4. State Machine

State is not stored; it is computed by an event fold (I2).

```mermaid
stateDiagram-v2
    [*] --> Draft: authored locally
    Draft --> Open: proposal_opened
    Open --> Open: revise / comment / check
    Open --> Stale: base movement detected (touched set)
    Stale --> Open: proposal_revised (re-pin base + re-check)
    Open --> Merged: valid merge exists
    Open --> Rejected: no valid merge (provisional)
    Rejected --> Merged: late valid merge (I16 monotonic)
    Open --> Blocked: merge whose blocking check fails
    Blocked --> Merged: the check passes (I16 monotonic)
    Blocked --> Rejected: a valid reject
    Draft --> [*]: discard (unpublished)
    Open --> Withdrawn: proposal_withdrawn
    Stale --> Withdrawn: proposal_withdrawn
    Rejected --> Withdrawn: proposal_withdrawn
    Merged --> [*]: absorbing (final)
    Withdrawn --> [*]
```

Note - Rejected is not an absorbing state: a reject conclusion is a provisional state
meaning "there is not yet a valid merge", and a late-arriving valid merge raises the
conclusion to Merged (the monotonic promotion of I16). Since a wall clock cannot close
this provisional conclusion (I4), the only means of permanent finality is the proposer's
withdrawal (proposal_withdrawn). Conversely, Merged is an absorbing state, so no event
can undo the promotion - a reversal is expressed only as a new demotion proposal
(I6, I16).

Transition rules:

| Transition | Condition | Note |
|------------|-----------|------|
| Draft -> Open | the proposer publishes | pin the base frontier (I7) |
| Open -> Stale | a new observation reaches the touched set | the fold detects it - no transition event needed (see note below) |
| Stale -> Open | re-pin base via revise | check re-run + invalidation of prior verdicts (quorum reset) required (I7, I8, I12) |
| Open -> Merged | at least one valid merge exists (blocking passed, authority valid I9). Merged is an absorbing state (I16) | load merge effect events (I6) |
| Open -> Rejected | no valid merge exists (provisional conclusion) | assertions keep their original tier (I5) |
| Rejected -> Merged | a late-arriving valid merge | monotonic promotion - reject is provisional, not final (I16) |
| After Merged | a reversal via a **new proposal** (demotion) | promotion is immutable (I6, I16) |
| Permanent finality of Rejected | only proposal_withdrawn closes the provisional conclusion | cannot be closed by a wall clock (I4) |
| Open -> Blocked | a merge verdict exists and a blocking check fails | the verdict stays in the log; it is not a valid merge (7.1 (b)) |
| Blocked -> Rejected | a valid reject | provisional while the merge verdict stands: once the check passes it is Merged (I16). A withdrawal does not close a blocked merge (Section 4 [impl]) |

Note - the logical status of Stale: Stale is not a state made by an event but
**a computed result of the fold** ("is there an observation in the touched set after this
proposal's base" is decidable from the log alone). So neither a wall clock nor the
judgment of a separate watchdog process is needed - any node computes the same answer
(compliant with I2, I4).

Definition of the touched set: the assertions referenced by the payload + assertions
sharing a (subject, predicate) with those assertions + for entity-merge, the alias space
of the entity in question. It is defined deliberately narrowly - if it reacted to changes
across the whole canon, no proposal could ever merge in an active workspace (livelock
prevention).

However, the freshness of the impact radius (diff item 4) is guarded separately: if a
new derivation reaches the `derived_from` subtree of the payload after the base, then
instead of widening the touched set to make it stale, **only the impact analysis is
recomputed at merge time** - this blocks auto-merge misrouting (Section 9) caused by
underestimation while not inducing livelock.

[impl] Status (M3.5 as shipped): the fold computes open / merged / blocked / withdrawn /
rejected; a reject on a blocked merge reads rejected, and a withdrawal on one still reads blocked.
`review` refuses a reject or a withdrawal on a merged or withdrawn proposal, saying why, since it
would change nothing (P21, P24), and refuses a withdrawal on a blocked one: the merge commits once
its check passes, so a withdrawal could not close it, and a reject is the way to set it aside.
So a withdrawal is final on this node. *(Revised 2026-12-15, audit bundle A: a withdrawal on a
blocked merge was taken before, and did nothing.)* A withdrawal that arrives replicated over a
blocked merge still reads blocked, then merged once the check passes; the stable rule reads
blocked over the prefix before the withdrawal's HLC, and it is owed. Revisit when sync is in use.
The base-frontier machinery of this section is NOT in it: a proposal does not pin its base at
open (I7), Stale is never computed, and a verdict is not bound to a base
(I12). Of 7.1's validity conditions the fold checks only (b) - the blocking gate,
recomputed per I13 - so a merge verdict cast after a withdrawal still folds to merged:
the diagram above has no such edge, and while the absorbing rule of I16 decides the
genuinely concurrent case in merge's favor, the sequential case should be invalid under
(d) and is not yet in the fold. The write path holds (d) for a withdrawal on its own
node: `review` refuses a merge on a proposal the fold reads as withdrawn, on every
surface, before it writes anything, and still takes a late merge on a rejected one (I16).
A merge verdict that arrives replicated never passes through `review`, so the fold rule
stays owed. The debt is recorded in architecture.md Section 14 and the coverage
registry, owed to M4 Phase 5 together with the quorum/revise rules of Section 13.
I17's fold half IS in: a merge verdict on a `recall` counts only when it carries the
engine-stamped console marker (resolution.md Section 6) and is otherwise demoted to a comment,
whichever path it arrived by; the agent surface refuses to cast one. Until recall has its commit
effect, 7.1 (f) demotes every recall merge before this rule is read (design-system.md step 56).
The principal-signed act that replaces marker trust (federation.md F20) is the Phase 5 half.

---

## 5. Belief Diff

The heart of reviewability. It corresponds to the diff of a git PR, and is **a capability
that deterministic projection (Principle 16) gives for free**:

```
diff = the difference between materialize(canon, base) and materialize(canon, base + merge effects)
```

Since both materializations are pure functions, the diff is a pure function too (I8). The
computation is confined to the **touched set + impact radius slice** rather than the whole
canon - preserving determinism while lowering the cost from O(canon) to O(impact scope).
Components:

1. **Assertions being promoted** - what newly enters canon.
2. **Beliefs being overturned** - the point where the current belief changes under the
   resolution policy (e.g., an existing canon assertion is superseded).
3. **Contradictions newly created/resolved** - per Principle 6, contradictions do not
   block a merge but must be shown to the reviewer.
4. **Affected derived knowledge** - the list of knowledge that depends on this belief,
   descending along the `derived_from` lineage (impact radius = an input to review
   intensity, Section 9).
5. **Resolution changes** - for an entity-merge proposal, which references get rewired.

- [impl] For the gate kinds, item 1 is `reach`: for each target whose tier changes, what the
  observation said, the tier it moves from and to, the entities it asserts with each one's ring
  (the tier of its best support) before and after, and the relations and type definitions it
  states - the bundle a claim promotion moves together (Section 3, kind 1). For a demotion it lists
  what leaves. The console's settle reads the same diff and the checks before it casts
  (`/api/resolve/preview`, design-system.md Section 29.2), so a person sees a source's whole reach
  before confirming one value from it. Item 4 is owed for every kind.

---

## 6. Checks

Checks are pure functions (I8) and fall into two classes. **The criterion distinguishing
blocking from informative comes from the principles**: a contradiction of schema/structure
is a bug in the system so it is blocked (Principle 9), while a contradiction between
assertions is a property of the world so it is only shown (Principle 6).

| Check | Class | Content |
|-------|-------|---------|
| T-Box consistency | **blocking** | cyclic subtype, domain/range conflicts, rigidity violation candidates (Principles 9, 13) |
| provenance completeness | **blocking** | missing delegation chain/signature/lineage (Principles 2, 18) |
| referential integrity | **blocking** | does the observation or entity referenced by the payload exist in the proposal's own workspace of the local log, whatever scope reads the proposal (if sync is incomplete, merge is impossible - you cannot promote what is not there). *(Revised by design-system.md step 51a: an entity merge's check read every workspace under the all-workspaces view, so a merge across two passed there and failed in its own workspace; a gate act's read every workspace in every scope.)* |
| authority check | **blocking** | proposer/reviewer authority for the proposal kind, whether it is self-approval (I9) |
| contradiction analysis | informative | diff item 3 - the list of new contradictions and the provenance of the opposing assertions |
| impact analysis | informative | diff item 4 - derivation tree size, citation frequency within canon |
| trust profile | informative | current tier/source distribution of the payload assertions (e.g., proportion of unverified external sources) |

Special rule for recall proposals: recall adds **lineage completeness** to the blocking
checks - the derivation tree reachable from the named source must match the payload (if a
derivation is missed, the sanitization is incomplete).

**Check results are a cache (I13).** The `check_reported` event is only a record for
UX/reproduction convenience, and whether the blocking gate for merge validity passes is
recomputed by the fold at that HLC prefix. A forged "pass" event cannot promote
contamination into canon.

**Monotonicity note (consistency with I16).** This note covers condition (b) of 7.1, the one whose
input the base fixes. The fold's blocking recomputation uses the
fixed base frontier (I7) as input - check result = f(proposal, base) (I8). Even if a
late-arriving early-HLC event slips into the prefix, the check input (the fixed base) does
not change, so the verdict "a valid merge exists" does not flip pass -> fail after the
fact. That is, the monotonicity of I16 runs all the way through the blocking checks.
I13's "prefix recomputation" means the fold computes directly, distrusting
`check_reported`; it does not mean re-folding the base anew according to arrival order.
(This property is continuously verified by a property test - see the open decisions in
Section 13.)

[impl] The shipped checks deliver this monotonicity without the base machinery (which does
not exist yet - the Section 4 [impl] note): each implemented predicate is monotone in the
growing log itself. Referential integrity can only flip blocked (or rejected, after a merge verdict
the check held back) -> merged, because
observations and asserted entities never leave the log, and the axis-collision check is a
function of the proposal alone (Section 13, M3.5b [impl]). A future check that is NOT
monotone in the growing log - impact radius is the standing example - cannot ship this way
and must wait for the fixed base of I7.

---

## 7. Verdicts and Concurrency

This is the most logically dangerous point. In a distributed environment, two reviewers
can cast opposing verdicts without knowing about each other.

### 7.1 Decision Rule (the concretization of I3/I16)

- verdict_cast is an observation event and carries an HLC.
- The fold's conclusion is a function of the verdict **set** (it does not depend on HLC
  arrival order):
  - If even one valid merge exists, the conclusion is **Merged**.
  - If no valid merge exists and a valid reject exists, the conclusion is **Rejected**
    (provisional - if a valid merge arrives late, it is promoted to Merged, I16).
- The definition of "valid" is unchanged: (a) passes the authority check (not
  self-approval, I9), (b) the fold recomputes the blocking checks and they pass (I13),
  (c) the base the verdict referenced matches the current base (I12), (d) the proposal was
  in the Open state, (e) if the verdict-casting party is automatic, the fold recomputes the
  routing premises and they pass (I15), (f) the proposal's kind has its commit effect, and once
  it has, the merge carries the engine's stamp that it was cast with it. (f) is the one the fold
  enforces for every merge (design-system.md step 56): a merge of a kind with no effect yet - a
  `tbox_change` or a `recall` - is demoted to a comment, since it has no diff and a merge without
  a diff is a merge without review (Principle 23). The stamp is built with each effect, so a merge
  cast before a kind had its effect never fires. (d) decides which verdicts can make a proposal Merged: a
  merge cast after it merged changes no state, and counts only toward a gate grant's ceiling
  (resolution.md Section 6) - confirming a merged promotion more strongly is not a second
  decision. (b) reads the fixed base (Section 6's monotonicity note);
  (c)-(e) read the log before the verdict, which a concurrent earlier-HLC event can still change,
  so a verdict's validity is final at causal stability (I16, federation.md 7a). A
  `workspace_rename`'s merge also reads three conditions at that prefix, beside (c)-(e): every row
  of the workspace in the prefix but proposal events has its re-keyed copy in the new name, a copy
  found anywhere in the log, since a copy keeps its source's HLC; the workspace holds
  no open proposal but this one, and no decided `entity_merge` or `entity_split`; and neither it nor
  the new name carries a marker, and it is no marker's target. Its blocking checks read the payload
  alone, so no later row turns a decided rename Blocked. An undo, `into` naming the workspace
  itself, reads none of the three ([workspace-rename.md](workspace-rename.md) D1). On one node the
  rename stays final because no local path adds an earlier-HLC row to a name a decided rename
  renamed, while its marker stands or after an undo: the re-key, the migration and the act refuse
  one (D5). The rename is
  the first kind to carry (f)'s stamp: the Rename act writes `"effect": "workspace_rename"` into its
  merge, and any other merge of the kind is a comment.
- The decision rule is a join over the chain pending <= reject <= merge. Since the join is
  associative/commutative/idempotent and merge is the absorbing element (top), the
  conclusion is independent of arrival order (convergence), and among the verdicts it is
  fixed from the moment a valid merge is in the log (monotonicity): no straggler verdict can
  undo it, so the join itself needs no watermark. What does need one is validity - (c)-(e)
  above read the log before the verdict - and that settles at causal stability, a watermark
  computed from the log's own streams (federation.md 7a), which answers "from when may I trust
  this conclusion and accumulate derivations on it". Neither drags in a wall clock, so both
  are consistent with I4.
- If there are multiple valid merges, the representative verdict - the one whose HLC orders
  the proposal's effect among others on the same target (resolution.md Section 5) - is
  canonicalized to the **minimum HLC** (I14). What the effect grants does not depend on which
  verdict represents: a gate grant's ceiling is the highest any of the merge verdicts carries
  (resolution.md Section 6), so a further merge can raise it and never lower it - monotonic in
  the verdicts, as the decision rule is (I16).
- A conflicting reject or revise that arrives after Merged cannot change the conclusion and
  is demoted to a record equivalent to `review_commented` (information is preserved -
  Principle 3).
  [impl] "Equivalent" is in effect, not in label: the fold keeps the losing verdict in the
  proposal view's verdict count, and what it does not do is decide (guarded by
  `i16_merge_absorbs_over_conflicting_reject_in_any_order`, which pins both).

Example 1 (convergence): on node A, Alice casts merge (HLC=t1); on node B, which was
offline, Bob casts reject (HLC=t2, t1 < t2). After sync, since a valid merge exists in the
set, the fold on every node converges to Merged, and Bob's reject remains as a comment.

Example 2 (the point of monotonicity): node A computes merge (HLC=t2) as the conclusion,
promotes to canon, and begins accumulating derivations on top of it. After the partition
heals, Bob's reject (HLC=t1, t1 < t2) arrives belatedly. Since a valid merge exists in the
set, the conclusion **stays Merged** - even an earlier-HLC reject cannot cancel the
promotion (I16). The already-promoted canon and the derivations on top of it are not
retroactively invalidated. If Bob genuinely wants a reversal, they open a new **demotion
proposal** (claim-demotion) - the immutability of finality (I6, I16) and convergence (I3)
are upheld at once.

### 7.2 Atomicity of Merge Effects

verdict(merge) and the merge effect events (tier_promoted, etc.) are separate observations,
but since **the fold derives the merge effect from the verdict**, there is no atomicity
problem: the force of the promotion comes from the fact that "verdict_cast(merge) is the
conclusion", and the effect events are records for the convenience of materializing that
consequence. A node where the effect events have not yet synced still computes the same
canon as long as it has the verdict (I2).

### 7.3 Quorum Policy

The default policy is "a single valid merge" (7.1 above). A workspace policy (Section 10)
can require an N-person quorum. The condition for the conclusion to become Merged is then
defined not as the final state of a sequential fold but as a **set-existential**: "is there
a prefix in which N valid merges **against the current base** hold without a reset, for
some base B." Once this prefix holds, Merged is an absorbing state (I16), so a
later-arriving early-HLC revise cannot roll back the count. Only until finalization (before
the prefix holds) can a revise move the base and reset the count (I12) - an approval of a
stale diff does not leak into a merge.

Caution: if "the first moment N is reached" is mis-implemented as a sequential final state,
a late-arriving early-HLC revise could reset the count and retroactively cancel an
already-finalized Merged (a monotonicity violation). It must be implemented as a set
function, "the existence of a prefix without a reset" (see the open decisions in
Section 13). A reject-direction quorum is defined symmetrically but is provisional - a late
merge quorum being met raises the conclusion to Merged. Either way, the decision rule is a
function of the log set alone (I2).

---

## 8. Semantics of Merge, Reject, and Withdraw

- **Merge** = appending a promotion event (I6). The assertion itself is unchanged - only
  tier metadata is added so that it crosses the threshold of the canon view. A reviewer's
  verdict is itself also a high-trust attestation (the "human confirmation" promotion path
  of Principle 18).
- **Reject** = a record of the decision not to promote (I5). The assertion continues to
  exist at its original tier. If a reviewer believes "this assertion is wrong", they should
  not stop at rejecting but should **load a counter-assertion** - negation is expressed as
  an explicit assertion (Principle 5). The rejection rationale is kept in the rationale so
  it can be referenced on resubmission of the same proposal.
- **Withdraw** = termination by the proposer. Since it is not a verdict, it has no effect on
  any tier. It is also the only means to permanently close a provisional conclusion
  (Rejected) (it cannot be closed by a wall clock, I4).
  [impl] "By the proposer" is not enforced: the fold takes a withdrawal from anyone, as it
  takes a merge from anyone, because telling the proposer's principal from another's is the
  principal comparison of I9, which waits for principal identity (M4 Phase 5). In a solo
  deployment there is one principal, so every withdrawal is the proposer's. The coverage
  registry carries it under I9 as owed. *(Added 2026-10-22, from the audit of that day: the
  rule was stated here and tracked nowhere.)* Since `review` refuses a merge on a withdrawn
  proposal (Section 4 [impl]), a withdrawal by someone other than the proposer also blocks a
  merge on this node's write path; the solo assumption carries that until I9. The agent surface
  refuses to withdraw a proposal whose opening carries the console's mark, since the person opened
  it, so an agent cannot close the person's identity act for good (Section 10 [impl]). The console
  has no Withdraw yet: Reject is the person's close, and it is provisional, so a claim_promotion or
  claim_demotion the person opened and rejected can still be merged later by an agent. A Withdraw
  in Review for a person-opened item is owed. Revisit when the Rename dialog (rename step 3) adds
  Review acts. *(Added 2026-12-15, audit bundle A.)*
- **Reversal** = undoing a promotion is always a new proposal (demotion). **Merged is an
  absorbing state and thus immutable** (I16). But Rejected is provisional, so a
  late-arriving valid merge raises the conclusion to Merged even without a new proposal -
  since derivations accumulate only on top of Merged, a transition in this direction causes
  no retroactive invalidation (it merely creates a promotion that was not there before).

---

## 9. Review Economics

Human attention is the bottleneck. Principle: **most automatically, only a few to humans.**

Routing of review intensity (adjustable by canon policy):

| Condition | Path |
|-----------|------|
| zero new contradictions + small impact radius + sufficient proposer tier | **auto-merge allowed** - the policy executor loads the verdict (I4: an explicit event by the executor, not the passage of time). The routing premise is re-validated by the fold (I15) |
| a new contradiction exists | human review required (the mediation point of Principle 6) |
| large impact radius (many derivations / core of canon) | human review required, consider raising the quorum |
| tbox-change, recall | always human review (structural change and sanitization are not automated) |
| entity-merge, entity-split | only the top band of resolution confidence is automatic, the rest to humans (the conservatism of Principle 15). The executor is owed; until I9 is built every one is the person's act, and the agent surface refuses its merge (Section 10 [impl]) |
| workspace-rename | the person's console act, which opens and decides it at once; no surface but the Rename act merges one ([workspace-rename.md](workspace-rename.md) D1) |

Operating principles:

- **Auto-merge is also a verdict**: the policy executor (daemon/agent) loads the verdict
  with its own delegation chain. There is always an answer to "who merged this" later
  (Principle 2). However, the routing premises of an automatic verdict (zero new
  contradictions, impact radius at or below the threshold) are **re-validated by the fold as
  validity conditions** (I15) rather than being left to the executor's discipline - even if
  a contaminated/buggy executor auto-merges a high-impact proposal, no conclusion stands.
- **The review queue is curation UX**: per Principle 22, the review backlog is not a
  separate task but is naturally exposed in query results and introspection ("among the
  grounds for this answer, there are 2 proposals awaiting your confirmation").
- **Agent pre-review**: an LLM agent can do a first-pass review that summarizes the
  informative check results and flags the points at issue. But the agent's review is a
  comment, not a verdict - the verdict authority for the top canon tier rests with a human
  principal (Principle 19: the LLM is not a judge).
- **Demotion/recall fast-path**: demotion of something already in canon (claim-demotion) and
  contamination recall have a lower threshold than promotion (quorum 1, a high-trust reviewer
  immediately). This is because an asymmetry of fast promotion and slow correction creates a
  contamination exposure window, and since information is preserved (Principle 3) the cost of
  a hasty demotion is low. The blocking of recall (lineage completeness) is retained. For
  demotion/recall only, **self-approval is permitted** (the I9 exception) - waiting for
  someone else's approval to immediately demote contamination you introduced would instead
  widen the exposure window. However, a recall's verdict must be **a human's direct act**
  (I17) - permitting self-approval does not mean permitting a proxied verdict cast by an
  agent.
- **The contamination trade-off of merge absorption**: the decision rule of 7.1 (a valid
  merge wins and absorbs) slightly widens the contamination exposure window - if during a
  partition a contaminated assertion is merged while a legitimate reject also existed, the
  merge wins. This is not a new defense mechanism but a scenario already designed to be
  absorbed by the demotion fast-path above. The rationale is two-fold:
  (1) **cost structure** - a merge is merely the addition of tier metadata and can be cheaply
  undone by a demotion, so the fast-path's justifying logic, "thanks to Principle 3 the cost
  of a hasty demotion is low", applies equally to merge. Finalizing optimistically and going
  through a new proposal for correction is right by the cost structure. (2) **the goal forces
  it** - since derivations accumulate only on top of Merged, to prevent retroactive
  invalidation Merged must be the absorbing state. The seemingly conservative
  reject-absorbing choice would instead make Merged provisional and tear derivations down
  again, so it does not solve this problem - the choice of absorbing state is effectively
  forced to be merge. The residual risk (a single valid reviewer principal creating a
  promotion that persists until detection) is blocked in the automatic-verdict case because
  the fold re-validates the routing premises (zero new contradictions, low impact) (I15), and
  the real exposure surface narrows to human merges.

---

## 10. Governance

- **Policy is also knowledge**: a workspace's canon policy (tier threshold, verdict
  authority, quorum, auto-merge rules) is stored as that workspace's knowledge, and changing
  the policy itself requires a proposal on par with a tbox-change (self-referential but not
  circular - the bootstrap policy comes from the node's config file).
- **Verdict authority**: the principal (a human) designated by the policy, or a delegated
  high-trust host. Even when a verdict is cast through a delegation chain, the responsible
  party is the principal of the chain (Principle 2).
- **No self-approval (I9)**: if the principals of the proposer and approver are the same,
  merge is impossible. Principal identity is based on **canonical identity** (resolved
  principal entity id or signing key), and the identity anchor is bootstrapped from the node
  config (blocking a resolution cycle). A verdict between unresolved principals is treated as
  suspected self-approval and forces human review. **Exception (demotion/recall)**:
  claim-demotion and recall permit self-approval (I9) - immediate correction of contamination
  you introduced is low-risk and consistent with the fast-path (Section 9). Only recall must
  be a human principal's direct verdict rather than a proxy via a delegation chain (I17).
  The special case of a single-person (solo) workspace: the policy permits self-approval, but
  that promotion carries a "self-attested" mark so it is distinguished in trust evaluation
  when synced to another canon (Principle 18) - it removes the friction of working alone
  while preserving trust when federating.
  *[impl]* The principal comparison is not built (Section 8 [impl], M4 Phase 5), and agents
  act on behalf of the one person the console is, so I9 as written would refuse nothing
  today. A narrower rule holds until it is built: `review` refuses a merge on an
  `entity_merge` or `entity_split` from the agent surface, before it writes anything, and
  says the merge is the person's act on the app's Review page; a comment, a reject or a
  withdrawal is still taken there, and the console merges as before. It guards this node's
  write path only: the fold still counts such a merge that arrives replicated, and the merges
  agents committed before the rule stay merged. Revisit the fold-side rule when an agent merge
  lands that the person did not want, or before a second person or node shares a workspace.
  An agent's merge on a `claim_promotion` (capped at host_signed, resolution.md Section 6) or
  a `claim_demotion` still commits.

---

## 11. MCP Surface Extension

Per Principle 21 (a narrow surface), only 4 intent-level tools are added.

| Tool | Role |
|------|------|
| `propose` | Create a proposal (kind, payload, target, rationale) |
| `list_proposals` | Filter by state/workspace/awaiting-my-review |
| `get_proposal` | Proposal + belief diff + check results (if diff computation takes long, returns a task handle - MCP Tasks) |
| `review` | Comment or verdict. A verdict requiring human confirmation is delegated via elicitation / multi round-trip |

Resources: `supragnosis://proposal/{id}`, `supragnosis://workspace/{ws}/canon-policy`.

Prompts: `review-proposal {id}` - a guide prompt that fills in the diff and check results
to elicit the agent's first-pass review (Section 9).

---

## 12. Principle Alignment Matrix

A summary of how each step aligns with the principles (for review):

| Step | Principle to uphold | This design's mechanism |
|------|---------------------|-------------------------|
| loading | 22 (minimal friction) | proposals are independent of loading (I10) - only promotion is gated |
| proposal creation | 1, 3 (assertion/immutable) | proposal = observation event (I1) |
| checks | 9 vs 6 (schema contradiction is a bug, assertion contradiction is a signal) | blocking / informative dichotomy (Section 6) |
| diff | 16 (deterministic projection) | the difference of two materializations = a pure function (I8) |
| stale | 16, I4 (no wall clock) | Stale is not an event but a computed result of the fold (Section 4 note) |
| verdict | 16 (convergence + monotonic) | valid-merge-absorbing decision rule (a function of the set) + Merged absorbing + a reversal is a new proposal (Section 7, I16) |
| merge | 3 (additive only) | append a promotion event, assertion immutable (I6) |
| reject | 5 (OWA) | reject != negation, negation via an explicit assertion (Section 8) |
| automation | 2, 18, 19 (responsibility, contamination defense, the LLM is not a judge) | auto-merge is also a verdict with a delegation chain, the routing premise is re-validated by the fold (I15), the agent goes only as far as a comment (Section 9) |
| governance | 18 (explicit promotion) | policy is also knowledge, no self-approval + solo special case (Section 10) |

The 10 kinds of edge cases deliberately resolved:

1. **Concurrent opposing verdicts** -> valid-merge-absorbing decision rule (a function of the set) + a reversal is a new proposal (7.1).
2. **Nondeterminism of time-based auto-merge** -> expiry/automation only via explicit events (I4).
3. **Infinite stale loop in an active canon** -> define the touched set narrowly (Section 4).
4. **Approval of a stale diff** -> bind the verdict to the base and revise resets the verdict (I12).
5. **Forgery of check results** -> blocking is recomputed by the fold, check_reported is a cache (I13).
6. **Concurrent duplicate merges** -> merge effects idempotent + entity-merge canonicalization (I14).
7. **Auto-merge due to impact underestimation** -> recompute the impact radius at merge time (Sections 4, 9).
8. **High-impact auto-merge by a contaminated/buggy executor** -> the fold re-validates the routing premise of an automatic verdict (I15).
9. **Retroactive reversal by a late early-HLC verdict** -> Merged absorbs among the verdicts, and a verdict's validity is final at causal stability (I16, 7.1).
10. **Proxied recall self-approval by a contaminated agent** -> a recall verdict cannot be delegated, only a human principal's direct act is valid (I17).

---

## 13. Milestones and Open Decisions

Dependencies: the trust tier / resolution layer (M3) is a prerequisite. Also,
**multi-node convergence depends on HLC ordering (M4) (I11)** - so M3.5 works fully in
solo/single-canon, while deterministic convergence of multi-node/federation verdicts is
guaranteed only after HLC is introduced (M4). The proposal workflow goes in as **M3.5**,
between M3 and M4 (pre-value in solo/hub environments).

- M3.5a **[o]**: Proposal entity + events + fold state machine + claim-promotion **and
  claim-demotion**. (Demotion is symmetric with promotion so it is cheap to implement, and
  it is needed early as the safety device of the Section 9 fast-path - a period with only
  promotion and no correction is itself a contamination exposure window.) The fold state
  machine reflects the monotonic decision rule of I16 - it computes the conclusion not as a
  sequential final-state fold but as the set function "a valid merge exists" (quorum as the
  reset-free prefix-existential, 7.3), and treats Merged as an absorbing state. The shipped
  fold covers this solo decision rule; the base-frontier machinery (I7/I12, the Stale
  state) and the (c)/(d) validity conditions of 7.1 are not in it - see the [impl] status
  note in Section 4.
- M3.5b **[o]**: belief diff + blocking checks + `propose`/`get_proposal`/`review`. The diff is
  computed for the kinds with a commit effect (gate kinds report tier moves and the beliefs they
  overturn with contested before/after; `entity_merge` reports the references that rewire and which
  edges become self-loops). The blocking checks implemented are referential integrity,
  canonical-target well-formedness and the T-Box axis collision; they are recomputed by the fold, so
  a merge verdict on a failing proposal folds to `blocked` (I13 - and a replicated verdict never
  passes through `review`, so the fold is the only place a gate can live). [impl] The axis-collision
  check is scoped to the proposal's own affected_types (self-collision), not to the live glossary: a
  glossary-scoped blocking check would let a later define_type flip an already-merged proposal to
  blocked - the merged -> blocked direction I16 forbids - so the cross-glossary collision stays an
  informative curation signal (type_axis_collisions) instead. Every implemented blocking predicate is
  monotone in the growing log for the same reason: blocked -> merged only, never the reverse (the
  settled open decision below). A blocked merge a valid reject also reaches concludes Rejected, as
  Section 7.1 has it, and flips to Merged the same way once its check passes (design-system.md
  Section 29.3).
- M3a (belief resolution, [resolution.md](resolution.md)): claim-promotion and claim-demotion gain
  their **commit effects** - a merged verdict sets the target observations' gate tier, which the
  resolution policy consumes - and the **human-direct surface ceiling** caps what an agent-cast
  verdict may grant (HumanConfirmed only from the human console; an I17-family mechanism).
- M4+: quorum policy, the entity-merge/tbox-change/recall kinds, the auto-merge policy
  executor. [impl] Until tbox-change and recall have their commit effects, the fold counts no
  merge of either and every write surface refuses one (design-system.md step 56, 7.1 (f)): a merge
  without its effect has no diff, and a merge without a diff is a merge without review (Principle
  23). The step that builds each effect counts only merges stamped as cast once the kind had it, so
  an old merge never fires.
- M6 (consolidation, Principle 7) feeds this workflow: the consolidation pass emits candidate
  proposals (I18). The read-only **curation signals** (duplicate/grab-bag/orphan/contradiction) ship
  earlier as a pure projection with no gate (a safe first increment), and the belief-diff **curation
  console** (accept in the viewer) rides M3.5b's diff + `review`. See Section 14.

Open decisions:

- The exact radius of the touched set (up to subject/predicate sharing vs up to the 1-hop
  neighborhood) - a trade-off between livelock and safety. Initial value: narrow.
- The location of the auto-merge executor: a daemon on each node vs hub-only - either way
  the semantics are the same since it is identified by the provenance of the verdict
  observation. An operational choice.
- Whether to put a resubmission cooldown for rejected proposals in the policy (spam
  prevention) - try first in a form that is not an I4 violation (forcing attachment of the
  prior rejection rationale on resubmission).
- Monotonicity of quorum N>1: the details of implementing "N same-direction valid verdicts
  reached" as a set-existential (reset-free prefix) - mis-implementing it as a sequential
  final state lets a late revise retroactively cancel a finalization (7.3). To be finalized
  together with the rule for revise invalidation (demotion to comment) after N is reached.
- Canonicalization of the representative verdict among multiple valid merges: choosing the
  minimum HLC (since effects are idempotent there is no semantic issue; it is only for the
  fold's determinism - I14).
- ~~Monotonicity of blocking checks~~ **[o] settled**: the property test exists
  (`i8_blocking_check_conclusion_is_arrival_order_independent`) and injects one event set under
  several orders and partitions. Writing it immediately found a real violation: referential
  integrity had been asking the PROJECTION whether a target entity existed, which made the answer
  depend on whether re-materialization had run - so a freshly synced node, holding every observation
  but not yet re-projected, called the same merge blocked while the authoring node called it merged.
  The check now derives asserted entity ids from the log, as I8 requires. The direction is pinned
  too: a proposal whose targets have not arrived is `blocked` and becomes `merged` once they do,
  never the reverse, because entities are never removed.

---

## 14. Consolidation and the Curation Console

This is where the workflow earns its keep for a single user: the system **proposes how to tidy its
own knowledge**, and the user accepts or rejects a diff. Consolidation (Principle 7) closes the
self-refinement loop of Principle 11 - but only through the same gate as everything else.

### 14.1 Consolidation is a generator (I18)

A consolidation pass runs off the user-request critical path (Principle 7) and produces two things,
**never a direct commit**:

- **Read-only curation signals** - duplicate-entity candidates, grab-bag / low-cohesion hyperedges,
  orphans, and contradiction points, computed deterministically from the log + the hyperedge
  second-order structure (Principles 11/16). This is a pure projection; surfacing it commits nothing
  and needs no gate, so it is the safe first increment (before any proposal machinery exists).
- **Candidate proposals** of the kinds in Section 3.3. An LLM may enrich a candidate (a summary,
  a merge rationale), but that enrichment enters as a **derived, lowest-trust, lineage-bearing**
  observation (Principles 18/19), and the LLM never casts the verdict (Principle 19: not a judge -
  an agent review is a comment, Section 9).

The intelligence therefore sits at the edge (generation), and the decision at the core (a gated,
human/rule verdict) - Principle 19 exactly.

### 14.2 The diff is the review artifact

Every candidate carries a **belief diff** (Section 5) - what enters canon, what belief is overturned,
which contradictions appear, and the blast radius - computed deterministically (I8/I16). The diff, not
the raw payload, is what the user reviews. A candidate whose diff is empty (nothing would change) is
not surfaced.

### 14.3 The curation console (accept in the UI)

The human-facing surface - the viewer, or an agent via elicitation - lists pending proposals with
their diffs + check results (`list_proposals` / `get_proposal`, Section 11) and casts a verdict with
`review`. The constraints that keep the console inside the gate:

- **Accept is a verdict observation, not a write.** The console never mutates the projection or the
  log; it appends a `verdict_cast` observation and the fold derives the effect (I1/I6/I18). The
  viewer's write paths are the gated verdict (review, and the confirm, undo and demote acts of resolve,
  each a proposal and its verdict; *revised by design-system.md step 60*), the gate open
  (propose_merge - an opened proposal, never a commit), and observe ingest (reify) - each an appended
  observation through the same engine surfaces every client uses. A path that writes the graph or the
  log directly from the UI is a violation (Principle 23: no bypass).
- **Loopback / local trust only.** The console is a write surface only on the local trust surface
  (Principle 17); it is not exposed to a remote client.
- **What it opens says so.** A merge or split the console opens carries the console's mark,
  engine-stamped as a verdict's is, so who asked reads as the person at that console; its reason,
  which says why and not who, comes from the console's fixed list. A confirmation's reason is the
  sentence its notice said (design-system.md Section 29.3). *(Added by design-system.md step 51c.)*
- **Solo, self-attested.** In a single-user workspace the user is both proposer and reviewer; the
  policy permits self-approval, but the verdict carries the self-attested mark (Section 10) so trust is
  still distinguished when the canon federates (Principle 18).
- **Recall stays a human's direct act (I17).** A recall (retraction) acceptance cannot be delegated to
  an agent, even from the console.

### 14.4 Applied to the orphan / duplicate problem

The stale-id and duplicate nodes that accumulate across id/schema changes are the first customer.
Instead of a destructive store reset, consolidation emits an **entity-merge** proposal (a resolution
candidate, Principle 15); the diff shows which references rewire (Section 5 item 5) and that the old
id forwards to the new (id stability, Principle 14); the user accepts. Nothing is deleted (Principle 3)
- the merge is an appended event and the pre-merge ids keep forwarding. This is the principled
alternative to `rm` on the store.
