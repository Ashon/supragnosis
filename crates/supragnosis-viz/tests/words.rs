//! docs/design-system.md U17: no line a person reads first spells a system identifier. These are
//! source tripwires over the viewer's script: a tier reaches the screen through `tierName`, never as
//! its identifier, and a proposal row the page cannot phrase says so in words.

mod support;
use support::{keys_of, says};

use std::fs;
use std::path::{Path, PathBuf};

const SCRIPT: &str = include_str!(concat!(env!("OUT_DIR"), "/viewer.src.js"));
const TIER_FIELDS: &[&str] = &["trust_tier", "effective_tier", "evaluated_tier"];

/// The files directly in `dir` whose extension is one of `exts`, by name.
fn files_in(dir: &Path, exts: &[&str]) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = fs::read_dir(dir)
        .unwrap_or_else(|e| panic!("{}: {e}", dir.display()))
        .map(|e| e.expect("a directory entry").path())
        .filter(|p| {
            p.is_file() && p.extension().and_then(|x| x.to_str()).is_some_and(|x| exts.contains(&x))
        })
        .collect();
    out.sort();
    out
}

/// The text of every `${...}` interpolation in `src`, nested ones included, brackets counted.
fn interpolations(src: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut rest = src;
    while let Some(at) = rest.find("${") {
        let body = &rest[at + 2..];
        let mut depth = 1;
        let mut end = body.len();
        for (i, c) in body.char_indices() {
            match c {
                '{' => depth += 1,
                '}' => {
                    depth -= 1;
                    if depth == 0 {
                        end = i;
                        break;
                    }
                }
                _ => {}
            }
        }
        out.push(&body[..end]);
        // Go on inside it: the viewer nests templates, `html\`${[html\`...${x}\`]}\``.
        rest = body;
    }
    out
}

#[test]
fn a_tier_is_named_never_spelled() {
    let mut raw = Vec::new();
    for expr in interpolations(SCRIPT) {
        let e = expr.trim();
        let bare = e.strip_prefix("String(").and_then(|e| e.strip_suffix(')')).unwrap_or(e);
        let last = bare.rsplit('.').next().unwrap_or(bare);
        if TIER_FIELDS.contains(&last) || bare == "tier" {
            raw.push(format!("${{{expr}}}"));
        }
    }
    // Nor is a tier's identifier joined into a string that is then drawn: `" -> " + String(tier)`.
    for field in TIER_FIELDS {
        for (at, _) in SCRIPT.match_indices(&format!("{field})")) {
            let Some(start) = SCRIPT[..at].rfind("String(") else {
                continue;
            };
            if SCRIPT[start + 7..at].contains(['(', ' ', ',']) {
                continue;
            }
            if SCRIPT[..start].trim_end().ends_with('+') {
                raw.push(SCRIPT[start..at + field.len() + 1].to_string());
            }
        }
    }
    assert!(
        raw.is_empty(),
        "a tier is drawn by its identifier, not tierName:\n  {}",
        raw.join("\n  ")
    );
    for (id, name) in [
        ("unverified", "Unverified"),
        ("agent_extracted", "Agent"),
        ("host_signed", "Host signed"),
        ("human_confirmed", "Human confirmed"),
    ] {
        let key = &keys_of(name)[0];
        assert!(
            SCRIPT.contains(&format!("{id}: word(\"{key}\")")),
            "TIER_NAME names {id} {name}"
        );
    }
}

/// A proposal row the page cannot phrase says so in words, and a target's name is never cut short.
#[test]
fn a_proposal_row_it_cannot_phrase_says_so() {
    let line = &SCRIPT[SCRIPT.find("function proposalLine(").expect("proposalLine")..];
    let line = &line[..line.find("\n}\n").expect("it closes")];
    assert!(says(line, "Something changed"));
    assert!(!line.contains("slice(0, 8)"), "a name is cut short");
}

/// The ids a one-line map of the viewer's script holds, each with the key of the entry that says it:
/// `const NAME = { id: "key", ... };`.
fn word_map(name: &str) -> Vec<(&'static str, &'static str)> {
    let def = format!("const {name} = {{ ");
    let at = SCRIPT.find(&def).unwrap_or_else(|| panic!("no map {name}")) + def.len();
    let line = SCRIPT[at..].lines().next().expect("a line");
    let body = line.strip_suffix(" };").unwrap_or_else(|| panic!("{name} is not on one line"));
    body.split(", ")
        .map(|pair| pair.split_once(": ").expect("id: \"key\""))
        .map(|(id, key)| (id, key.trim_matches('"')))
        .collect()
}

/// U17 and docs/i18n.md Section 5: the Log says every proposal event the server sends in the page's
/// words, looked up by its ids - a noun for every kind in `PROPOSAL_KINDS`, and what happened for
/// every event in `ProposalEventKind::ALL`, a verdict's for each decision in `VERDICT_DECISIONS` - so a
/// new kind or event cannot reach a page as "opened new_kind: 9f778c20". That each key is an entry
/// with both languages is held by `the_viewers_words_hold_both_languages`.
#[test]
fn every_proposal_event_has_a_sentence() {
    use supragnosis_core::ProposalEventKind;
    use supragnosis_engine::{PROPOSAL_KINDS, VERDICT_DECISIONS};
    let (nouns, happened) = (word_map("NOUNS"), word_map("HAPPENED"));
    let has = |map: &[(&str, &str)], id: &str| map.iter().any(|(i, _)| *i == id);
    for kind in PROPOSAL_KINDS {
        assert!(has(&nouns, kind), "the Log has no noun for {kind}");
    }
    let mut events = Vec::new();
    for event in ProposalEventKind::ALL {
        let id = serde_json::to_value(event).expect("an event serializes");
        let id = id.as_str().expect("an event's id is a string").to_string();
        if event == ProposalEventKind::Verdict {
            events.extend(VERDICT_DECISIONS.iter().map(|d| format!("{id}_{d}")));
        } else {
            events.push(id);
        }
    }
    for id in &events {
        assert!(has(&happened, id), "the Log has no words for {id}");
    }
    // and only those, so a word no row can say does not wait in the table
    assert_eq!((nouns.len(), happened.len()), (PROPOSAL_KINDS.len(), events.len()));
    // the line looks an event up by the id built above
    let line = &SCRIPT[SCRIPT.find("function proposalLine(").expect("proposalLine")..];
    assert!(line.contains("p.event === \"verdict\" ? \"verdict_\" + p.decision : p.event"));
}

/// Every Log row says who and when under what happened: the tier by its name, the writer as the strip
/// names one, and the time once per minute; its mark is the ring the map draws for its tier. A
/// proposal event names no tier (eventTier): its record's tier is not who cast it.
#[test]
fn every_log_row_says_who_and_when() {
    let at = SCRIPT.find("function obsRowHtml(").expect("obsRowHtml");
    let row = &SCRIPT[at..at + SCRIPT[at..].find("\n}\n").expect("it closes")];
    for part in [
        "const tier = eventTier(o);",
        "tierName(tier)",
        "writerFor(a0)",
        "obsWhen(prev.observed_at) === when",
    ] {
        assert!(row.contains(part), "a Log row does not say {part}");
    }
    let at = SCRIPT.find("function tierDot(").expect("tierDot");
    let mark = &SCRIPT[at..at + SCRIPT[at..].find('\n').expect("one line")];
    assert!(
        mark.contains("class=\"tsw tmark t-"),
        "a row's tier mark is not the legend's ring"
    );
}

/// A source with its comments left out: `//` to the line's end where whitespace or the line's start
/// comes before it (so an address's `://` stays), `/* ... */`, and `<!-- ... -->`.
fn prose(src: &str) -> String {
    let mut out = String::with_capacity(src.len());
    let mut rest = src;
    loop {
        let block = rest.find("/*");
        let html = rest.find("<!--");
        let at = match (block, html) {
            (Some(b), Some(h)) => b.min(h),
            (Some(b), None) => b,
            (None, Some(h)) => h,
            (None, None) => break,
        };
        out.push_str(&rest[..at]);
        let close = if rest[at..].starts_with("/*") { "*/" } else { "-->" };
        rest = match rest[at..].find(close) {
            Some(end) => &rest[at + end + close.len()..],
            None => "",
        };
    }
    out.push_str(rest);
    out.lines()
        .map(|l| {
            let cut = l
                .match_indices("//")
                .find(|(i, _)| *i == 0 || l[..*i].ends_with(char::is_whitespace))
                .map(|(i, _)| i);
            match cut {
                Some(i) => &l[..i],
                None => l,
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// A Rust source without its `#[cfg(test)]` items: each runs from the attribute to the next line that
/// rustfmt starts with a closing `}` or `]` in the first column - a test module's end, or a test-only
/// list's.
fn without_tests(src: &str) -> String {
    let mut out = String::new();
    let mut rest = src;
    while let Some(at) = rest.find("#[cfg(test)]") {
        out.push_str(&rest[..at]);
        let item = &rest[at..];
        let end = ["\n}", "\n]"]
            .iter()
            .filter_map(|close| item.find(close).map(|i| i + close.len()))
            .min()
            .unwrap_or(item.len());
        rest = &item[end..];
    }
    out.push_str(rest);
    out
}

/// docs/design-system.md Section 9 and U17: a retired word does not come back. The table's left
/// column, as it was written, is looked for in every page's markup and script, the shell's lines and
/// Setup's sentences - the code before each file's tests, comments left out.
#[test]
fn no_retired_word_reaches_a_page() {
    let doc = include_str!("../../../docs/design-system.md");
    let at = doc.find("**Retired words**").expect("Section 9 lists the retired words");
    let table = &doc[at..];
    let table = &table[table.find("| Retired |").expect("its table")..];
    let retired: Vec<&str> = table
        .lines()
        .skip(2)
        .take_while(|l| l.starts_with('|'))
        .map(|l| l.trim_start_matches('|').split('|').next().unwrap_or("").trim())
        .filter(|w| !w.is_empty())
        .collect();
    assert!(retired.len() >= 20, "the table was not read: {retired:?}");
    // The sources are read from their directories, so a file added or moved is read without a list
    // to keep: the viewer's markup and the parts its script is joined from, the app's pages, scripts,
    // stylesheets and words, the shell's code but for its test modules (`#[cfg(test)] mod x;` in
    // main.rs), and every file of the viewer's server, whose refusals reach a notice - and Setup.
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let read = |p: &Path| fs::read_to_string(p).unwrap_or_else(|e| panic!("{}: {e}", p.display()));
    let main = read(&root.join("app/src/main.rs"));
    let test_mods: Vec<String> = main
        .split("#[cfg(test)]\nmod ")
        .skip(1)
        .filter_map(|rest| rest.split_once(';'))
        .map(|(name, _)| format!("{name}.rs"))
        .collect();
    assert!(!test_mods.is_empty(), "the app's test modules were not read from main.rs");
    let mut sources: Vec<(String, String)> = Vec::new();
    for (dir, exts, code) in [
        ("crates/supragnosis-viz/assets", &["html"][..], false),
        ("crates/supragnosis-viz/assets/viewer", &["js"][..], false),
        ("app/assets", &["html", "js", "css", "json"][..], false),
        ("app/src", &["rs"][..], true),
        ("crates/supragnosis-viz/src", &["rs"][..], true),
    ] {
        let files = files_in(&root.join(dir), exts);
        assert!(!files.is_empty(), "{dir} holds no {exts:?}");
        for f in files {
            let name = f.file_name().unwrap().to_string_lossy().to_string();
            if code && test_mods.contains(&name) {
                continue;
            }
            let text = if code { without_tests(&read(&f)) } else { read(&f) };
            sources.push((format!("{dir}/{name}"), text));
        }
    }
    let setup = "crates/supragnosis-cli/src/setup.rs";
    sources.push((setup.to_string(), without_tests(&read(&root.join(setup)))));
    let mut found = Vec::new();
    for (name, src) in sources {
        let text = prose(&src);
        for word in &retired {
            if text.contains(word) {
                found.push(format!("{name}: \"{word}\""));
            }
        }
    }
    assert!(found.is_empty(), "retired words are back on a page: {found:#?}");
}

/// docs/design-system.md Section 29.6 and U17: the map's passing activity is named and speaks in
/// sentences - no tool name, abbreviation or mode id - and the status bar's footprint says what
/// agents used, not a session's id.
#[test]
fn the_maps_activity_speaks_in_sentences() {
    let html = include_str!("../assets/viewer.html");
    assert!(html.contains(
        "<div id=\"log\" role=\"region\" data-t-label=\"activity\" aria-label=\"Activity\">"
    ));
    let at = SCRIPT.find("async function handleEvent(").expect("handleEvent");
    let handle = &SCRIPT[at..];
    let handle = &handle[..handle.find("\n}\n").expect("it closes")];
    let rows: Vec<&str> = handle
        .match_indices("logRow(")
        .map(|(i, _)| handle[i..].lines().next().unwrap_or(""))
        .collect();
    assert!(rows.len() >= 5, "the rows were not found: {rows:?}");
    for row in &rows {
        for spelled in ["<b>", " ent,", " rel ", "ev.mode", "get_entity", "ws ${", "&lt;-&gt;"] {
            assert!(!row.contains(spelled), "an activity row spells {spelled:?}: {row}");
        }
    }
    let body = |name: &str| {
        let at = SCRIPT.find(&format!("function {name}(")).unwrap_or_else(|| panic!("no {name}"));
        let f = &SCRIPT[at..];
        f[..f.find("\n}\n").expect("it closes")].to_string()
    };
    let all =
        [body("wroteSaid"), body("syncSaid"), body("activitySaid"), handle.to_string()].concat();
    for said in [
        "{actor} wrote {what} in {ws}",
        "{actor} searched \"{q}\" - {n} found",
        "{actor} looked up {name}",
        "{actor} followed {name}'s relations - {n} reached",
        "{who} sent {n} to {ws}",
        "{who} read {n} from {ws}",
    ] {
        assert!(says(&all, said), "the activity does not say {said}");
    }
    // Who acted is the app the local event names, else "An agent" (design-system.md Section 29.8).
    assert!(SCRIPT.contains("function actorOf(ev) { return ev.app || word(\"anAgent\"); }"));
    assert!(
        SCRIPT
            .contains("return a.app && mine ? word(\"appOn\", { app: a.app, machine }) : machine;"),
        "the who-line does not name the app"
    );
    assert!(says(handle, "Agents used {n} entities") && says(handle, "Agents used {n} entity"));
    assert!(handle.contains("word(footprint.size === 1 ? \"agentsUsedOne\" : \"agentsUsedN\""));
    assert!(!handle.contains("`session ${"), "the status bar names the session by its id");
}

/// docs/design-system.md Section 29.7 and U17: one who-line grammar - tier, writer, for whom, when -
/// from the attestation that wrote it, where "here" is a sync origin and never a host name, and the
/// card resolves every id: Cited first, the act that set its tier, Derived from and Open in Review.
#[test]
fn a_who_line_names_the_writer_apart_from_whom_it_wrote_for() {
    let body = |name: &str| {
        let at = SCRIPT.find(&format!("function {name}(")).unwrap_or_else(|| panic!("no {name}"));
        let f = &SCRIPT[at..];
        f[..f.find("\n}\n").unwrap_or_else(|| f.find("}\n").expect("it closes"))].to_string()
    };
    let writer = body("writerOf");
    for part in ["writtenHere(a)", "String(a.origin_node).slice(0, 8)"] {
        assert!(writer.contains(part), "writerOf does not hold {part}");
    }
    for en in ["this console", "the console at {machine}"] {
        assert!(says(&writer, en), "writerOf does not say {en}");
    }
    assert!(!writer.contains("a.host"), "a host name decides here");
    assert!(SCRIPT.contains("function writtenHere(a) { return !a.origin_node || (!!ownNode && a.origin_node === ownNode); }"));
    assert!(SCRIPT.contains("(a.on_behalf_of ? word(\"forWho\", { who: a.on_behalf_of }) : \"\")"));
    assert!(
        SCRIPT.contains("return as[o && o.author | 0] || as[0] || null;"),
        "the row names the first by host"
    );
    assert!(body("obsRowHtml").contains("authorOf(o)"));
    let card = body("obsCardHtml");
    for part in [
        "!/^surface:/.test(r)",
        "/^https?:\\/\\//.test(cited)",
        "o.gated_by",
        "data-open-obs=",
        "data-open-review=",
    ] {
        assert!(card.contains(part), "the card does not hold {part}");
    }
    for en in [
        "Cited:",
        "Lowered to {tier} by {writer}",
        "the agent's confidence: {n}",
        "As stored",
    ] {
        assert!(says(&card, en), "the card does not say {en}");
    }
    let settle = body("fillSettleWho");
    assert!(
        settle.contains("firstSentence(o.content)")
            && settle.contains("whoLine(\"\", authorOf(o), shared)")
    );
    let rows = body("contestedRows");
    assert!(rows.contains("\"In Supragnosis\"") && rows.contains("i-chevron-right"));
    assert!(
        body("relationGroupHtml").contains("chipTier(e.trust_tier)"),
        "a relation draws no trust"
    );
    assert!(says(&body("waitsHtml"), "Waits for you: {title}"));
}

/// design-system.md Section 29.8: one table of the AI apps' names. The core crate holds it; the app's
/// pages (`kit.js`) and its shell (`apps.rs`) keep copies, which say the same, app for app.
#[test]
fn the_app_names_are_one_table() {
    let kit = include_str!("../../../app/assets/kit.js");
    let shell = include_str!("../../../app/src/apps.rs");
    for (id, name) in supragnosis_core::AI_APPS {
        let key = if id.contains('-') {
            format!("\"{id}\": \"{name}\"")
        } else {
            format!("{id}: \"{name}\"")
        };
        assert!(kit.contains(&key), "kit.js does not name {id} {name}");
        assert!(
            shell.contains(&format!("(\"{id}\", \"{name}\")")),
            "the shell does not name {id} {name}"
        );
    }
}
