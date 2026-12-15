//! Renaming a workspace (docs/workspace-rename.md): the rename act, and the fold that reads which
//! names carry a "renamed to" marker.

use super::*;
use crate::review::Verdict;

/// The decided renames of the log, and the markers they leave (docs/workspace-rename.md D1).
#[derive(Default)]
pub(crate) struct Renames {
    /// Each decided rename by proposal id: its workspace and the HLC of its deciding verdict.
    pub decided: HashMap<String, (String, Hlc)>,
    /// The marker in effect on a workspace: the new name, and the rename that set it.
    pub markers: BTreeMap<String, (String, String)>,
    /// Each workspace a decided rename (not an undo) renamed, and the latest such rename: its
    /// conditions read the rows of the workspace before its verdict for good, an undo or not.
    pub sources: BTreeMap<String, String>,
}

impl Renames {
    /// Why no row may be copied into `workspace` (D5): a re-key or a migration carries its source's
    /// attestations, so its rows order before a decided rename's verdict, inside the prefix that
    /// rename's conditions read, and it would turn back (I16). That holds while the marker stands
    /// and after an undo lifts it, so a name any decided rename renamed takes no copy.
    pub(crate) fn copy_refusal(&self, workspace: &str) -> Option<String> {
        if let Some((to, _)) = self.markers.get(workspace) {
            return Some(format!("{workspace} was renamed to {to}"));
        }
        self.sources.get(workspace).map(|id| {
            format!("{workspace} was renamed by {id}, and that rename stays decided after its undo")
        })
    }
}

/// A rename's blocking checks: the payload alone, so they never change (I13, I16). `into` equal to
/// the workspace is the undo, which lifts the marker and checks nothing more.
pub(crate) fn rename_payload_checks(
    ws: &str,
    targets: &[String],
    into: Option<&str>,
) -> [(&'static str, bool, String); 2] {
    let into = into.unwrap_or("");
    let named = !supragnosis_core::names_all_workspaces(into) && into != "default";
    let own = targets.len() == 1 && targets[0] == ws;
    [
        (
            "new name",
            named,
            match (named, into == ws) {
                (true, true) => format!("undoes the rename of {ws}"),
                (true, false) => format!("renames {ws} to {into}"),
                _ if into.trim().is_empty() => "a rename names no new name in `into`".into(),
                _ if into == "default" => {
                    "'default' cannot be a new name: no write lands in it by that name".into()
                }
                _ => format!(
                    "'{into}' cannot be a new name: every surface reads it as all workspaces, not \
                     as one"
                ),
            },
        ),
        (
            "renames its own workspace",
            own,
            if own {
                format!("filed in {ws}, the workspace it renames")
            } else {
                format!("a rename names the workspace it is filed in, {ws}, as its one target")
            },
        ),
    ]
}

/// Whether a verdict's payload carries 7.1 (f)'s stamp for a rename's merge.
fn stamped(payload: &str) -> bool {
    serde_json::from_str::<serde_json::Value>(payload)
        .ok()
        .is_some_and(|v| v.get("effect").and_then(|e| e.as_str()) == Some(RENAME_EFFECT))
}

/// A rename merge the fold may count: cast at the console (I17) and stamped by the rename act
/// (7.1 (f)). Any other merge of a rename is a comment.
pub(crate) fn rename_merge_cast(obs: &Observation, payload: &str) -> bool {
    console_cast(obs) && stamped(payload)
}

/// The marker conditions (D5): `ws` carries no marker and is no marker's target, and `into`
/// carries none - so no chain or cycle forms on one node.
fn marker_failures(
    ws: &str,
    into: &str,
    markers: &BTreeMap<String, (String, String)>,
) -> Vec<String> {
    let mut out = Vec::new();
    if let Some((to, _)) = markers.get(ws) {
        out.push(format!("{ws} was already renamed to {to}"));
    }
    if let Some((from, _)) = markers.iter().find(|(_, (to, _))| to == ws) {
        out.push(format!("{from} was renamed to {ws}, so {ws} is not renamed again"));
    }
    if let Some((to, _)) = markers.get(into) {
        out.push(format!("{into} was renamed to {to}, so nothing is renamed into it"));
    }
    out
}

impl Engine {
    /// Every rename the log decides, in the order of its deciding verdict's HLC, and the markers they
    /// leave: a workspace's marker is the `into` of its latest decided rename, none after an undo.
    /// A merge counts when it is stamped and cast at the console in its proposal's workspace, its
    /// payload passes, and for a rename (not an undo) the conditions hold at the log prefix before
    /// the verdict (D1): those read rows, proposals and markers no later event can add to, so a
    /// decided rename never turns back (I16).
    pub(crate) fn rename_decisions(&self, cx: &ReadCtx) -> Result<Renames, StoreError> {
        let log = self.log(None, cx)?;
        let mut opened: HashMap<&str, (&str, String, Vec<String>)> = HashMap::new();
        let mut merges: Vec<(Hlc, &str, &str)> = Vec::new();
        for obs in log.iter() {
            for ev in &obs.assertions.proposal_events {
                let v: serde_json::Value =
                    serde_json::from_str(&ev.payload).unwrap_or(serde_json::Value::Null);
                let s = |k: &str| v.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string();
                match ev.event {
                    ProposalEventKind::Opened if s("kind") == "workspace_rename" => {
                        let targets = v
                            .get("targets")
                            .and_then(|x| serde_json::from_value(x.clone()).ok())
                            .unwrap_or_default();
                        opened.insert(&obs.id, (obs.workspace(), s("into"), targets));
                    }
                    ProposalEventKind::Verdict
                        if s("decision") == "merge" && rename_merge_cast(obs, &ev.payload) =>
                    {
                        merges.push((ordering_hlc(obs), obs.workspace(), &ev.proposal));
                    }
                    _ => {}
                }
            }
        }
        merges.sort();
        let mut out = Renames::default();
        for (hlc, filed, id) in merges {
            let Some((ws, into, targets)) = opened.get(id) else {
                continue;
            };
            if *ws != filed || out.decided.contains_key(id) {
                continue;
            }
            if rename_payload_checks(ws, targets, Some(into)).iter().any(|c| !c.1) {
                continue;
            }
            if into != ws {
                let prefix: Vec<&Observation> =
                    log.iter().filter(|o| ordering_hlc(o) < hlc).collect();
                let mut failures = marker_failures(ws, into, &out.markers);
                failures.extend(self.rename_proposal_failures(&prefix, ws, into, id, &out, cx)?);
                failures.extend(rename_copy_failures(&prefix, &log, ws, into));
                if !failures.is_empty() {
                    continue;
                }
            }
            out.decided.insert(id.to_string(), (ws.to_string(), hlc));
            if into == ws {
                out.markers.remove(*ws);
            } else {
                out.markers.insert(ws.to_string(), (into.clone(), id.to_string()));
                out.sources.insert(ws.to_string(), id.to_string());
            }
        }
        Ok(out)
    }

    /// D5's proposal condition over `rows`: `ws` holds no open proposal but the rename `this`, or one
    /// renaming it to the same `into` (the same act, waiting after a crash), and no decided
    /// entity_merge or entity_split.
    fn rename_proposal_failures(
        &self,
        rows: &[&Observation],
        ws: &str,
        into: &str,
        this: &str,
        renames: &Renames,
        cx: &ReadCtx,
    ) -> Result<Vec<String>, StoreError> {
        let own: Vec<&Observation> = rows.iter().copied().filter(|o| o.workspace() == ws).collect();
        let views = self.fold_workspace(&own, cx, Some(&renames.decided))?;
        Ok(views
            .values()
            .filter(|p| p.id != this)
            .filter(|p| !(p.kind == "workspace_rename" && p.into.as_deref() == Some(into)))
            .filter_map(|p| match (p.kind.as_str(), p.state.as_str()) {
                (_, "open" | "blocked") => Some(format!("{ws} has an open {} {}", p.kind, p.id)),
                ("entity_merge" | "entity_split", "merged") => {
                    Some(format!("{ws} has a decided {} {}", p.kind, p.id))
                }
                _ => None,
            })
            .collect())
    }

    /// The name `workspace` was renamed to, while a decided rename's marker is on it (D1).
    pub fn renamed_to(&self, workspace: &str) -> Result<Option<String>, StoreError> {
        let mut renames = self.rename_decisions(&ReadCtx::default())?;
        Ok(renames.markers.remove(workspace).map(|(to, _)| to))
    }

    /// Renames workspace `from` to `to`, the person's Rename in the app (docs/workspace-rename.md
    /// D1, D2, D5); `to` equal to `from` undoes its rename, and the copies stay. Under one write
    /// guard it copies `from`'s records into `to` with the re-key, reprojects `to`, then opens the
    /// rename and casts the console's stamped merge, so no write naming `from` lands between the
    /// copy and the marker. A run cut short is finished by running it again: the re-key counts what
    /// is there, and the waiting rename is found. `shared` is the node's `share_workspaces`.
    pub fn rename_workspace(
        &self,
        from: &str,
        to: &str,
        shared: &[String],
    ) -> Result<RenameReport, ObserveError> {
        let refuse = |why: String| Err(ObserveError::Invalid(why));
        let (from, to) = (from.trim(), to.trim());
        let undo = from == to;
        // The act's courtesies read this node's config, which the fold never does (P16).
        if from.is_empty() || to.is_empty() {
            return refuse("a rename names the workspace and its new name".into());
        }
        for name in [from, to] {
            if supragnosis_core::names_all_workspaces(name) {
                let instead =
                    if name == from { " - re-key it into a named workspace first" } else { "" };
                return refuse(format!(
                    "'{name}' is not renamed, or renamed into: every surface reads it as all \
                     workspaces, not as one{instead}"
                ));
            }
            if name == self.default_workspace {
                return refuse(format!(
                    "{name} is not renamed, or renamed into: it is the node's default workspace, \
                     where every write that names none lands"
                ));
            }
        }
        if shared.iter().any(|w| w == from) != shared.iter().any(|w| w == to) {
            return refuse(format!(
                "{from} and {to} are shared differently (share_workspaces): a rename would move \
                 knowledge between a shared and an unshared name"
            ));
        }
        let _write = self.write_guard.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let cx = &ReadCtx::default();
        let renames = self.rename_decisions(cx)?;
        if undo && !renames.markers.contains_key(from) {
            return refuse(format!("{from} is not renamed, so there is nothing to undo"));
        }
        if !undo {
            let rows = self.log(Some(from), cx)?;
            let rows: Vec<&Observation> = rows.iter().collect();
            let mut failures = marker_failures(from, to, &renames.markers);
            if !renames.markers.contains_key(to) {
                if let Some(why) = renames.copy_refusal(to) {
                    failures.push(format!("{why}, so nothing is renamed into it"));
                }
            }
            failures.extend(self.rename_proposal_failures(&rows, from, to, "", &renames, cx)?);
            if !failures.is_empty() {
                return refuse(format!("{from} cannot be renamed: {}", failures.join("; ")));
            }
        }
        let rekey = if undo {
            RekeyReport::default()
        } else {
            let report = self.rekey_locked(from, to, false)?;
            self.reproject_locked(to, &self.vectors_for_reproject(to))?;
            report
        };
        let rationale = if undo {
            format!("undo the rename of {from}")
        } else {
            format!("rename {from} to {to}")
        };
        let input = ProposeInput {
            workspace: Some(from.into()),
            kind: "workspace_rename".into(),
            targets: vec![from.into()],
            into: Some(to.into()),
            tier: None,
            rationale: Some(rationale),
            affected_types: Vec::new(),
            source_ref: None,
            on_behalf_of: None,
        };
        let opened = self.propose_locked(input, Some(VERDICT_SURFACE_CONSOLE), true)?;
        // No stamped rename is left pending (D1): the copy condition is read before the verdict is
        // cast, over the log the verdict's prefix will be, and an act the fold does not decide is
        // an error, never an Ok that reads open.
        if !undo {
            let log = self.log(None, cx)?;
            let all: Vec<&Observation> = log.iter().collect();
            let missing = rename_copy_failures(&all, &log, from, to);
            if !missing.is_empty() {
                return refuse(format!("{from} cannot be renamed yet: {}", missing.join("; ")));
            }
        }
        if opened.state != "merged" {
            // A local row orders by its millisecond, and the prefix is strict: a row of the same
            // millisecond as the verdict, a withdraw just before it, would fall outside the prefix
            // and the verdict would read the proposal still open. So the verdict waits for the clock
            // to pass the log's last row; the guard keeps any other write out meanwhile.
            let last = self.log(None, cx)?.iter().map(|o| ordering_hlc(o).wall).max().unwrap_or(0);
            let mut now = self.clock.now_millis();
            if last >= now && last - now < 1000 {
                std::thread::sleep(std::time::Duration::from_millis(last - now + 1));
                now = self.clock.now_millis();
            }
            if last >= now {
                return refuse(format!(
                    "this node's clock reads {now}, not after the log's last record at {last}, so \
                     the rename would not be decided - do it again once the clock has passed it"
                ));
            }
            let verdict = Verdict {
                decision: "merge".into(),
                event: ProposalEventKind::Verdict,
                note: None,
                on_behalf_of: None,
                surface: VerdictSurface::Console,
                rename_act: true,
            };
            let cast = self.review_locked(Some(from.into()), opened.id.clone(), verdict)?;
            // No local row shares the verdict's millisecond either: a row written right after the
            // guard drops orders after the verdict, and a sync backfill, which breaks a tie of
            // milliseconds by id, cannot move one before it.
            let at = self.store.get_observation(&cast)?.map(|o| ordering_hlc(&o).wall).unwrap_or(0);
            // Bounded like the wait before the cast: a clock that does not move is not waited on.
            for _ in 0..1000 {
                if self.clock.now_millis() > at {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(1));
            }
        }
        let views = self.fold_proposals(Some(from), &ReadCtx::default())?;
        let state = views.get(&opened.id).map(|v| v.state.clone()).unwrap_or_default();
        if state != "merged" {
            return refuse(format!(
                "the rename {} reads {state}, not merged: the fold did not decide it - this \
                 node's clock may have stepped back. Do the rename again",
                opened.id
            ));
        }
        Ok(RenameReport { rekey, proposal: opened.id, state })
    }
}

/// D1's copy condition at a prefix: every row of `ws` in it, but proposal events, has its re-keyed
/// copy in `into`, so the marker hides no record. A copy is looked for in the whole log: copies only
/// arrive, and a re-key carries its source's attestations, whose HLC may order it either side of the
/// verdict.
fn rename_copy_failures(
    prefix: &[&Observation],
    log: &[Observation],
    ws: &str,
    into: &str,
) -> Vec<String> {
    let copied: HashSet<&str> = log
        .iter()
        .filter(|o| o.workspace() == into)
        .flat_map(|o| o.derived_from.iter().map(String::as_str))
        .collect();
    let missing = prefix
        .iter()
        .filter(|o| o.workspace() == ws && o.assertions.proposal_events.is_empty())
        .filter(|o| !copied.contains(o.id.as_str()))
        .count();
    if missing == 0 {
        Vec::new()
    } else {
        vec![format!("{missing} records of {ws} have no copy in {into}")]
    }
}
