// --- Trust and contest on the map (docs/design-system.md Section 5, U2 and U3) -------------------
// The ring is the node's trust_tier: the highest EFFECTIVE tier among the observations supporting it,
// receiver-evaluated (resolution.md Section 3) - the trust of its best support, not of its winning
// value. When the loaded scope has one tier the map draws no ring and the legend says which, as the
// inspector's scope line does; otherwise every node shows its tier and Agent, the default, is no ring.
const TIER_NAME = { unverified: word("tierUnverified"), agent_extracted: word("tierAgent"), host_signed: word("tierHostSigned"), human_confirmed: word("tierHumanConfirmed") };
// What each tier means, said of a source (Section 29.2); under the Trust legend and in the ask.
const TIER_MEANS = {
  human_confirmed: word("meansHumanConfirmed"),
  host_signed: word("meansHostSigned"),
  agent_extracted: word("meansAgent"),
  unverified: word("meansUnverified"),
};
// A tier as a person reads it: the Trust legend's name, never the identifier (Section 9, U17). A tier
// this page does not know keeps its identifier, so a new one still says something.
function tierName(t) { return TIER_NAME[String(t)] || String(t); }
let trustUniform = null;     // the one tier of the loaded scope, or null when tiers differ

function noteTrustAndContest() {
  const tiers = new Set(nodes.map(n => n.trust_tier));
  trustUniform = nodes.length && tiers.size === 1 ? [...tiers][0] : null;
  contestedCount = nodes.reduce((k, n) => k + (n.contested ? 1 : 0), 0);
  renderTrustLegend();
  renderSaidLegend();
  renderTierNote();
}
let trustMeansOpen = false;   // the disclosure survives the legend's redraw
// Said (Section 29.19): a window of time dims every entity not said in it, as a dimmed tier does.
const SAID_WINDOWS = [["any", word("saidAny")], ["today", word("saidToday")], ["week", word("saidWeek")], ["visit", word("saidVisit")]];
const SAID_BEFORE = { today: word("beforeToday"), week: word("beforeWeek"), visit: word("beforeVisit") };
let saidWin = "any";
// Where the chosen window starts, or null when it has none here (no earlier visit).
function saidSince(win = saidWin) {
  if (win === "today") { const d = new Date(); d.setHours(0, 0, 0, 0); return d.getTime(); }
  if (win === "week") return Date.now() - 7 * 24 * 3600 * 1000;
  if (win === "visit") return visitSince(currentWs() || "");
  return null;
}
function saidOut(n) {
  if (saidWin === "any") return false;
  const since = saidSince();
  return since !== null && !((n.last_said || 0) >= since);
}
function renderSaidLegend() {
  const host = document.getElementById("legendSaid");
  if (!host) return;
  host.innerHTML = "";
  const drawn = nodes.filter(n => !typeOff.has(n.type));
  for (const [win, label] of SAID_WINDOWS) {
    const since = win === "any" ? 0 : saidSince(win);
    const el = document.createElement("button");
    el.type = "button";
    el.className = "tlg" + (saidWin === win ? " on" : "");
    el.append(document.createTextNode(label));
    const n = document.createElement("span"); n.className = "n";
    if (since === null) {
      n.textContent = word("noEarlierVisit");
      el.setAttribute("aria-disabled", "true");
    } else n.textContent = String(drawn.filter(x => win === "any" || (x.last_said || 0) >= since).length);
    el.append(n);
    el.onclick = () => {
      if (el.getAttribute("aria-disabled") === "true") return;
      saidWin = win; renderSaidLegend(); renderStats(); requestFrame();
    };
    host.appendChild(el);
  }
  radioGroup(host, word("said"));
}
// The last visit (Section 29.19): a visit ends after half an hour with the
// page unseen, and the last visit to a scope is when this browser last showed it before this visit,
// kept per node and scope so a reload in the middle of a visit keeps it.
const VISIT_GAP = 30 * 60 * 1000;
let visit = null;   // { seen, last: {scope: ms}, since: {scope: ms | null} }
function visitKey() { return surfaceNode ? "supra.visit." + surfaceNode : null; }
function loadVisit() {
  const key = visitKey();
  if (!key) return;
  let v = null;
  try { v = JSON.parse(localStorage.getItem(key) || "null"); } catch (_) { v = null; }
  const now = Date.now();
  if (!v || typeof v !== "object" || !(now - (v.seen || 0) < VISIT_GAP)) v = { seen: now, last: (v && v.last) || {}, since: {} };
  visit = v;
  visitSince(currentWs() || "");
  markSeen();
}
function visitSince(scope) {
  if (!visit) return null;
  if (!(scope in visit.since)) visit.since[scope] = typeof visit.last[scope] === "number" ? visit.last[scope] : null;
  return visit.since[scope];
}
function markSeen() {
  const key = visitKey();
  if (!visit || !key || document.hidden) return;
  const now = Date.now();
  if (now - visit.seen >= VISIT_GAP) visit.since = {};   // back after a while: a new visit
  visitSince(currentWs() || "");
  visit.seen = now;
  visit.last[currentWs() || ""] = now;
  try { localStorage.setItem(key, JSON.stringify(visit)); } catch (_) { /* private mode */ }
}
document.addEventListener("visibilitychange", () => { if (document.hidden) { if (visit) { visit.seen = Date.now(); try { localStorage.setItem(visitKey(), JSON.stringify(visit)); } catch (_) { /* private mode */ } } } else markSeen(); });
// The windows move every minute while the page is open.
setInterval(() => { markSeen(); if (saidWin !== "any") { renderSaidLegend(); renderStats(); requestFrame(); } }, 60 * 1000);
function renderTrustLegend() {
  const host = document.getElementById("legendTrust");
  if (!host) return;
  host.textContent = "";
  // Where the scope has one tier there is nothing to filter: the entries stay a key. Otherwise each
  // is a toggle with its count, and switching one off dims its entities (D5, Section 29.9).
  // An empty scope has nothing to filter either.
  const count = {};
  for (const n of nodes) count[n.trust_tier] = (count[n.trust_tier] || 0) + 1;
  const filters = !trustUniform && nodes.length > 0;
  for (const t of ["unverified", "agent_extracted", "host_signed", "human_confirmed"]) {
    const off = !!trustUniform && trustUniform !== t;
    const el = document.createElement(filters ? "button" : "span");
    const sw = document.createElement("span"); sw.className = "tsw t-" + t;
    el.append(sw, document.createTextNode(TIER_NAME[t]));
    if (!filters) {
      el.className = "tlg" + (off ? " off" : "");
      if (off) {
        const none = document.createElement("span"); none.className = "sr-only"; none.textContent = ", " + word("noneHere");
        el.append(none);
      }
    } else {
      el.type = "button";
      el.className = "tlg toggle" + (trustOff.has(t) ? " dim" : "");
      // A tier the scope does not hold is disabled and says so where its count would be.
      const n = document.createElement("span"); n.className = "n"; n.textContent = count[t] ? String(count[t]) : word("noneHere");
      el.append(n);
      if (!count[t]) el.disabled = true;
      else {
        setPressed(el, !trustOff.has(t));
        if (trustOff.has(t)) el.appendChild(icon("eye-off"));
        el.onclick = () => {
          if (trustOff.has(t)) trustOff.delete(t); else trustOff.add(t);
          renderTrustLegend(); renderStats(); requestFrame();
        };
      }
    }
    host.appendChild(el);
  }
  const note = document.createElement("div");
  note.className = "tnote";
  note.textContent = trustUniform
    ? word("allHereNoRing", { tier: TIER_NAME[trustUniform] })
    : word("ringIs");
  host.appendChild(note);
  // What each tier means, where trust is decided (Section 29.2) - a tooltip cannot carry it (U25).
  const means = document.createElement("details");
  means.className = "tmeans";
  means.open = trustMeansOpen;
  const sum = document.createElement("summary");
  sum.append(icon("chevron-right"), document.createTextNode(word("whatTheseMean")));
  means.appendChild(sum);
  for (const t of ["human_confirmed", "host_signed", "agent_extracted", "unverified"]) {
    const line = document.createElement("div");
    line.className = "tmean";
    const b = document.createElement("b");
    b.textContent = TIER_NAME[t];
    line.append(b, document.createTextNode(" " + TIER_MEANS[t]));
    means.appendChild(line);
  }
  means.addEventListener("toggle", () => { trustMeansOpen = means.open; });
  host.appendChild(means);
}
// With the left panel closed the Trust legend is out of sight, so the status bar says what it would
// when the map draws no ring: the scope's one tier (U2).
function renderTierNote() {
  const el = document.getElementById("tierNote");
  if (!el) return;
  const show = !!trustUniform && !dockLEl.classList.contains("on");
  el.hidden = !show;
  el.textContent = show ? word("allHere", { tier: TIER_NAME[trustUniform] }) : "";
}
function trustRing(n, r) {
  const t = trustUniform ? null : n.trust_tier;
  if (!t || t === "agent_extracted") return;
  bulk.beginPath(); bulk.arc(n.x, n.y, r + 3.5, 0, 7);
  // Told by weight, not by dash (Section 5): the more support, the heavier the ring.
  if (t === "unverified") { bulk.lineWidth = 1/cam.s; bulk.strokeStyle = OTHER; }
  else if (t === "host_signed") { bulk.lineWidth = 1.6/cam.s; bulk.strokeStyle = INK; }
  else if (FORCED_COLORS.matches) { bulk.lineWidth = 4.8/cam.s; bulk.strokeStyle = INK; }
  else { bulk.lineWidth = 2.4/cam.s; bulk.strokeStyle = EDGE_HI; }
  bulk.stroke();
}

// The graph and the hypergraph the page holds, by their address and ETag (design-system.md Section
// 27.3, U33). A poll asks with the tag, and an unchanged answer, a 304, leaves the map as it is:
// nothing is parsed or applied. Only the tag of what the page holds is kept, so another workspace's
// address is never asked with it.
const heldGraph = { url: "", tag: "" }, heldHyper = { url: "", tag: "" };
function askedWith(held, url) {
  return { cache: "no-store", headers: held.url === url && held.tag ? { "If-None-Match": held.tag } : {} };
}
function hold(held, url, r) { held.url = url; held.tag = r.headers.get("ETag") || ""; }
async function poll() {
  const ws = wsInput.value.trim();
  const url = "/api/graph" + (ws ? "?workspace=" + encodeURIComponent(ws) : "");
  try {
    const r = await fetch(url, askedWith(heldGraph, url));
    if (r.status === 304) heardBack();
    else {
      if (!r.ok) { sayLate(word("serverAnswered", { status: r.status })); return; }
      const g = await r.json();
      if (g.error) { sayLate(g.error); return; }
      await commonTypesRead;   // answered once, beside the first graph read (Section 29.9)
      applyGraph(g);
      hold(heldGraph, url, r);
    }
    // Hyperedges (second-order structure) are fetched whenever the hull force or overlay needs them
    // (the force is on by default, suppressed only in group mode); otherwise cleared. As an auxiliary
    // channel, a failure still keeps the graph rendering (Principle 21: observability is optional).
    if (hyperMode || (hullForce && !clusterMode)) {
      try {
        const hurl = "/api/hypergraph" + (ws ? "?workspace=" + encodeURIComponent(ws) : "");
        const hr = await fetch(hurl, askedWith(heldHyper, hurl));
        if (hr.status !== 304 && hr.ok) {
          const hg = await hr.json();
          if (!hg.error) {
            hyperedges = hg.hyperedges || [];
            showStats(currentWs());
            hold(heldHyper, hurl, hr);
            layoutGraph();
          }
        }
      } catch (e) { /* hull is auxiliary - the graph stays as-is */ }
    } else { hyperedges = []; heldHyper.url = heldHyper.tag = ""; }
    // Keep the type glossary + curation + proposals + log panels current (no-op while closed). The
    // log refreshes here too, so an observe event (which routes through poll) also refreshes it.
    refreshGlossary();
    refreshCuration();
    refreshProposals();
    refreshLog();
    refreshStrip();
  } catch (e) { sayLate(word("serverSilent")); }
}

function currentWs() { return wsInput.value.trim(); }
// Clean workspace transition: reset per-workspace view state, raise the loader immediately (no
// flash of the old layout under a stale camera), and treat the new graph like a fresh load - the
// reveal ends with an auto-fit, so switching workspaces always lands framed and zoomed sensibly.
// Reflect the selected workspace in the URL (?workspace=...) - shareable, bookmarkable, and it
// survives a reload. Empty (the node default) keeps the URL clean; "*" (all) is kept as-is.
// The address holds the place: the scope and the selected entity (Section 29.4). A page opened on an
// entity keeps that id until the graph that holds it arrives.
function syncUrlWorkspace() {
  const ws = wsInput.value.trim();
  const url = new URL(location.href);
  if (ws) url.searchParams.set("workspace", ws);
  else url.searchParams.delete("workspace");
  const entity = focus ? focus.id : linkedEntity;
  if (entity) url.searchParams.set("entity", entity);
  else url.searchParams.delete("entity");
  history.replaceState(null, "", url);
}

function beginWorkspaceTransition() {
  workSet = null;        // a working set belongs to the scope it was made in (Section 29.11)
  saveLayout();          // the scope being left, under its own key
  layoutFresh = true;    // the next graph reads the new scope's
  heldGraph.url = heldGraph.tag = heldHyper.url = heldHyper.tag = "";   // the next poll fetches in full
  heldLog.url = heldLog.tag = ""; logLimit = LOG_ROWS;
  syncUrlWorkspace();
  focus = null; hover = null; renderDetail(null);
  proposalSel = null;
  if (reviewPreview) endPreview();
  pulses.clear();
  settling = true;
  needFit = true;
  userMoved = false;
  wake(1);
}

// The scope in use is always a selected chip (design-system.md Section 6). The node default is
// addressed as "" and named by its nodes, so its chip is the one its nodes' workspace names, or a
// "default" chip while it holds nothing.
function chipIsCurrent(ws) {
  const cur = currentWs();
  if (ws === cur) return true;
  return cur === "" && ((!!defaultWs && ws === defaultWs) || (nodes.length > 0 && nodes[0].workspace === ws));
}
function renderChipsActive() {
  chipBar.querySelectorAll(".chip").forEach(c => c.classList.toggle("on", chipIsCurrent(c.dataset.ws)));
  radioGroup(chipBar, word("workspace"));
  renderWsRename();
  syncSearchScope();
}
// The search field's placeholder tells the person what scope the query will run in.
function syncSearchScope() {
  const cur = currentWs();
  let ph;
  if (cur === "*" || cur === "all") ph = word("searchAll");
  else ph = word("searchIn", { ws: cur || defaultName() });
  searchEl.placeholder = ph;
  // The placeholder goes when the person types, so the field's name says the scope too.
  searchEl.setAttribute("aria-label", ph);
}
async function loadWorkspaces() {
  try {
    const r = await fetch("/api/workspaces", { cache: "no-store" });
    if (!r.ok) return;
    // A renamed name is an object and no chip of its own; b's line names it (workspace-rename.md D8).
    const all = await r.json();
    const list = all.filter(w => typeof w === "string");
    wsRenamed = all.filter(w => w && typeof w === "object");
    wsListed = list;
    const cur = currentWs();
    const mk = (label, val, cls) => {
      const c = document.createElement("button");
      c.type = "button";
      c.className = "chip" + (chipIsCurrent(val) ? " on" : "") + (cls ? " " + cls : "");
      c.dataset.ws = val; c.textContent = label;
      c.onclick = () => {
        openedAll = false;
        if (wsInput.value.trim() === val) return;
        wsInput.value = val; beginWorkspaceTransition(); renderChipsActive(); poll();
      };
      return c;
    };
    // A panel heading like the ones below it (docs/design-system.md Section 4).
    const lbl = document.createElement("div"); lbl.className = "rsec wshead"; lbl.textContent = word("workspace");
    const named = list.some(w => chipIsCurrent(w));
    // A workspace the address names and the list does not still shows its chip, selected and muted
    // (Section 29.9): the page is in that scope, and nothing is filed under it.
    const unlisted = wsUnlisted(cur) ? [mk(cur, cur, "unlisted")] : [];
    const chips = [mk(word("all"), "*"), ...(cur === "" && !named ? [mk(defaultName(), "")] : []), ...list.map(w => mk(w, w)), ...unlisted];
    const note = [];
    if (openedAll && (cur === "*" || cur === "all")) {
      const n = document.createElement("div"); n.className = "wsnote";
      n.textContent = openedHeld ? word("showingAllHolds", { ws: defaultName(), d: openedHeld.d, t: openedHeld.t })
        : word("showingAllEmpty", { ws: defaultName() });
      note.push(n);
    }
    chipBar.replaceChildren(lbl, ...chips, ...note);
    radioGroup(chipBar, word("workspace"));   // one scope at a time (Section 4)
    renderWsRename();
  } catch (e) { /* server not up - retry next cycle */ }
}

// --- Rename a workspace (docs/workspace-rename.md D8) ---------------------------------------------
// With one workspace chosen, Rename... opens the dialog; under b, each name renamed into it reads
// "also a, renamed <day>" with Undo rename. The node default is not offered: D5 refuses it.
let wsRenamed = [];   // the renamed names, {name, renamed_to, proposal, renamed_at}
const wsRenameEl = document.getElementById("wsrename");
function renderWsRename() {
  const cur = currentWs();
  if (!cur || cur === "*" || cur === "all" || cur === defaultName() || wsRenamed.some(w => w.name === cur)) { wsRenameEl.replaceChildren(); return; }
  const day = ms => ms ? new Date(ms).toLocaleDateString(LANG) : "";
  wsRenameEl.innerHTML = html`${[
    ...wsRenamed.filter(w => w.renamed_to === cur).map(w => html`<div class="also"><span>${word(w.renamed_at ? "alsoRenamed" : "alsoRenamedUndated", { name: w.name, day: day(w.renamed_at) })}</span><button type="button" class="linkish" data-unrename="${w.name}">${word("undoRename")}</button></div>`),
    html`<button type="button" class="linkish" data-rename="1">${word("renameOpen")}</button>`]}`;
  wsRenameEl.querySelector("[data-rename]").onclick = () => openRename(cur, false);
  wsRenameEl.querySelectorAll("[data-unrename]").forEach(b => { b.onclick = () => openRename(b.dataset.unrename, true); });
}
const renameDlg = document.getElementById("renameDlg");
const renameInto = document.getElementById("renameInto"), renameGo = document.getElementById("renameGo");
let renameAsk = null;   // {from, undo, into, preview, seq}
function openRename(from, undo) {
  renameAsk = { from, undo, into: undo ? from : "", preview: null, seq: 0 };
  document.getElementById("renameTitle").textContent = word(undo ? "undoRenameOf" : "renameOf", { name: from });
  document.getElementById("renameField").hidden = undo;
  renameInto.value = "";
  document.getElementById("renameNames").innerHTML = html`${(wsListed || []).filter(w => w !== from).map(w => html`<option value="${w}"></option>`)}`;
  renameGo.textContent = word(undo ? "undoRename" : "renameAct");
  drawRename();
  if (!renameDlg.open) renameDlg.showModal();
  (undo ? document.getElementById("renameCancel") : renameInto).focus();
  if (undo) readRenamePreview();
}
// The preview's counts in sentences, then each refusal as the server wrote it (docs/i18n.md Section 5).
function drawRename() {
  const a = renameAsk, p = a.preview, says = [];
  if (a.undo) says.push(html`<p>${word("undoStays", { a: a.from, b: (wsRenamed.find(w => w.name === a.from) || {}).renamed_to || "" })}</p>`, html`<p>${word("undoAfter", { a: a.from })}</p>`);
  if (p && p.error) says.push(html`<p class="cbad">${p.error}</p>`);
  else if (p && p.refusals.length) {
    // What refuses it, each as the server wrote it (docs/i18n.md Section 5); the counts would mislead.
    says.push(html`<p>${word("renameRefused")}</p>`, html`<div class="refusals">${p.refusals.map(r => html`<p class="cbad">${r}</p>`)}</div>`);
  } else if (p && !a.undo) {
    const k = p.rekey, v = { a: p.workspace, b: p.into };
    says.push(html`<p>${word("renameMoves", { ...v, n: String(k.moved) })}</p>`);
    if (k.already) says.push(html`<p>${word("renameAlready", { ...v, n: String(k.already) })}</p>`);
    if (k.skipped_proposal_events) says.push(html`<p>${word("renameProposalsStay", { ...v, n: String(k.skipped_proposal_events) })}</p>`);
    if (k.promotions_left_behind) says.push(html`<p>${word("renamePromotionsStay", { ...v, n: String(k.promotions_left_behind) })}</p>`);
    says.push(html`<p>${word("renameAfter", v)}</p>`);
  }
  document.getElementById("renameSays").innerHTML = html`${says}`;
  renameGo.disabled = !p || !!p.error || p.refusals.length > 0;
}
async function readRenamePreview() {
  const a = renameAsk, seq = ++a.seq;
  a.preview = null; drawRename();
  if (!a.into) return;
  const q = "?workspace=" + encodeURIComponent(a.from) + "&into=" + encodeURIComponent(a.into);
  let p;
  try {
    const r = await fetch("/api/rename/preview" + q, { cache: "no-store" });
    const j = await r.json().catch(() => ({}));
    p = r.ok ? j : { error: j.error || word("serverAnsweredStatus", { status: r.status }) };
  } catch (_) { p = { error: word("serverNotAnswering") }; }
  // A newer name was typed meanwhile: the answer is for another name, so it enables nothing.
  if (renameAsk !== a || seq !== a.seq || (p.into !== undefined && p.into !== a.into)) return;
  a.preview = p; drawRename();
}
let renameTyping = 0;
renameInto.addEventListener("input", () => {
  renameAsk.into = renameInto.value.trim(); renameAsk.preview = null; renameAsk.seq++; drawRename();
  clearTimeout(renameTyping); renameTyping = setTimeout(readRenamePreview, 300);   // one read per pause
});
renameInto.addEventListener("keydown", e => { if (e.key === "Enter" && !renameGo.disabled) { e.preventDefault(); renameGo.click(); } });
document.getElementById("renameCancel").onclick = () => renameDlg.close();
renameDlg.addEventListener("close", () => { const b = wsRenameEl.querySelector("[data-rename]"); if (b) b.focus(); });
// The act, then where things went, and the scope moves to the name the records are in now.
renameGo.onclick = async () => {
  const a = renameAsk, into = a.preview && a.preview.into;
  if (!into) return;
  renameGo.disabled = true;
  // The act names the name its preview was read for, never the field as it stands now.
  const q = "?workspace=" + encodeURIComponent(a.from) + "&into=" + encodeURIComponent(into);
  const r = await consoleWrite("/api/rename", q, null, null, null, true, "POST");
  if (!r.ok) { a.preview = { error: r.why }; drawRename(); return; }
  renameDlg.close();
  const k = r.body.rekey || {}, to = into;
  toast("ok", word(a.undo ? "unrenamedTitle" : "renamedTitle", { a: a.from, b: into }),
    a.undo ? null : word("renamedWhere", { b: into, n: String(k.moved || 0), m: String(k.already || 0) }));
  openedAll = false;
  wsInput.value = to; beginWorkspaceTransition(); renderChipsActive(); loadWorkspaces(); poll();
};

// An empty workspace says it is empty, not that knowledge is missing (docs/onboarding.md Section 7):
// what fills it, and the workspaces that hold knowledge, each with its count, one click away. The
// counts are read across every workspace at most every 30 seconds, and only while this shows.
let wsCounts = null, wsCountsAt = 0;
let wsListed = null;     // the workspaces the node lists, as /api/workspaces last said
function wsUnlisted(cur) { return !!(wsListed && cur && cur !== "*" && cur !== "all" && !wsListed.includes(cur)); }
let firstView = new URLSearchParams(location.search).get("workspace") === null;   // the address named no scope
let openedAll = false;   // the page opened on All because the default was empty - said beside the chips
let openedHeld = null;   // { d, t } when it opened on All because the default held at most half
let surfaceFirstView = null;   // { scope, default_holds, of } as /api/surface decided it
// The first view is where the knowledge is (Section 29.21): when the address names no scope, the page
// opens once, before its first draw, where /api/surface says - All when other workspaces hold
// entities and the default holds at most half of them. No answer keeps the default.
function decideFirstView() {
  const v = surfaceFirstView;
  if (!firstView || currentWs() !== "" || !v || v.scope !== "all") return;
  const d = v.default_holds, t = v.of;
  firstView = false; openedAll = true; openedHeld = d ? { d, t } : null;
  wsInput.value = "*"; renderChipsActive();
}
async function anyEntry(ws) {
  const r = await fetch("/api/observations?limit=1" + (ws ? "&workspace=" + encodeURIComponent(ws) : ""), { cache: "no-store" });
  if (!r.ok) throw new Error("status " + r.status);
  const l = await r.json();
  return Array.isArray(l) && l.length > 0;
}
async function refreshEmpty() {
  const scopeNow = currentWs();
  if (entriesOf !== scopeNow) wsCountsAt = 0;   // a new scope asks again at once
  if (Date.now() - wsCountsAt > 30000) {
    wsCountsAt = Date.now();
    try {
      const r = await fetch("/api/graph?workspace=*", { cache: "no-store" });
      if (r.ok) {
        const counts = {};
        for (const n of (await r.json()).nodes || []) counts[n.workspace] = (counts[n.workspace] || 0) + 1;
        wsCounts = counts;
      }
    } catch (_) { /* the daemon is not answering - the sentence stands without the list */ }
    try {
      entriesOf = scopeNow;
      scopeEntries = await anyEntry(scopeNow);
      storeEntries = scopeEntries || await anyEntry("*");
    } catch (_) { scopeEntries = false; storeEntries = true; }   // unknown is not empty (P5): no Open Setup
    renderStats();
  }
  const cur = currentWs();
  const others = Object.entries(wsCounts || {}).filter(([w]) => w !== cur).sort((a, b) => b[1] - a[1]);
  // The first view is where the knowledge is (design-system.md Section 6): when the address named no
  // scope and the node default holds nothing while other workspaces do, the page opens on All and
  // says so beside the chips. An empty default is the wrong scope, not an absence of knowledge (P5).
  if (firstView && cur === "" && others.length) {
    firstView = false; openedAll = true;
    wsInput.value = "*"; beginWorkspaceTransition(); renderChipsActive(); loadWorkspaces(); poll();
    return;
  }
  const line = (text, cls) => { const d = document.createElement("div"); d.className = cls; d.textContent = text; return d; };
  // A name the node does not list is said as such (Section 29.9).
  const unknown = wsUnlisted(cur);
  const kids = scopeEntries
    // Entries that name no entity are not an empty scope (P5): the Log holds them.
    ? [line(word("nothingOnMap"), "e-title"), line(word("entriesNameNoEntity"), "e-sub")]
    : [...(unknown ? [line(word("noWorkspaceCalled", { ws: cur }), "e-title")] : []),
      line(word("emptyTitle"), unknown ? "e-sub" : "e-title"),
      line(word(others.length ? "askOrPick" : "askToRemember"), "e-sub")];
  // The camera's idle buttons are described by the map's first sentence.
  kids[0].id = "emptyTitle";
  if (others.length) {
    const row = document.createElement("div");
    row.className = "e-ws";
    for (const [w, c] of others.slice(0, 8)) {
      const b = document.createElement("button");
      b.type = "button"; b.className = "chip"; b.textContent = w + " (" + c + ")";
      b.onclick = () => { wsInput.value = w; beginWorkspaceTransition(); renderChipsActive(); poll(); };
      row.append(b);
    }
    kids.push(row);
  }
  // In the app, a store with no entry leads back to Setup, which says what
  // to ask (Section 29.10). The shell gives its address; a browser has none and shows no button.
  if (window.supragnosisSetup && !storeEntries) {
    const b = document.createElement("button");
    b.type = "button"; b.className = "chip"; b.textContent = word("openSetup");
    b.onclick = () => { location.href = window.supragnosisSetup + "?from=" + encodeURIComponent(String(location.href).split("#")[0]); };
    const row = document.createElement("div"); row.className = "e-ws"; row.append(b);
    kids.push(row);
  }
  emptyEl.replaceChildren(...kids);
}

