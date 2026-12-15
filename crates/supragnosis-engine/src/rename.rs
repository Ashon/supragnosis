//! Renaming a workspace (docs/workspace-rename.md): the rename act, and the fold that reads which
//! names carry a "renamed to" marker.

use super::*;
use crate::review::Verdict;

/// The decided renames of the log, and the markers they leave (docs/workspace-rename.md D1).
#[derive(Default, Clone)]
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
/// the workspace is the undo, which lifts the marker and checks nothing more. What these accept must
/// never narrow once a release has shipped them: a rename decided under the wider rule would read
/// Blocked from then on (I16). #441 refused the names read as all workspaces before any release
/// held a rename.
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

/// A workspace name as reads and writes take it (docs/workspace-rename.md D3, D4): the workspace
/// they act in, and, when the name given carries a decided rename's marker, that name and the
/// rename's proposal id.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkspaceName {
    pub workspace: String,
    pub renamed: Option<(String, String)>,
}

impl WorkspaceName {
    /// "a was renamed to b", said beside an answer to a read or a write that named a.
    pub fn note(&self) -> Option<String> {
        self.renamed
            .as_ref()
            .map(|(from, _)| format!("{from} was renamed to {}", self.workspace))
    }
}

/// What a row or an entity of a renamed name corresponds to in the new name (D3): the re-keyed copy
/// that cites the row, or the entity of the same name there. `id` is None when no copy cites it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Counterpart {
    pub renamed_from: String,
    pub workspace: String,
    pub id: Option<String>,
}

impl Engine {
    /// Marks the cached rename decisions stale, after a write that can change one: a proposal or a
    /// verdict, a row citing another (a rename's copy is one), a re-key or migration, and the
    /// reproject a sync round ends with. Any other local row is later than every verdict in the log,
    /// so it sits in no decided rename's prefix and is no copy - while this node's clock does not
    /// step back behind a verdict it has already stamped. Called after the write commits, so a fold
    /// cached under the new epoch has read it.
    pub(crate) fn renames_moved(&self) {
        self.rename_epoch.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    }

    /// The log's rename decisions. A read with no overlay answers from the fold cached at the current
    /// rename epoch, so the cache never answers from before a local write that can change it. A
    /// decided rename stays decided on any longer log (I16) under two conditions this node keeps
    /// owed: no sync, whose rows carry another clock's HLCs and can land inside a prefix (the
    /// replicated case, Revisit when sync is in use), and a local clock that does not step back
    /// behind a verdict already stamped. Under them a stale cache can only lack a rename decided
    /// since; it never reads a decided one undecided.
    pub(crate) fn rename_decisions(&self, cx: &ReadCtx) -> Result<Renames, StoreError> {
        if cx.overlay.is_some() {
            return self.rename_fold(cx);
        }
        let cache = || self.renames.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let epoch = self.rename_epoch.load(std::sync::atomic::Ordering::SeqCst);
        if let Some((_, renames)) = cache().as_ref().filter(|(at, _)| *at == epoch) {
            return Ok(renames.clone());
        }
        // Folded without the lock held, so a fold that meets a rename's merge can read it again.
        let renames = self.rename_fold(cx)?;
        *cache() = Some((epoch, renames.clone()));
        Ok(renames)
    }

    /// The names that carry a decided rename's marker, each with its new name and the rename's id.
    pub fn renamed_workspaces(&self) -> Result<BTreeMap<String, (String, String)>, StoreError> {
        Ok(self.rename_decisions(&ReadCtx::default())?.markers)
    }

    /// The one resolution of a workspace name every surface uses (D3, D4): a name carrying a decided
    /// rename's marker resolves to its new name, one hop (no chain forms, D5); any other to itself.
    pub fn resolve_workspace(&self, workspace: &str) -> Result<WorkspaceName, StoreError> {
        let given = workspace.trim();
        Ok(match self.rename_decisions(&ReadCtx::default())?.markers.remove(given) {
            Some((to, id)) => WorkspaceName { workspace: to, renamed: Some((given.into(), id)) },
            None => WorkspaceName { workspace: workspace.into(), renamed: None },
        })
    }

    /// The workspace a write naming `workspace` lands in (D4): its new name when it was renamed, so
    /// the content address is computed there. The rename act and verdicts do not come through here.
    pub(crate) fn written_in(&self, workspace: String) -> Result<String, StoreError> {
        Ok(self.resolve_workspace(&workspace)?.workspace)
    }

    /// The workspace list as `supragnosis://workspaces` and the viewer give it (D3): each name that
    /// holds knowledge, and a renamed one as `{name, renamed_to, proposal}`, so nothing is hidden (P3).
    pub fn workspace_list(&self) -> Result<Vec<serde_json::Value>, StoreError> {
        let renames = self.rename_decisions(&ReadCtx::default())?;
        Ok(self
            .workspaces()?
            .into_iter()
            .map(|w| match renames.markers.get(&w) {
                // `renamed_at` is the deciding verdict's time in ms, which b's "also a, renamed
                // <day>" line reads (D8).
                Some((to, id)) => serde_json::json!({
                    "name": w, "renamed_to": to, "proposal": id,
                    "renamed_at": renames.decided.get(id).map(|(_, hlc)| hlc.wall),
                }),
                None => w.into(),
            })
            .collect())
    }

    /// The workspaces that hold knowledge, less the renamed ones: the names to suggest writing in.
    pub fn live_workspaces(&self) -> Result<Vec<String>, StoreError> {
        let markers = self.renamed_workspaces()?;
        Ok(self.workspaces()?.into_iter().filter(|w| !markers.contains_key(w)).collect())
    }

    /// A by-id read in `workspace` that found nothing, read again in its new name when it was
    /// renamed (D3): a proposal a write naming the old name filed in the new one. The old name is
    /// read first, so its own proposals, the rename among them, stay readable by it.
    pub(crate) fn or_in_new_name<T>(
        &self,
        workspace: Option<&str>,
        read: impl Fn(Option<&str>) -> Result<Option<T>, StoreError>,
    ) -> Result<Option<T>, StoreError> {
        if let found @ Some(_) = read(workspace)? {
            return Ok(found);
        }
        match workspace.map(|w| self.resolve_workspace(w)).transpose()? {
            Some(n) if n.renamed.is_some() => read(Some(&n.workspace)),
            _ => Ok(None),
        }
    }

    /// The scope a read naming `workspace` reads (D3): a renamed name's new one, every workspace
    /// when None.
    pub(crate) fn read_scope(&self, workspace: Option<&str>) -> Result<Option<String>, StoreError> {
        workspace.map(|w| self.resolve_workspace(w).map(|n| n.workspace)).transpose()
    }

    /// The names an all-workspaces read leaves out (D3): every marked name when `workspace` is None,
    /// none for a scoped read. Each of their rows has its copy in the new name.
    pub(crate) fn hidden_names(
        &self,
        workspace: Option<&str>,
    ) -> Result<HashSet<String>, StoreError> {
        if workspace.is_some() {
            return Ok(HashSet::new());
        }
        Ok(self.renamed_workspaces()?.into_keys().collect())
    }

    /// The entity rows a read sees: the store's, less a renamed name's in an all-workspaces read.
    pub(crate) fn entities_seen(&self, workspace: Option<&str>) -> Result<Vec<Entity>, StoreError> {
        let hidden = self.hidden_names(workspace)?;
        let mut rows = self.store.all_entities(workspace)?;
        if !hidden.is_empty() {
            rows.retain(|e| !e.provenance.iter().any(|p| hidden.contains(&p.workspace)));
        }
        Ok(rows)
    }

    /// The relation rows a read sees, as [`Engine::entities_seen`] reads entities.
    pub(crate) fn relations_seen(
        &self,
        workspace: Option<&str>,
    ) -> Result<Vec<Relation>, StoreError> {
        let hidden = self.hidden_names(workspace)?;
        let mut rows = self.store.all_relations(workspace)?;
        if !hidden.is_empty() {
            rows.retain(|r| !hidden.contains(&r.provenance.workspace));
        }
        Ok(rows)
    }

    /// The first `limit` hits that are not of a name in `hidden`, in their order.
    pub(crate) fn seen_hits(
        &self,
        hits: Vec<SearchHit>,
        hidden: &HashSet<String>,
        limit: usize,
    ) -> Result<Vec<SearchHit>, StoreError> {
        if hidden.is_empty() {
            return Ok(hits);
        }
        let mut kept = Vec::with_capacity(limit);
        for hit in hits {
            let gone = match hit.kind {
                SearchHitKind::Observation => self
                    .store
                    .get_observation(&hit.id)?
                    .is_some_and(|o| hidden.contains(o.workspace())),
                SearchHitKind::Entity => self
                    .store
                    .get_entity(&hit.id)?
                    .is_some_and(|e| e.provenance.iter().any(|p| hidden.contains(&p.workspace))),
            };
            if !gone && kept.len() < limit {
                kept.push(hit);
            }
        }
        Ok(kept)
    }

    /// The counterpart in the new name of an observation or entity id of a renamed name (D3), or
    /// None when the id is neither, or its workspace carries no marker.
    pub fn counterpart(&self, id: &str) -> Result<Option<Counterpart>, StoreError> {
        let markers = self.renamed_workspaces()?;
        if markers.is_empty() {
            return Ok(None);
        }
        if let Some(obs) = self.store.get_observation(id)? {
            let Some((to, _)) = markers.get(obs.workspace()) else {
                return Ok(None);
            };
            let copy = self
                .store
                .all_observations(Some(to))?
                .into_iter()
                .find(|o| o.derived_from.iter().any(|d| d == id) && o.content == obs.content);
            return Ok(Some(Counterpart {
                renamed_from: obs.workspace().into(),
                workspace: to.clone(),
                id: copy.map(|o| o.id),
            }));
        }
        let Some(entity) = self.store.get_entity(id)? else {
            return Ok(None);
        };
        let Some(from) = entity.provenance.first().map(|p| p.workspace.clone()) else {
            return Ok(None);
        };
        Ok(markers.get(&from).map(|(to, _)| Counterpart {
            id: Some(Entity::make_id(to, &entity.canonical_name)),
            renamed_from: from,
            workspace: to.clone(),
        }))
    }

    /// Refuses an act that names an id of a renamed name (D4): redirected, it would go nowhere
    /// visible or read Blocked in the new name, so it says which id to act on there.
    pub(crate) fn refuse_renamed_ids(&self, targets: &[String]) -> Result<(), ObserveError> {
        for id in targets {
            if let Some(c) = self.counterpart(id)? {
                let (from, to) = (&c.renamed_from, &c.workspace);
                return Err(ObserveError::Invalid(match c.id {
                    Some(cp) => format!("{id} was renamed with {from} - act on {cp} in {to}"),
                    // A proposal or verdict row is not copied (D2): it stays in the old name.
                    None => format!(
                        "{id} stays in {from}, which was renamed to {to}, and has no copy there - \
                         act on the ids of {to} instead"
                    ),
                }));
            }
        }
        Ok(())
    }

    /// Every rename the log decides, in the order of its deciding verdict's HLC, and the markers they
    /// leave: a workspace's marker is the `into` of its latest decided rename, none after an undo.
    /// A merge counts when it is stamped and cast at the console in its proposal's workspace, its
    /// payload passes, and for a rename (not an undo) the conditions hold at the log prefix before
    /// the verdict (D1): those read rows, proposals and markers no later event can add to, so a
    /// decided rename never turns back (I16).
    fn rename_fold(&self, cx: &ReadCtx) -> Result<Renames, StoreError> {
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

    /// What the Rename dialog shows before the act (D2): the dry run's counts, and every check the
    /// act would refuse on, each its own sentence - the courtesies, or when none refuses, the prefix
    /// conditions. Rename is enabled when `refusals` is empty. Writes nothing.
    pub fn rename_preview(
        &self,
        from: &str,
        to: &str,
        shared: &[String],
    ) -> Result<RenamePreview, StoreError> {
        let (from, to) = (from.trim(), to.trim());
        let undo = from == to;
        let mut refusals = self.rename_courtesies(from, to, shared);
        let mut rekey = RekeyReport::default();
        if refusals.is_empty() {
            refusals = self.rename_conditions(from, to, &ReadCtx::default())?;
            if !undo && refusals.is_empty() {
                rekey = self.rekey_locked(from, to, true)?;
            }
        }
        Ok(RenamePreview { workspace: from.into(), into: to.into(), undo, rekey, refusals })
    }

    /// The act's courtesies: what it refuses on the names and this node's config alone, which the
    /// fold never reads (P16).
    fn rename_courtesies(&self, from: &str, to: &str, shared: &[String]) -> Vec<String> {
        if from.is_empty() || to.is_empty() {
            return vec!["a rename names the workspace and its new name".into()];
        }
        let mut out = Vec::new();
        for name in if from == to { vec![from] } else { vec![from, to] } {
            if supragnosis_core::names_all_workspaces(name) {
                let instead =
                    if name == from { " - re-key it into a named workspace first" } else { "" };
                out.push(format!(
                    "'{name}' is not renamed, or renamed into: every surface reads it as all \
                     workspaces, not as one{instead}"
                ));
            } else if name == self.default_workspace {
                out.push(format!(
                    "{name} is not renamed, or renamed into: it is the node's default workspace, \
                     where every write that names none lands - rename another workspace"
                ));
            }
        }
        if shared.iter().any(|w| w == from) != shared.iter().any(|w| w == to) {
            out.push(format!(
                "{from} and {to} are shared differently (share_workspaces): a rename would move \
                 knowledge between a shared and an unshared name - share both or neither first"
            ));
        }
        out
    }

    /// The conditions the log sets on the act (D5): an undo needs a rename to undo; a rename, no
    /// chain, a target nothing may be copied into, and no open proposal or decided merge in `from`.
    fn rename_conditions(
        &self,
        from: &str,
        to: &str,
        cx: &ReadCtx,
    ) -> Result<Vec<String>, StoreError> {
        let renames = self.rename_decisions(cx)?;
        if from == to {
            return Ok(if renames.markers.contains_key(from) {
                Vec::new()
            } else {
                vec![format!("{from} is not renamed, so there is nothing to undo")]
            });
        }
        let rows = self.log(Some(from), cx)?;
        let rows: Vec<&Observation> = rows.iter().collect();
        let mut failures = marker_failures(from, to, &renames.markers);
        if !renames.markers.contains_key(to) {
            if let Some(why) = renames.copy_refusal(to) {
                failures.push(format!("{why}, so nothing is renamed into it"));
            }
        }
        failures.extend(self.rename_proposal_failures(&rows, from, to, "", &renames, cx)?);
        Ok(failures)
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
        if let Some(why) = self.rename_courtesies(from, to, shared).into_iter().next() {
            return refuse(why);
        }
        let _write = self.write_guard.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let cx = &ReadCtx::default();
        let failures = self.rename_conditions(from, to, cx)?;
        if !failures.is_empty() {
            return refuse(if undo {
                failures.join("; ")
            } else {
                format!("{from} cannot be renamed: {}", failures.join("; "))
            });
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
