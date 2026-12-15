//! What a read costs, counted rather than timed.
//!
//! Every read surface here is a fold over the observation log, and the log only grows. So the cost
//! that matters is not milliseconds on this machine - it is **how many times one call walks the
//! whole log**, which is a property of the code and identical everywhere. A wall-clock benchmark
//! would measure the CI runner; this measures the algorithm, and can therefore be a guard.
//!
//! [`CountingStore`] wraps a real store and tallies each enumeration plus the rows it handed back.
//! `scans` is the number the assertions are about: at 10k observations the difference between one
//! pass and four is four seconds of deserialization per viewer poll, and the viewer polls
//! `/api/graph` every 2.5s.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use supragnosis_core::{
    AssertionStore, Entity, KnowledgeStore, Observation, Relation, SearchHit, StoreError,
    TraverseHit,
};
use supragnosis_engine::{
    Engine, EntityInput, ObserveInput, ProposeInput, RelationInput, VerdictSurface,
};
use supragnosis_store::InMemoryStore;

const WS: &str = "ws";

/// A store that counts what the layer above asks of it.
struct CountingStore {
    inner: Box<dyn KnowledgeStore>,
    obs_scans: AtomicUsize,
    obs_rows: AtomicUsize,
    entity_scans: AtomicUsize,
    relation_scans: AtomicUsize,
    /// Per-item store queries. An enumeration count cannot see these, which is how a read surface
    /// that asks the store once per entity looked cheap.
    semantic_queries: AtomicUsize,
}

/// One read surface's cost, in enumerations of each table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Cost {
    observations: usize,
    observation_rows: usize,
    entities: usize,
    relations: usize,
    semantic_queries: usize,
}

impl CountingStore {
    fn new() -> Self {
        Self::wrapping(Box::new(InMemoryStore::new()))
    }

    fn wrapping(inner: Box<dyn KnowledgeStore>) -> Self {
        Self {
            inner,
            obs_scans: AtomicUsize::new(0),
            obs_rows: AtomicUsize::new(0),
            entity_scans: AtomicUsize::new(0),
            relation_scans: AtomicUsize::new(0),
            semantic_queries: AtomicUsize::new(0),
        }
    }

    fn reset(&self) {
        for c in [
            &self.obs_scans,
            &self.obs_rows,
            &self.entity_scans,
            &self.relation_scans,
            &self.semantic_queries,
        ] {
            c.store(0, Ordering::SeqCst);
        }
    }

    fn cost(&self) -> Cost {
        Cost {
            observations: self.obs_scans.load(Ordering::SeqCst),
            observation_rows: self.obs_rows.load(Ordering::SeqCst),
            entities: self.entity_scans.load(Ordering::SeqCst),
            relations: self.relation_scans.load(Ordering::SeqCst),
            semantic_queries: self.semantic_queries.load(Ordering::SeqCst),
        }
    }

    /// Runs `f` with the counters zeroed and reports what it cost.
    fn measure<T>(&self, f: impl FnOnce() -> T) -> (T, Cost) {
        self.reset();
        let out = f();
        (out, self.cost())
    }
}

impl AssertionStore for CountingStore {
    fn all_observations(&self, workspace: Option<&str>) -> Result<Vec<Observation>, StoreError> {
        self.obs_scans.fetch_add(1, Ordering::SeqCst);
        let rows = self.inner.all_observations(workspace)?;
        self.obs_rows.fetch_add(rows.len(), Ordering::SeqCst);
        Ok(rows)
    }
    fn all_entities(&self, workspace: Option<&str>) -> Result<Vec<Entity>, StoreError> {
        self.entity_scans.fetch_add(1, Ordering::SeqCst);
        self.inner.all_entities(workspace)
    }
    fn all_relations(&self, workspace: Option<&str>) -> Result<Vec<Relation>, StoreError> {
        self.relation_scans.fetch_add(1, Ordering::SeqCst);
        self.inner.all_relations(workspace)
    }

    // Everything else is plain delegation - these are point lookups, not enumerations.
    fn add_observation(&self, obs: Observation) -> Result<(), StoreError> {
        self.inner.add_observation(obs)
    }
    fn get_observation(&self, id: &str) -> Result<Option<Observation>, StoreError> {
        self.inner.get_observation(id)
    }
    fn get_entity(&self, id: &str) -> Result<Option<Entity>, StoreError> {
        self.inner.get_entity(id)
    }
    fn relations_of(&self, entity_id: &str) -> Result<Vec<Relation>, StoreError> {
        self.inner.relations_of(entity_id)
    }
    fn search(
        &self,
        query: &str,
        workspace: Option<&str>,
        limit: usize,
    ) -> Result<Vec<SearchHit>, StoreError> {
        self.inner.search(query, workspace, limit)
    }
    fn traverse(
        &self,
        start_id: &str,
        max_depth: usize,
        limit: usize,
    ) -> Result<Vec<TraverseHit>, StoreError> {
        self.inner.traverse(start_id, max_depth, limit)
    }
    fn search_semantic(
        &self,
        q: &[f32],
        ws: Option<&str>,
        n: usize,
    ) -> Result<Vec<SearchHit>, StoreError> {
        self.semantic_queries.fetch_add(1, Ordering::SeqCst);
        self.inner.search_semantic(q, ws, n)
    }
    fn search_semantic_entities(
        &self,
        q: &[f32],
        ws: Option<&str>,
        n: usize,
    ) -> Result<Vec<SearchHit>, StoreError> {
        self.semantic_queries.fetch_add(1, Ordering::SeqCst);
        self.inner.search_semantic_entities(q, ws, n)
    }
}

impl KnowledgeStore for CountingStore {
    fn put_entity(&self, entity: Entity) -> Result<(), StoreError> {
        self.inner.put_entity(entity)
    }

    fn add_relation(&self, rel: Relation) -> Result<(), StoreError> {
        self.inner.add_relation(rel)
    }

    fn owed_projections(&self) -> Result<Vec<(String, String)>, StoreError> {
        self.inner.owed_projections()
    }

    fn attach_observation_embeddings(
        &self,
        vectors: &[(String, Vec<f32>)],
    ) -> Result<usize, StoreError> {
        self.inner.attach_observation_embeddings(vectors)
    }

    fn clear_owed(&self, ids: &[String]) -> Result<(), StoreError> {
        self.inner.clear_owed(ids)
    }
    fn commit_projected(
        &self,
        obs: Observation,
        entities: Vec<Entity>,
        relations: Vec<Relation>,
    ) -> Result<(), StoreError> {
        self.inner.commit_projected(obs, entities, relations)
    }
    fn record_attestation_app(&self, key: &str, app: &str) -> Result<(), StoreError> {
        self.inner.record_attestation_app(key, app)
    }
    fn attestation_apps(
        &self,
        keys: &[String],
    ) -> Result<std::collections::BTreeMap<String, String>, StoreError> {
        self.inner.attestation_apps(keys)
    }
}

/// A workspace with entities, relations, a merged entity_merge and a merged claim_promotion - so
/// every branch a read surface can take is actually reachable. A fixture with no proposals would
/// measure the cheap path and call it the cost.
fn workspace_n(store: &Arc<CountingStore>, n: usize) -> Engine {
    workspace_n_with(store, n, None)
}

/// The same fixture, optionally with an embedder attached - so a measurement can separate the cost
/// of the rows from the cost of the vectors riding inside them.
fn workspace_n_with(
    store: &Arc<CountingStore>,
    n: usize,
    embedder: Option<Arc<dyn supragnosis_core::EmbeddingProvider>>,
) -> Engine {
    let engine = Engine::new(store.clone(), "host-a", WS);
    let engine = match embedder {
        Some(e) => engine.with_embedder(e),
        None => engine,
    };
    for i in 0..n {
        engine
            .observe(ObserveInput {
                content: format!("fact {i}"),
                workspace: None,
                source_ref: None,
                confidence: None,
                on_behalf_of: None,
                derived_from: vec![],
                entities: vec![
                    EntityInput {
                        name: format!("Ent {i}"),
                        kind: Some("Concept".into()),
                        description: None,
                    },
                    EntityInput { name: format!("Ent {}", i + 1), kind: None, description: None },
                ],
                relations: vec![RelationInput {
                    from: format!("Ent {i}"),
                    kind: "relates_to".into(),
                    to: format!("Ent {}", i + 1),
                    description: None,
                    valid_from: None,
                    valid_to: None,
                }],
            })
            .expect("observe");
    }
    // A merged entity_merge, so merge forwarding is non-empty.
    let (a, b) = (Entity::make_id(WS, "Ent 0"), Entity::make_id(WS, "Ent 1"));
    let p = engine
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
        .expect("propose");
    engine
        .review_proposal(None, p, "merge".into(), None, Some("bob".into()), VerdictSurface::Console)
        .expect("review");
    // A merged claim_promotion, so the gate-grant fold has something to find.
    let obs = store.all_observations(Some(WS)).expect("obs")[0].id.clone();
    let g = engine
        .propose(ProposeInput {
            workspace: None,
            kind: "claim_promotion".into(),
            targets: vec![obs],
            into: None,
            tier: Some("host_signed".into()),
            rationale: None,
            affected_types: vec![],
            source_ref: None,
            on_behalf_of: Some("alice".into()),
        })
        .expect("propose gate");
    engine
        .review_proposal(None, g, "merge".into(), None, Some("bob".into()), VerdictSurface::Console)
        .expect("review gate");
    // The rename decisions are folded from the whole log once and cached until a write that can
    // change one (workspace-rename.md Section 6 step 2); every read resolves its workspace through
    // them. Folded here, so each surface below is measured as it costs once the cache holds, and
    // the cold fold is not counted against the first surface measured.
    engine.resolve_workspace(WS).expect("rename decisions");
    engine
}

/// One named read surface to measure.
type Surface<'a> = (&'a str, Box<dyn Fn() + 'a>);

/// The cost of every read surface, printed with `--nocapture` and bounded by assertion.
///
/// The bound is one log pass per call. That is not an aspiration about speed - it is what these
/// folds need: proposal state, gate grants and the belief fold all read the same observations, and
/// each is a pure function of them. Reading the log more than once per call means the same rows were
/// deserialized again to answer a second question about them, which is work with no result to show.
///
/// `observation_rows` is carried alongside because it is where the cost actually lands: each row
/// deserializes a data JSON that includes a 384-float embedding these folds never look at.
#[test]
fn a_read_walks_the_log_once() {
    let store = Arc::new(CountingStore::new());
    let engine = workspace_n(&store, 12);
    let total = store.all_observations(Some(WS)).expect("obs").len();

    let surfaces: Vec<Surface> = vec![
        (
            "graph",
            Box::new({
                let e = &engine;
                move || {
                    e.graph(Some(WS)).expect("graph");
                }
            }),
        ),
        (
            "curation",
            Box::new({
                let e = &engine;
                move || {
                    e.curation(Some(WS)).expect("curation");
                }
            }),
        ),
        (
            "hypergraph",
            Box::new({
                let e = &engine;
                move || {
                    e.hypergraph(Some(WS)).expect("hypergraph");
                }
            }),
        ),
        (
            "list_proposals",
            Box::new({
                let e = &engine;
                move || {
                    e.list_proposals(Some(WS)).expect("list");
                }
            }),
        ),
        (
            "types",
            Box::new({
                let e = &engine;
                move || {
                    e.types(Some(WS)).expect("types");
                }
            }),
        ),
    ];

    println!("\n{total} observations in the workspace\n");
    println!(
        "{:<16} {:>6} {:>10} {:>9} {:>10}",
        "surface", "scans", "rows", "entities", "relations"
    );
    let mut costs: BTreeMap<&str, Cost> = BTreeMap::new();
    for (name, run) in &surfaces {
        let (_, c) = store.measure(run);
        println!(
            "{name:<16} {:>6} {:>10} {:>9} {:>10}",
            c.observations, c.observation_rows, c.entities, c.relations
        );
        costs.insert(name, c);
    }
    println!();

    let over: Vec<String> = costs
        .iter()
        .filter(|(_, c)| c.observations > 1)
        .map(|(n, c)| {
            format!(
                "{n} walks the log {} times ({} rows deserialized)",
                c.observations, c.observation_rows
            )
        })
        .collect();
    assert!(
        over.is_empty(),
        "a read surface may walk the observation log at most once - these fold the same rows \
         repeatedly to answer questions that one pass could answer together:\n  {}",
        over.join("\n  ")
    );
}

/// `search` answers from indexes, and must never answer from a walk of the log.
///
/// The guard above says a read surface may walk the log **at most once**, which is the right rule for
/// a fold - graph, curation, hypergraph and types all have to see every row to answer at all. Search
/// is a different class: the store answers it from its own indexes with a bounded result, so its
/// cost does not track the workspace size. Nothing said so, and "at most once" would have blessed a
/// scan appearing here as if it were the same kind of cost.
///
/// The case that made this worth pinning: consolidation.md Section 8 wires the retrieval weight into
/// `fuse_rrf` at step 2, and one of that weight's three factors - position against the workspace's
/// HLC frontier - needs the whole ordering. Supplying it inside `search` would turn every query into
/// a full deserialization of the log, and at 10k observations that is seconds per query for a
/// ranking nudge. This test is what makes that arrive as a red build instead of as a latency
/// complaint, and it is why the frontier term waits for a materialized ordering rather than being
/// computed per query.
#[test]
fn a_search_does_not_walk_the_log() {
    let store = Arc::new(CountingStore::new());
    let engine = workspace_n(&store, 24);

    let (_, cost) = store.measure(&move || {
        engine.search("alpha", Some(WS), 5).expect("search");
    });

    println!(
        "\nsearch: {} log walks, {} rows deserialized, {} semantic queries\n",
        cost.observations, cost.observation_rows, cost.semantic_queries
    );
    assert_eq!(
        cost.observations, 0,
        "search must answer from the store's indexes, not from a walk of the log - it went through \
         {} scan(s) and deserialized {} rows. A bounded lookup that starts folding the log has \
         changed cost class, however small the workspace is today.",
        cost.observations, cost.observation_rows
    );
}

/// Whether the scan count is a constant or grows with the log. A constant that is merely large is a
/// fixed tax; a count that tracks the workspace size is an N+1 and gets worse forever.
#[test]
fn scan_counts_do_not_grow_with_the_log() {
    let mut rows: Vec<(usize, usize, usize, usize)> = Vec::new();
    for n in [4usize, 8, 16, 32] {
        let store = Arc::new(CountingStore::new());
        let engine = workspace_n(&store, n);
        let total = store.all_observations(Some(WS)).expect("obs").len();
        let (_, g) = store.measure(|| {
            engine.graph(Some(WS)).expect("graph");
        });
        let (_, c) = store.measure(|| {
            engine.curation(Some(WS)).expect("curation");
        });
        rows.push((total, g.observations, c.observations, c.observation_rows));
    }
    println!("\n{:>6} {:>8} {:>11} {:>14}", "obs", "graph", "curation", "curation rows");
    for (o, g, c, cr) in &rows {
        println!("{o:>6} {g:>8} {c:>11} {cr:>14}");
    }
    println!();
    let first = rows.first().expect("rows");
    let last = rows.last().expect("rows");
    assert_eq!(
        (first.1, first.2),
        (last.1, last.2),
        "scan counts must not depend on how much knowledge the workspace holds - \
         {} observations cost {:?} scans, {} observations cost {:?}",
        first.0,
        (first.1, first.2),
        last.0,
        (last.1, last.2)
    );
}

/// A wall-clock reading, for the record rather than as a gate - it measures this machine, so it is
/// `#[ignore]`d and the assertions live in the scan counts above.
#[test]
#[ignore = "wall-clock measurement, not a guard - run manually with --nocapture"]
fn read_path_wall_clock() {
    // Measured over the file-backed store, not the in-memory one. A scan of InMemoryStore is a clone
    // out of a map; a scan of a real store reconstructs a row per record. The scan count is the same
    // either way - which store you measure decides whether that count costs anything.
    //
    // Run with and without vectors: `embedded` attaches a fixed-dimension embedder, so every row
    // carries a 384-float vector that no fold on this path reads. The gap between the two columns is
    // the cost of carrying it through the enumeration.
    type Build = (&'static str, fn(&std::path::Path) -> Box<dyn KnowledgeStore>);
    let adapters: [Build; 1] = [("redb", |p| {
        Box::new(supragnosis_store::RedbStore::open(p.join("knowledge.redb")).expect("redb"))
    })];

    /// A deterministic fixed-width vector - the storage cost of an embedding without the cost of a
    /// model. What is being measured is carrying the bytes, not producing them.
    struct FixedDim(usize);
    impl supragnosis_core::EmbeddingProvider for FixedDim {
        fn dimensions(&self) -> usize {
            self.0
        }
        fn id(&self) -> String {
            format!("fixed-{}", self.0)
        }
        fn embed(&self, texts: &[&str]) -> Result<Vec<Vec<f32>>, supragnosis_core::EmbedError> {
            // Full-precision values in [-1, 1], derived from the text by an LCG. Realism matters
            // here in one specific way: a vector of round numbers serializes to a fraction of the
            // bytes a real one does, so a degenerate fixture would measure the enumeration as free
            // and report a saving that does not exist. (It did, on the first attempt - every
            // component came out exactly 0.0.)
            Ok(texts
                .iter()
                .map(|t| {
                    let mut x = t
                        .bytes()
                        .fold(0x9E37_79B9u32, |a, b| a.wrapping_mul(31).wrapping_add(u32::from(b)));
                    (0..self.0)
                        .map(|_| {
                            x = x.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                            (x as f32 / u32::MAX as f32).mul_add(2.0, -1.0)
                        })
                        .collect()
                })
                .collect())
        }
    }

    let dir = std::env::temp_dir().join(format!("supragnosis-readcost-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    println!(
        "\n{:<6} {:>5} {:>12} {:>12} {:>12} {:>12}",
        "store", "obs", "graph", "graph+vec", "curation", "curation+vec"
    );
    for (adapter, build) in adapters {
        for n in [50usize, 200, 800] {
            let mut timings = Vec::new();
            for embedded in [false, true] {
                let path = dir.join(format!("{adapter}-n{n}-e{embedded}"));
                let store = Arc::new(CountingStore::wrapping(build(&path)));
                let engine = if embedded {
                    workspace_n_with(&store, n, Some(Arc::new(FixedDim(384))))
                } else {
                    workspace_n(&store, n)
                };
                let t = std::time::Instant::now();
                for _ in 0..20 {
                    engine.graph(Some(WS)).expect("graph");
                }
                let graph = t.elapsed() / 20;
                let t = std::time::Instant::now();
                for _ in 0..20 {
                    engine.curation(Some(WS)).expect("curation");
                }
                timings.push((graph, t.elapsed() / 20));
            }
            let total = n;
            println!(
                "{adapter:<6} {total:>5} {:>12.2?} {:>12.2?} {:>12.2?} {:>12.2?}",
                timings[0].0, timings[1].0, timings[0].1, timings[1].1
            );
        }
    }
    println!();
}

/// A read-only view of another store that hands every enumeration back in the opposite order.
///
/// All three enumerations are reversed, not just the log: a fold that picks among rows by position
/// is order-dependent whichever table it reads. Reversing only the log left the entity and relation
/// folds unguarded, which is how the duplicate-edge pick in `graph` stayed order-dependent while
/// this test passed.
struct ReversedStore(Arc<InMemoryStore>);

impl AssertionStore for ReversedStore {
    fn all_observations(&self, ws: Option<&str>) -> Result<Vec<Observation>, StoreError> {
        let mut v = self.0.all_observations(ws)?;
        v.reverse();
        Ok(v)
    }
    fn all_entities(&self, ws: Option<&str>) -> Result<Vec<Entity>, StoreError> {
        let mut v = self.0.all_entities(ws)?;
        v.reverse();
        Ok(v)
    }
    fn all_relations(&self, ws: Option<&str>) -> Result<Vec<Relation>, StoreError> {
        let mut v = self.0.all_relations(ws)?;
        v.reverse();
        Ok(v)
    }
    fn add_observation(&self, o: Observation) -> Result<(), StoreError> {
        self.0.add_observation(o)
    }
    fn get_observation(&self, id: &str) -> Result<Option<Observation>, StoreError> {
        self.0.get_observation(id)
    }
    fn get_entity(&self, id: &str) -> Result<Option<Entity>, StoreError> {
        self.0.get_entity(id)
    }
    fn relations_of(&self, id: &str) -> Result<Vec<Relation>, StoreError> {
        self.0.relations_of(id)
    }
    fn search(&self, q: &str, ws: Option<&str>, n: usize) -> Result<Vec<SearchHit>, StoreError> {
        self.0.search(q, ws, n)
    }
    fn traverse(&self, id: &str, d: usize, n: usize) -> Result<Vec<TraverseHit>, StoreError> {
        self.0.traverse(id, d, n)
    }
}

impl KnowledgeStore for ReversedStore {
    fn put_entity(&self, e: Entity) -> Result<(), StoreError> {
        self.0.put_entity(e)
    }
    fn add_relation(&self, r: Relation) -> Result<(), StoreError> {
        self.0.add_relation(r)
    }
    fn owed_projections(&self) -> Result<Vec<(String, String)>, StoreError> {
        self.0.owed_projections()
    }
    fn clear_owed(&self, ids: &[String]) -> Result<(), StoreError> {
        self.0.clear_owed(ids)
    }
    fn commit_projected(
        &self,
        obs: Observation,
        entities: Vec<Entity>,
        relations: Vec<Relation>,
    ) -> Result<(), StoreError> {
        self.0.commit_projected(obs, entities, relations)
    }
    fn attach_observation_embeddings(
        &self,
        vectors: &[(String, Vec<f32>)],
    ) -> Result<usize, StoreError> {
        self.0.attach_observation_embeddings(vectors)
    }
    fn record_attestation_app(&self, key: &str, app: &str) -> Result<(), StoreError> {
        self.0.record_attestation_app(key, app)
    }
    fn attestation_apps(
        &self,
        keys: &[String],
    ) -> Result<std::collections::BTreeMap<String, String>, StoreError> {
        self.0.attestation_apps(keys)
    }
}

/// guard (P16): the read surfaces must not depend on the order the store enumerates the log in.
///
/// P16 names the iteration order of an internal structure leaking into a response as a violation by
/// itself. The port now promises ascending id, but sharing one loaded copy across the folds still
/// pins whichever order the store gave for the whole call rather than per fold, which is only
/// harmless if no answer depends on it - and that is the stronger property, the one that would make
/// a later re-ordering cheap.
///
/// ONE log, read two ways - the reversed store is a view over the same rows, so the enumeration
/// order is the only thing that differs. Building two workspaces through two stores would not test
/// this: it would test two different logs, since anything that picks a target by position picks a
/// different one.
#[test]
fn read_surfaces_do_not_depend_on_enumeration_order() {
    // Every observation lands in the same millisecond, so the ordering HLCs tie and resolution has
    // to fall through to its stable-key tiebreak. Without the tie the tiebreak never runs and this
    // test passes while asserting nothing: verified by removing `Reverse(observation)` from
    // TierWeighted, which leaves a clock-stepped fixture green and this one failing.
    struct Frozen;
    impl supragnosis_core::Clock for Frozen {
        fn now_millis(&self) -> supragnosis_core::Timestamp {
            1_000
        }
    }
    let inner = Arc::new(InMemoryStore::new());
    let writer = Engine::new(inner.clone(), "host-a", WS).with_clock(Arc::new(Frozen));
    // Conflicting kinds for one entity at a tied tier - the case resolution actually has to decide.
    for kind in ["Concept", "Tool", "Library"] {
        writer
            .observe(ObserveInput {
                content: format!("cozo is a {kind}"),
                workspace: None,
                source_ref: None,
                confidence: None,
                on_behalf_of: None,
                derived_from: vec![],
                entities: vec![EntityInput {
                    name: "Cozo".into(),
                    kind: Some(kind.into()),
                    description: None,
                }],
                relations: vec![RelationInput {
                    from: "Cozo".into(),
                    kind: "relates_to".into(),
                    to: format!("Peer {kind}"),
                    description: None,
                    valid_from: None,
                    valid_to: None,
                }],
            })
            .expect("observe");
    }

    // Two spellings of one subject, each asserting the same edge with its own description, then an
    // accepted merge folding them together. After the fold both edges canonicalize to one
    // (from, kind, to), so the graph has to choose which row's metadata survives - the case that
    // makes the choice observable at all. This is the workflow's headline scenario
    // (proposal-workflow.md 14.4), not a contrived one.
    for (name, note) in [("Cozo", "the store"), ("CozoDB", "the same store, spelled out")] {
        writer
            .observe(ObserveInput {
                content: format!("{name} sits on rocksdb"),
                workspace: None,
                source_ref: None,
                confidence: None,
                on_behalf_of: None,
                derived_from: vec![],
                entities: vec![EntityInput { name: name.into(), kind: None, description: None }],
                relations: vec![RelationInput {
                    from: name.into(),
                    kind: "depends_on".into(),
                    to: "RocksDB".into(),
                    description: Some(note.into()),
                    valid_from: None,
                    valid_to: None,
                }],
            })
            .expect("observe");
    }
    let (a, b) = (
        supragnosis_core::Entity::make_id(WS, "cozo"),
        supragnosis_core::Entity::make_id(WS, "cozodb"),
    );
    let merge = writer
        .propose(ProposeInput {
            workspace: None,
            kind: "entity_merge".into(),
            targets: vec![a, b.clone()],
            into: Some(b),
            tier: None,
            rationale: Some("one subject, two spellings".into()),
            affected_types: vec![],
            source_ref: None,
            on_behalf_of: Some("ashon".into()),
        })
        .expect("propose");
    writer
        .review_proposal(
            None,
            merge,
            "merge".into(),
            None,
            Some("ashon".into()),
            VerdictSurface::Console,
        )
        .expect("review");

    let forward = Engine::new(inner.clone(), "host-a", WS);
    let backward = Engine::new(Arc::new(ReversedStore(inner.clone())), "host-a", WS);
    let ws = Some(WS);
    let render = |e: &Engine| {
        (
            serde_json::to_string(&e.graph(ws).unwrap()).unwrap(),
            serde_json::to_string(&e.curation(ws).unwrap()).unwrap(),
            serde_json::to_string(&e.hypergraph(ws).unwrap()).unwrap(),
            serde_json::to_string(&e.types(ws).unwrap()).unwrap(),
            serde_json::to_string(&e.observation_log(ws, None, None).unwrap()).unwrap(),
        )
    };
    let f = render(&forward);
    let b = render(&backward);
    for (name, x, y) in [
        ("graph", &f.0, &b.0),
        ("curation", &f.1, &b.1),
        ("hypergraph", &f.2, &b.2),
        ("types", &f.3, &b.3),
        ("observation_log", &f.4, &b.4),
    ] {
        assert_eq!(x, y, "{name} changed when the store enumerated the log backwards (P16)");
    }
}

#[test]
#[ignore = "measurement: what an embedding costs a fold that never reads it"]
fn embedding_cost_on_the_read_path() {
    let dir = std::env::temp_dir().join(format!("supragnosis-embcost-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    for embedded in [false, true] {
        let path = dir.join(if embedded { "with" } else { "without" });
        let store = Arc::new(
            supragnosis_store::RedbStore::open(path.join("knowledge.redb")).expect("redb"),
        );
        let mut engine = Engine::new(store.clone(), "host-a", WS);
        if embedded {
            engine = engine.with_embedder(Arc::new(supragnosis_embed::HashingEmbedder::new(384)));
        }
        for i in 0..400 {
            engine
                .observe(ObserveInput {
                    content: format!("fact number {i} with some prose so the row is not trivial"),
                    workspace: None,
                    source_ref: None,
                    confidence: None,
                    on_behalf_of: None,
                    derived_from: vec![],
                    entities: vec![EntityInput {
                        name: format!("E{i}"),
                        kind: Some("Concept".into()),
                        description: None,
                    }],
                    relations: vec![],
                })
                .expect("observe");
        }
        let t = std::time::Instant::now();
        for _ in 0..20 {
            store.all_observations(Some(WS)).expect("scan");
        }
        let scan = t.elapsed() / 20;
        let t = std::time::Instant::now();
        for _ in 0..20 {
            engine.graph(Some(WS)).expect("graph");
        }
        let graph = t.elapsed() / 20;
        println!("embedding={embedded:<5} scan {scan:>10.2?}   graph {graph:>10.2?}");
    }
}

#[test]
#[ignore = "measurement: what one viewer poll costs the server"]
fn viewer_poll_cost() {
    let dir = std::env::temp_dir().join(format!("supragnosis-poll-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    for n in [100usize, 300] {
        let store = Arc::new(
            supragnosis_store::RedbStore::open(dir.join(format!("n{n}/knowledge.redb")))
                .expect("redb"),
        );
        let engine = Engine::new(store.clone(), "host-a", WS)
            .with_embedder(Arc::new(supragnosis_embed::HashingEmbedder::new(384)));
        for i in 0..n {
            engine
                .observe(ObserveInput {
                    content: format!("fact number {i} with prose so the row is not trivial"),
                    workspace: None,
                    source_ref: None,
                    confidence: None,
                    on_behalf_of: None,
                    derived_from: vec![],
                    entities: vec![
                        EntityInput {
                            name: format!("E{i}"),
                            kind: Some("Concept".into()),
                            description: None,
                        },
                        EntityInput { name: format!("E{}", i + 1), kind: None, description: None },
                    ],
                    relations: vec![RelationInput {
                        from: format!("E{i}"),
                        kind: "relates_to".into(),
                        to: format!("E{}", i + 1),
                        description: None,
                        valid_from: None,
                        valid_to: None,
                    }],
                })
                .expect("observe");
        }
        let ws = Some(WS);
        let each = |label: &str, f: &dyn Fn()| {
            let t = std::time::Instant::now();
            for _ in 0..5 {
                f();
            }
            (label.to_string(), t.elapsed() / 5)
        };
        let parts = vec![
            each("graph", &|| {
                engine.graph(ws).unwrap();
            }),
            each("hypergraph", &|| {
                engine.hypergraph(ws).unwrap();
            }),
            each("types", &|| {
                engine.types(ws).unwrap();
            }),
            each("curation (review tab)", &|| {
                engine.curation(ws).unwrap();
            }),
            each("observations (log tab)", &|| {
                engine.observation_log(ws, None, None).unwrap();
            }),
        ];
        println!("\n--- {n} observations, 384-dim embeddings ---");
        let mut closed = std::time::Duration::ZERO;
        for (label, d) in &parts {
            println!("  {label:<26} {d:>10.2?}");
            if matches!(label.as_str(), "graph" | "hypergraph" | "types") {
                closed += *d;
            }
        }
        let all: std::time::Duration = parts.iter().map(|(_, d)| *d).sum();
        println!("  {:<26} {closed:>10.2?}  (every 2.5s)", "= poll, panels closed");
        println!("  {:<26} {all:>10.2?}  (every 2.5s)", "= poll, panels open");
    }
}

#[test]
#[ignore = "measurement: what makes curation superlinear"]
fn curation_cost_breakdown() {
    use supragnosis_core::EmbeddingProvider;
    let dir = std::env::temp_dir().join(format!("supragnosis-cur-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    for embedded in [false, true] {
        for n in [100usize, 200, 300] {
            // Match how the CLI assembles these: an embedder is registered on the store, so a
            // mismatch is refused at open. Semantic lookup is a cosine scan - there is no ANN index
            // to build, which is the trade the store change made deliberately.
            let path = dir.join(format!("e{embedded}n{n}"));
            let emb = supragnosis_embed::HashingEmbedder::new(384);
            let store: Arc<supragnosis_store::RedbStore> = Arc::new(
                supragnosis_store::RedbStore::open(path.join("knowledge.redb")).expect("redb"),
            );
            if embedded {
                store.set_embedder(&emb.id()).expect("embedder id");
            }
            let mut engine = Engine::new(store.clone(), "host-a", WS);
            if embedded {
                engine =
                    engine.with_embedder(Arc::new(supragnosis_embed::HashingEmbedder::new(384)));
            }
            for i in 0..n {
                engine
                    .observe(ObserveInput {
                        content: format!("fact {i}"),
                        workspace: None,
                        source_ref: None,
                        confidence: None,
                        on_behalf_of: None,
                        derived_from: vec![],
                        entities: vec![EntityInput {
                            name: format!("E{i}"),
                            kind: Some("Concept".into()),
                            description: None,
                        }],
                        relations: vec![],
                    })
                    .expect("observe");
            }
            let t = std::time::Instant::now();
            for _ in 0..3 {
                engine.curation(Some(WS)).unwrap();
            }
            println!("embedder={embedded:<5} n={n:<4} curation {:>10.2?}", t.elapsed() / 3);
        }
    }
}

/// guard: a read surface may not ask the store something once per item.
///
/// This began as a measurement and found the defect it now guards. The merge band held every entity
/// of the workspace, vectors included, and asked the store for its nearest neighbours once per
/// entity - so a read that enumerated the log a single time still issued N queries beside it, and
/// the enumeration count reported it as settled. With an embedder configured that was 13.79s at 300
/// observations, polled by the review tab every 2.5 seconds.
///
/// The fixture attaches an embedder on purpose: without one the band returns early and the
/// assertion holds for the wrong reason.
#[test]
fn a_read_does_not_query_the_store_per_item() {
    for n in [50usize, 100, 200] {
        let inner = InMemoryStore::new();
        let store = Arc::new(CountingStore::wrapping(Box::new(inner)));
        let engine = Engine::new(store.clone(), "host-a", WS)
            .with_embedder(Arc::new(supragnosis_embed::HashingEmbedder::new(384)));
        for i in 0..n {
            engine
                .observe(ObserveInput {
                    content: format!("fact {i}"),
                    workspace: None,
                    source_ref: None,
                    confidence: None,
                    on_behalf_of: None,
                    derived_from: vec![],
                    entities: vec![EntityInput {
                        name: format!("E{i}"),
                        kind: Some("Concept".into()),
                        description: None,
                    }],
                    relations: vec![],
                })
                .expect("observe");
        }
        let (_, c) = store.measure(|| {
            engine.curation(Some(WS)).unwrap();
        });
        println!(
            "n={n:<4} curation: log scans {} / semantic queries {}",
            c.observations, c.semantic_queries
        );
        assert_eq!(
            c.semantic_queries, 0,
            "curation asked the store {} times for {n} entities - a per-item query is an N+1 no \
             enumeration count can see",
            c.semantic_queries
        );
        assert!(
            !engine.curation(Some(WS)).unwrap().merge_band.available.eq(&false),
            "the band must actually be running, or this asserts nothing"
        );
    }
}

#[test]
#[ignore = "measurement: how the merge band's candidate set differs from an exact scan"]
fn merge_band_candidates_vs_exact() {
    use supragnosis_core::EmbeddingProvider;
    let emb = supragnosis_embed::HashingEmbedder::new(384);
    // A cluster of 12 near-identical names, so more than MERGE_BAND_K (8) neighbours sit above
    // SIM_CANDIDATE for each member - plus unrelated entities that must NOT be suggested.
    // HashingEmbedder is a bag of tokens, so names sharing n-1 of n tokens sit at about (n-1)/n.
    // Twenty-four tokens puts the cluster near 0.96, over SIM_CANDIDATE (0.95); eight would sit at
    // 0.875 and nothing would be a candidate at all.
    const SHARED: &str =
        "Alpha Ingest Service Node Cluster Primary Region East Rack Pod Tier Pool \
         Queue Stream Topic Writer Reader Cache Index Ledger Mirror Relay Gate";
    let cluster: Vec<String> = (0..12).map(|i| format!("{SHARED} {i}")).collect();
    let others: Vec<String> = (0..8)
        .map(|i| format!("Zeta Archive Vault Shard Cold Storage Zone {i}"))
        .collect();

    let store = Arc::new(InMemoryStore::new());
    let engine = Engine::new(store.clone(), "host-a", WS)
        .with_embedder(Arc::new(supragnosis_embed::HashingEmbedder::new(384)));
    for name in cluster.iter().chain(others.iter()) {
        engine
            .observe(ObserveInput {
                content: format!("mentions {name}"),
                workspace: None,
                source_ref: None,
                confidence: None,
                on_behalf_of: None,
                derived_from: vec![],
                entities: vec![EntityInput { name: name.clone(), kind: None, description: None }],
                relations: vec![],
            })
            .expect("observe");
    }

    // What the band reports today. Note this is InMemoryStore, whose semantic search is exhaustive -
    // so the only thing separating it from the exact scan below is the top-K cut, with no
    // approximation error mixed in. Over Cozo the HNSW index adds a second, separate source of
    // misses that this fixture deliberately does not measure.
    let rep = engine.curation(Some(WS)).expect("curation");
    let mut band: Vec<(String, String)> = rep
        .merge_suggestions
        .iter()
        .map(|s| {
            let (a, b) = (s.a_name.clone(), s.b_name.clone());
            if a <= b {
                (a, b)
            } else {
                (b, a)
            }
        })
        .collect();
    band.sort();

    // What an exact all-pairs scan above the same threshold would report.
    let ents = store.all_entities(Some(WS)).expect("entities");
    let cos = |a: &[f32], b: &[f32]| {
        let (mut d, mut na, mut nb) = (0f32, 0f32, 0f32);
        for i in 0..a.len() {
            d += a[i] * b[i];
            na += a[i] * a[i];
            nb += b[i] * b[i];
        }
        if na == 0.0 || nb == 0.0 {
            0.0
        } else {
            d / (na.sqrt() * nb.sqrt())
        }
    };
    let mut exact: Vec<(String, String)> = Vec::new();
    for i in 0..ents.len() {
        for j in (i + 1)..ents.len() {
            let (Some(x), Some(y)) = (&ents[i].embedding, &ents[j].embedding) else {
                continue;
            };
            if cos(x, y) >= 0.95 {
                let (a, b) = (ents[i].canonical_name.clone(), ents[j].canonical_name.clone());
                exact.push(if a <= b { (a, b) } else { (b, a) });
            }
        }
    }
    exact.sort();

    let band_set: std::collections::BTreeSet<_> = band.iter().cloned().collect();
    let exact_set: std::collections::BTreeSet<_> = exact.iter().cloned().collect();
    let missed: Vec<_> = exact_set.difference(&band_set).cloned().collect();
    let extra: Vec<_> = band_set.difference(&exact_set).cloned().collect();

    println!(
        "\n{} entities ({} in one near-identical cluster), embedder dim {}",
        ents.len(),
        cluster.len(),
        emb.dimensions()
    );
    println!(
        "  band (top-{MERGE_BAND_K_ECHO} neighbours per entity): {} pairs",
        band_set.len()
    );
    println!("  exact (all pairs >= 0.95):            {} pairs", exact_set.len());
    println!("  in exact but not reported by the band: {}", missed.len());
    for p in missed.iter().take(6) {
        println!("      {} <-> {}", p.0, p.1);
    }
    if missed.len() > 6 {
        println!("      ... and {} more", missed.len() - 6);
    }
    println!("  reported by the band but not exact:    {}", extra.len());
    for p in extra.iter().take(6) {
        println!("      {} <-> {}", p.0, p.1);
    }
}
const MERGE_BAND_K_ECHO: usize = 8;

#[test]
#[ignore = "measurement: where the in-memory merge band stops being cheap"]
fn merge_band_scale() {
    use supragnosis_core::{EmbeddingProvider, Provenance, TrustTier};
    let emb = supragnosis_embed::HashingEmbedder::new(384);
    for n in [300usize, 1000, 2000, 4000] {
        // Entities written directly: the band's cost is a function of how many carry a vector, and
        // going through observe would spend all the time on ingest instead.
        let store = Arc::new(InMemoryStore::new());
        for i in 0..n {
            let name = format!("Service Node Region Shard Zone Tier Group {i}");
            store
                .put_entity(supragnosis_core::Entity {
                    id: Entity::make_id(WS, &name),
                    kind: "Concept".into(),
                    canonical_name: name.clone(),
                    aliases: vec![],
                    description: None,
                    properties: serde_json::Value::Null,
                    provenance: vec![Provenance {
                        host: "host-a".into(),
                        on_behalf_of: None,
                        workspace: WS.into(),
                        source_ref: None,
                        observed_at: 1,
                        confidence: None,
                        trust_tier: TrustTier::default(),
                        sync: None,
                    }],
                    embedding: Some(emb.embed_one(&name).unwrap()),
                })
                .expect("put");
        }
        let engine = Engine::new(store.clone(), "host-a", WS)
            .with_embedder(Arc::new(supragnosis_embed::HashingEmbedder::new(384)));
        let t = std::time::Instant::now();
        for _ in 0..3 {
            engine.curation(Some(WS)).unwrap();
        }
        let d = t.elapsed() / 3;
        println!(
            "entities={n:<5} curation {d:>10.2?}   ({:.1} pairs/ms)",
            (n as f64 * n as f64 / 2.0) / d.as_secs_f64() / 1000.0
        );
    }
}
