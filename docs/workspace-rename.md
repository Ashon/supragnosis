# Workspace rename - an online re-key and a "renamed to" marker (Principles 3, 16, 23)

> How a person renames a workspace: the daemon copies the old name's records into the new name with
> the re-key that already exists, then writes a durable marker on the old name. The old name
> then reads as the new one, and the all-workspaces view skips it. Lifting the marker restores the
> old name, and the copies stay. Nothing about entity identity changes: each workspace keeps its
> own ids, checks, glossary and fold.
>
> Status: **approved.** The author chose this shape on 2026-12-13 ("re-key based, smaller") and
> approved D1-D8 the same day. Step 1 (Section 6) is built.
>
> Revised 2026-12-15 with step 1 (PR #437): D1 names the rename's target, what Review does with a
> rename, and why a decided rename stays decided on this node; D2 names the inner forms of `propose`
> and `review` and says the act fails rather than leave a rename pending; Section 4's I2 and I16 rows,
> Section 5 and Section 6 step 2 follow.
>
> Revised 2026-12-15 after step 1 (an audit of #437): a rename's conditions read the rows before its
> verdict for good, after its undo too, so no copy lands in any name a decided rename renamed, not
> only a marked one (D1, D5); the act also waits past its verdict's millisecond (D2); Section 5 owes
> a peer's future clock.

## 1. Why this exists

Projects get renamed, and the author asked on 2026-12-13 that a workspace can be renamed too. The
workspace name is inside every content address. An observation's id hashes its workspace, and an
entity's id is blake3(workspace, normalized name) (`Entity::make_id`). So no record can move.

The one tool today is `supragnosis rekey-workspace` (`Engine::rekey_workspace`, maintenance.rs). It
copies every row with its attestations verbatim and idempotently (a second run counts "already
there"). It carries a merged demotion as a clamp and leaves a promotion and every proposal event
behind (`p18_a_rekey_or_a_migration_carries_a_demotion_not_a_promotion`). It falls short in three
ways: it runs from the CLI only, with the daemon stopped; the old name stays live, so every record
shows twice in the all-workspaces view
(`p3_a_rekey_keeps_the_source_row_live_in_the_unscoped_view`); and nothing records that a rename
happened.

An earlier draft of this document joined the entities of two names instead. Its one review found a
High: either proposals filed under the new name read Blocked, or an undo turned Merged into Blocked
(I16). That draft is withdrawn.

## 2. The cases

Measured on the author's node on 2026-12-13 through the viewer socket. The node has no sync
configured (`sync_status`).

| case | rows under a | already copied into b | entities in a | names also in b | proposals in a |
|---|---|---|---|---|---|
| 1 | 89 | 88 (CLI re-key, 2026-12-12) | 27 | 27 | 0 |
| 2 | 107 | 0 | 36 | 6 | 0 |
| 3 | 4 | 0 | 13 | 1 | 0 |
| 4 | 4 | 0 | 7 | 4 | 0 |
| 5 | 2 | 2 (CLI re-key, 2026-10-23) | 3 | 3 | 0 |

"Already copied" counts rows of b that carry an a row's content and name it in `derived_from`.

**The node default workspace** is a sixth near-case that cannot be renamed (D5). It holds 174
rows, 40 records and 134 proposal events; all 40 records were copied into one project's workspace by
a re-key on 2026-07-26. Its 48 proposals are 38 rejected and 10 merged `entity_merge`s, all cast
from this node's console. The 10 merges were replayed in the target the same day as separate
proposals, whose reason says they replay "the merge accepted in the source workspace before the
workspace re-key": `rekey_workspace` itself replays nothing.

## 3. Decisions

### D1. The marker is a console-only proposal kind, `workspace_rename`

Options:
- (a) A line in the node's config. It is not in the log, it is lost when the store is copied, and
  no other node's fold could read it (P16).
- (b) A new assertion field. It sits inside the content address, older builds drop unknown fields
  when they rewrite a row (compatibility.md Section 1), and the sync protocol would rise
  (sync-correctness.md Section 12).
- (c) **A proposal kind.** The kind is a string inside the payload, so no stored or wire type
  changes.

**Recommendation: (c).** The proposal is filed in a, with `targets: [a]` and `into: b`, and is
opened and decided by one console act, as Settle opens and decides a promotion. A payload check holds
that its one target is the workspace it is filed in. It is durable because a proposal is an
observation in a's log: appended, never removed.

The marker in effect for a is the `into` of a's latest decided `workspace_rename`, ordered by the
HLC of its deciding verdict. **Undo** is the same act with `into: a`. It lifts the marker, and the
copies stay in b.

**Validity, split by what each condition reads.** The fold recomputes `blocking_checks` for every
proposal that holds a merge verdict, on every read (proposals.rs). A check that later failed would
turn a Merged rename into Blocked (I16) and silently lift the marker. proposal-workflow.md Section 6
lets a check run there only if it is monotone in the growing log, until I7's fixed base exists. So:
- **In `blocking_checks`, the payload alone:** `into` is named, it is not `*`, and it is not the
  literal `default`. `into` equal to a is the undo, kept as its own case: it lifts a's marker and
  checks nothing more. These read neither the log nor the node's config, so they never change.
- **At the log prefix before the deciding verdict,** as 7.1 (c)-(e) read validity, for a rename
  only:
  - every row of a, except proposal events, has its re-keyed copy in b, so the marker hides no
    record;
  - a holds no open proposal but this one, and no decided `entity_merge` or `entity_split` (D5);
  - a carries no marker and is no marker's target, and b carries no marker (D5).

  The copy condition reads a's rows in the prefix and finds their copies anywhere in the log: a
  re-key carries its source's attestations, so a copy's HLC can order on either side of the verdict.

  A row, verdict or rename that comes later cannot flip these. A concurrent earlier-HLC event
  could, so validity is final at causal stability (I16, federation.md 7a), and on one node it holds
  because **no local path adds an earlier-HLC row to a name a decided rename renamed**, while its
  marker stands and after an undo lifts it, since the rename's conditions still read the rows before
  its verdict: `rekey_workspace` refuses such a name as its target, `migrate_legacy_ids` refuses to
  run in one, and the act renames nothing into one (D5). Each condition is
  monotone, but the set of markers is not: a late copy can make a pending rename valid at its old
  HLC, and its marker can then un-decide a later rename. So no local path leaves a stamped rename
  pending: the act reads the copy condition before it casts (D2). This node has no sync.
- **At the act only, as courtesies of `propose` and the console:** the node default (read from the
  node's config) is refused as a or b, and so is a pair whose sharing differs (D5). These read
  config, which the fold never does, so two nodes fold one log alike (P16).

Other rules:
- **7.1 (f) and its stamp** (design-system.md Section 29.22) are **kept**. The cost is small: one
  field the console writes into its verdict's payload, and one condition in the fold. A merge of
  this kind counts only when it carries the console marker and that stamp. An older build knows no
  reason to refuse the kind (gate.rs `_ => {}`), so its console could merge one. That merge copies
  nothing, and every build with the effect reads it as a comment.
- **The agent surface refuses with a reason and stores nothing.** `propose` refuses the kind, and
  `review` refuses a merge on it, as review.rs refuses a recall merge: "a rename is the person's
  act in the Supragnosis app".
- **Review's Accept on a rename is refused** with "do the rename again to finish it": only the act
  writes the stamp, so an Accept from Review would be a silent comment. Reject and withdraw are
  accepted, which drops a half-done act; its copies stay in b. `propose` refuses the kind on the
  console's paths too: only the act opens one.
- **A crash between the console's open and its verdict** is finished by doing the act again.
  `propose` already finds a waiting identical act (design-system.md Section 29.23), and the console
  casts its verdict on that proposal. `still_holds` gains this kind: an open rename holds; a merged
  rename holds until a later decided `workspace_rename` in a, a rename or an undo, supersedes it; a
  rejected or withdrawn one does not hold. So a rename asked again after an undo opens a new
  proposal with ", again" in its reason. The reason carries no time.
- **The console marker proves the path, not a person.** Any process of this OS user that reaches
  viz.sock can cast it. This is the same limit as HumanConfirmed (federation.md F20, strength (i);
  resolution.md R8).

### D2. The daemon runs the re-key itself, under one write guard

The daemon is the single writer, so the console's Rename runs in it, with no stop.
`Engine::rename_workspace` takes the engine's write guard once and runs three steps inside it:
1. **The re-key,** unchanged: attestations verbatim, a demotion carried as a clamp, a promotion left
   behind, idempotent.
2. **`reproject(b)`,** always, even when nothing new was copied.
3. **The marker:** the open and the console verdict.

`rekey_workspace`, `reproject`, `propose` and `review` each take the guard (maintenance.rs,
propose.rs, review.rs), so each gains an inner form that expects it held. While the guard is held, no write naming a can land between the copy and
the marker. Writes wait for the rename, including the embedding of b's new rows, which `reproject`
otherwise computes before it locks. Case 2, the largest, copies 107 rows. A run cut short by a crash
is finished by running it again: the re-key counts what is already there, and `propose` finds the
waiting act (D1).

**Before the act, the person sees** the dry run's counts (`rekey_workspace(a, b, true)`), the
prefix checks and the courtesies, for example:
- "89 records under a: 1 will be copied into b, 88 are already there."
- "1 confirmation stays behind - confirm it again in b."
- "After this, a reads as b and is left out of All. Its records stay in the log."

A failed check reads its own sentence, and Rename is disabled.

**The act fails rather than leave a rename pending.** After the copy it reads the copy condition over
the log its verdict's prefix will be, and casts nothing if it fails, and the open rename it filed
waits for the act again. A local row orders by its millisecond and the prefix is strict, so the act
casts its verdict only once the clock has passed the log's last row; otherwise a withdraw of the
same millisecond would read open in the prefix. After the cast it holds the guard until the clock
has passed the verdict's millisecond too, so no local row shares it, and a sync backfill, which
breaks a tie of milliseconds by id, cannot move a later row before it. If the fold still does not
decide its verdict merged, as a clock stepped back could make it (Section 5), `rename_workspace`
returns an error saying so, never an answer that reads open.

**Merges are not replayed.** `rekey_workspace` never replayed them; the 10 of Section 2 were
opened separately. The five cases hold none, so D5 refuses a source that holds a decided merge, and
replay is owed (Section 5).

### D3. Reads: the old name answers from the new one

- **All-workspaces reads skip a marked name:** the graph, search, `workspace_map`, Review, and the
  resources read with `*`.
- **A read that names a answers from b.** The answer names `workspace: b` and says "a was renamed
  to b". The other option was to answer nothing and point at b. It is rejected because the hook and
  agents name a by the repository, and a pin or a memory may still name a.
- **A read by id of an a row or entity answers it and names its counterpart in b.** The row's
  counterpart is the re-keyed copy, whose `derived_from` cites the a id. The entity's counterpart is
  `make_id(b, name)`. a's rows, entities and proposals stay dereferenceable (P14).
- **The workspace list keeps a:** `supragnosis://workspaces` and the viewer's list show it as
  "renamed to b", with the rename proposal's id. Nothing is hidden (P3).

So reads and writes by name keep working. An act on an a id is refused with a pointer to its
counterpart (D4).

The union of the scoped views is still the all-workspaces view (store-migration.md Section 6): a's
scoped view is b's, and every row of a has its copy in b.

### D4. Writes: by name they land in the new one, by an old id they are refused

`observe`, `define_type` and `propose` naming a are filed under b, with the content address computed
under b. The answer names `workspace: b`, as answers already name where they wrote (design-system.md
Section 29.20), and says a was renamed. Refusing instead would lose a record the writer meant to
keep, and every session in a repository still named a would fail its writes. P24 refuses only when
proceeding is worse, and proceeding is what the rename asked for.

**An act that names an id of a is refused** at `propose` and at the console, with the counterpart's
id: "this record was renamed with a - act on 3f2a... in b". Redirected silently, it would go
nowhere visible or read Blocked:
- a gate act on an a row fails referential integrity in b (gate.rs);
- an `entity_merge` naming an a entity is Blocked in b (gate.rs);
- the inspector's Confirm on an a row would be filed in a, its row's workspace (resolve_api.rs).

Two writes keep their workspace:
- a `workspace_rename` is filed in the name it renames, or the marker could not be lifted;
- a verdict, comment or withdrawal is filed in its proposal's own workspace, by id (step 51a).

### D5. Preconditions

- **a has an open proposal, or a decided merge or split: refuse,** naming them. Rejected and
  withdrawn proposals stay in a and need nothing. A decided demotion travels as a clamp. A decided
  promotion stays behind, and the preview says so. The five cases hold no proposals.
- **b already holds every row:** the re-key counts all of them "already there", copies nothing, and
  the marker alone applies. Case 5 is this; case 1 lacks one row.
- **The node default, as a or b: refuse at the act.** Every write that names no workspace lands
  there. The fold refuses only the literal `default` as `into` (D1).
- **a and b are shared differently: refuse at the act.** Copying, and redirecting writes, would move
  knowledge from an unshared name into a shared one. The share whitelist is per workspace
  (`share_workspaces`, fed.rs; P17). `serve_workspaces` still parses but has not been read since
  0.11.0, so it gates nothing. This is the minimal guard against a leak that CLAUDE.md exempts from
  proportion. The check is one config read at the act.
- **No chains.** A name that is already marked, or is a rename's target, cannot be renamed, and
  nothing is renamed into a marked name. So no cycle can form on one node. Nothing is copied into a
  name a decided rename renamed either, marked or undone: `rekey_workspace` refuses one as its
  target, `migrate_legacy_ids` refuses to run in one, and the act renames nothing into one, since
  each writes rows that order before that rename's verdict (D1). The name itself can be renamed
  again, and written to. *(Added with step 1, widened to undone names after it.)* If a log ever holds a
  valid a -> b and b -> c, a concurrency only sync can produce, a read follows one marker and never
  a second. Chains are owed (Section 5).
- **Undo** says plainly, before it is cast, that the records written under a's name since the
  rename stay in b, and that nothing records that their writers named a; and that after an undo, a
  can be written to and renamed again, but no other name can be copied or renamed into it.

### D6. The hook and the per-repository pin: a how-to, no code

The session-start hook names the workspace after the repository (`workspace_of`, hook.rs), and
`SUPRAGNOSIS_WORKSPACE` overrides that name. A review verified on Claude Code 2.1.346 that a
project's settings `env` reaches the SessionStart, UserPromptSubmit and PostToolUse hook processes,
and the Bash tool, so CLI commands default to it too (config.rs). The MCP bridge ignores it
(`bridge_cmd`, connect_cli.rs): agents name a workspace in each call, and follow the name in the
hook's first line.

**To pin a repository to a workspace**, add to its `.claude/settings.json` (shared with the
repository) or `.claude/settings.local.json` (this machine only):

```json
{ "env": { "SUPRAGNOSIS_WORKSPACE": "b" } }
```

**Choosing the new name.** The MCP instruction tells agents to name the workspace after the
repository. So a rename to a name other than the repository's keeps drawing writes under the old
name. D4 lands them in b, but the hook's first line still says a. Rename to the repository's name
where you can. Where the workspace must differ from the repository's name, add the pin in that
repository as well.

The hook itself does not change. It reads through the viewer socket, which answers a from b (D3).
Naming b in its first line would change all three paths that call `workspace_of` (hook.rs, at the
commit question, at session start and at subagent start), and that is owed (Section 5).

### D7. `rekey-workspace` stays the offline copy tool

Options:
- (a) Fold it into the new path: `--rename` would write the marker offline. That is a second way to
  cast a console-only verdict, from outside the console.
- (b) **Keep it as it is**, adding to its help: "to rename a workspace, use Rename in the
  Supragnosis app; this copies and leaves the old name live".

**Recommendation: (b).** The engine function is shared, so nothing is duplicated. It refuses a
name a decided rename renamed as its target (D5).

### D8. The smallest surface

**The viewer**, beside the workspace chips with one workspace chosen: **Rename...** opens a dialog
with the new name (an existing workspace or a new one), D2's preview, and Rename. Afterwards b's
line reads "also a, renamed 2026-12-13" with **Undo rename**, whose confirmation says what D5 says, including that no other name can be
copied or renamed into a afterwards.
a is no longer a chip of its own. Settings gains nothing.

**MCP**, with no new tool: reads and writes naming a answer as D3 and D4 say;
`supragnosis://workspaces` lists a with `renamed_to` and the proposal id, which `get_proposal`
opens; `propose` and `review` refuse as D1 says. compatibility.md Section 7 lists the changed
answers.

## 4. Principles

Checked against docs/principles.md and the proposal invariants.

| Rule | Standing |
|---|---|
| P3 supersede, never delete, nothing hidden | agrees - nothing is removed; a's rows leave the all-workspaces view only once each has its copy, and the workspace list keeps a |
| P11 and P15 as revised by 51a | agree - unchanged: no identity crosses a name |
| P14 an id stays resolvable | agrees - an a id answers, and names its counterpart (D3) |
| P16 equal logs read equally | agrees - the fold reads no node config: the payload checks name the literal `default`, the node-default and sharing refusals run only at the act, and the marker is a fold of the log; an undo removes it, as a split removes forwarding (unmerge.md Section 7) |
| P17 the workspace is the sharing unit | agrees - a rename between differently shared names is refused (D5) |
| P23 and proposal-workflow.md 3.3 | revised - a sixth intent, renaming a workspace, as a seventh kind |
| I2 a proposal folds its own workspace's events | agrees, with one reach - the rename and its verdict are filed and folded in a, and only reads naming a look at the result; the marker conditions (D1) also read the renames filed in other workspaces, since a must be no marker's target. *(Revised with step 1.)* |
| I13 the fold recomputes blocking checks | agrees - the kind's `blocking_checks` read the payload alone, so they are monotone, as Section 6's note requires |
| I16 Merged is absorbing | agrees - a decided rename never reads Blocked later: its payload checks cannot change, and its other conditions read the prefix before its verdict, final at causal stability and, on one node, because no local path adds an earlier-HLC row to a name a decided rename renamed, marked or undone (D1, D5). *(Revised with step 1: the re-key and the migration could; and after it: into an undone name too.)* |
| 7.1 (f) | agrees - the kind is the first to carry the stamp |
| I17 | revised - a rename's merge is the person's direct act, as a recall's, and the console marker proves the path, not a person |
| P24 | agrees - writes by name are not refused; each refusal says why and where to act instead |

**Text that changes:**
- principles.md Principle 23's list of intents reads seven kinds;
- proposal-workflow.md 3.3 gains the row for `workspace_rename`;
- proposal-workflow.md I17 gains the rename's merge and the path-not-person sentence;
- proposal-workflow.md 7.1 names the rename's prefix conditions beside (c)-(e);
- principles.md Appendix A's "Review rigor" row says a rename is the person's console act and never
  waits in review;
- proposal-workflow.md Section 9's routing table gains the row for `workspace-rename`.

**Registry rows** (crates/supragnosis-engine/tests/principle_coverage.rs):

| Principle | Row | Change |
|---|---|---|
| P23 | "a recall verdict is not delegable..." | gains the rename: an agent's merge is refused, and an unstamped console merge is a comment |
| P23 | "a merged verdict has the commit effect its kind promises" | gains the copy, the reprojection and then the marker |
| P23 | "blocking checks are enforced by the fold..." | gains a decided rename staying Merged after a later row lands in a |
| P3 | the absorb row | gains "a renamed name leaves the unscoped view only once every row has its copy" |
| F20 | "a recall verdict and a HumanConfirmed promotion require a principal-signed act" | its text names the rename's merge; it stays Deferred |

## 5. Owed

- **Replaying a source's decided merges.** Revisit when a source with decided merges needs renaming.
- **Chains: renaming a renamed project again.** Revisit when a renamed project is renamed again.
- **Cycles and chains formed by sync, and rows that reach a marked name later** (from an older
  build, or by sync). The workspace list counts the late rows with a dry-run re-key, and copying
  them is owed. Revisit when a node syncs, or an older build writes to a renamed name.
- **The hook naming b in its first line.** Revisit when an agent is misled by the old name there.
- **An agent opening a rename for the person to accept.** Revisit when agents find renames the
  person would rather accept than type.
- **The node default's copy** stays twice in the all-workspaces view. Revisit when a reader is
  misled by it.
- **A clock stepped back.** A local row orders by its wall-clock `observed_at`, so a write to a after
  a rename, on a clock stepped back past the verdict, lands in the prefix and can turn the rename
  open. It is 7.1 (c)-(e)'s limit too. Likewise a peer's row a second or more in this node's future
  makes every rename refuse until the clock passes it, since the act casts only after the log's last
  row. Revisit when a flip or such a refusal is seen, or local writes get a monotone HLC.
- **A copy is any row that cites its source.** The copy condition counts a row in b whose
  `derived_from` names an a row, so an agent's row that only cites it counts. It is harmless while
  the act re-keys everything first. Revisit when a rename reads valid with a row uncopied.
- **Folding another name into one whose rename was undone.** After an undo, a can be written to and
  renamed again, but no other name can be copied or renamed into it (D5), since its decided rename
  still reads the rows before its verdict. Revisit when a person needs to fold another name into one
  whose rename was undone.

## 6. Steps

About 500 lines each, tests excluded.

1. **The kind and the act** (about 450):
   - `workspace_rename` in `PROPOSAL_KINDS`, its payload `blocking_checks`, and the prefix
     conditions in the fold;
   - the stamp, the agent surface's refusals, and `still_holds` for the kind;
   - `Engine::rename_workspace` under one guard, with the inner forms and the act's courtesies.

   Text: P23, proposal-workflow.md 3.3, I17 and 7.1, with the P23 and F20 rows.
2. **Reads and writes** (about 450):
   - one name resolution used by the MCP tools, the resources and the viewer's API (D3, D4);
   - the all-workspaces read that skips marked names, and `renamed_to` in the workspace list;
   - the by-id counterpart and the refusal of acts on an a id, at `propose` and the console;
   - compatibility.md Section 7;
   - a cached marker read: the fold's rename decisions read the whole log, in `still_holds` and in
     every fold that meets a rename's merge, and step 2 resolves a name on every call.

   Registry: the P3 row.
3. **The preview and the viewer** (about 450):
   - the preview as one engine answer (the dry run, the prefix conditions and the courtesies) and
     its viewer API;
   - the Rename dialog, b's "also a" line with Undo rename and its confirmation;
   - the Korean words (i18n.md Section 6).

When step 3 is out, the five cases are five acts in the app, with no daemon stop. Case 5 copies
nothing and case 1 one row.
