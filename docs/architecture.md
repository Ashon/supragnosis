# supragnosis - Architecture Design

> An embedded/file-based Rust server that collects knowledge fragments arising across
> multiple **hosts** and **workspaces**, structures them into an
> **ontology (a concept/relation graph)**, and lets them be queried/explored via **MCP**.

- Name: `supragnosis` = *supra* (above/beyond) + *gnosis* (knowledge). Knowledge above knowledge = meta-knowledge.
- Namespace URI: `supragnosis://...`
- Status: **implemented through v0.11.0.** M0-M2, **M3a (belief resolution) and M3b (identity
  resolution, except IR6)**, and **M3.5 (the proposal gate, both slices)** are complete; M4 Phases
  0-4 and 7 are complete (Phase 3.5's read tier was built as remote-viewer.md and removed in
  0.11.0; Phases 5 and 6 pending). Still open: M3c (bitemporal queries, blocked on negation semantics),
  M5, M6 - see Section 12 for the per-milestone state and Section 14 for the compliance/deferral
  record. This document is no longer a forward-looking baseline: it describes what exists, and marks
  what does not.
- Normative document: the design principles follow [`principles.md`](principles.md) (design principles).
- Companion specs: [`federation.md`](federation.md) (M4), [`proposal-workflow.md`](proposal-workflow.md) (M3.5),
  [`store-migration.md`](store-migration.md) (Cozo -> redb), [`excision.md`](excision.md) (the P3
  destruction exception, M4 Phase 5),
  [`resolution.md`](resolution.md) (M3a, implemented),
  [`resolution-identity.md`](resolution-identity.md) (M3b, implemented except IR6),
  [`consolidation.md`](consolidation.md) (M6, specified - Section 8 step 1 landed),
  [`negotiated-surface.md`](negotiated-surface.md) (M4 Phase 7, built),
  [`inspector.md`](inspector.md) (the viewer's detail surfaces, specified - Section 8 steps 1-2 built),
  [`daemon-lifecycle.md`](daemon-lifecycle.md) (who starts and restarts the daemon, specified - Section 8 steps 1-5 and
  Section 11 built),
  [`crash-recovery.md`](crash-recovery.md) (the projection catching up with the log after a crash, built),
  [`client-connect.md`](client-connect.md) (the stdio bridge and `supragnosis connect`, built),
  [`recall.md`](recall.md) (what a session knows when it starts, and what it records, built),
  [`usage.md`](usage.md) (a local record of which tools the agents call, on which workspaces, built),
  [`remote-server.md`](remote-server.md) (server profiles and the hub's agent surface, built -
  Section 10 steps 1-3 - and removed in 0.11.0, Section 13),
  [`remote-viewer.md`](remote-viewer.md) (the viewer on the hub: Section 10 steps 0-1 built, then
  removed in 0.11.0; steps 2-4 withdrawn),
  [`settings-page.md`](settings-page.md) (the app's settings page, built),
  [`sync-correctness.md`](sync-correctness.md) (sync defects and their rules, built),
  [`compatibility.md`](compatibility.md) (pinned contracts between releases, built - the tripwire of
  compatibility.md Section 3.6 waits for its occasion),
  [`unmerge.md`](unmerge.md) (reversing an identity resolution, built),
  [`prompts.md`](prompts.md) (the MCP prompts, built - Section 8 steps 1-2),
  [`semantic-retrieval.md`](semantic-retrieval.md) (the embedding model in the prebuilt binary, built),
  [`dreaming.md`](dreaming.md) (idle consolidation by a model, behind the gate, specified),
  [`design-system.md`](design-system.md) (one look and one set of parts for the viewer, the app
  and the landing, built - Section 13 steps 0-8),
  [`workspace-rename.md`](workspace-rename.md) (renaming a workspace: an online re-key and a marker on
  the old name, specified).

---

## 1. Goals / Non-goals

### Goals
- Unify knowledge from multiple hosts/workspaces into a single ontology **while preserving provenance**.
- **Embedded/file-based**: runs as a single process on each host, with no separate DB server.
- Provides tools that let MCP clients (e.g. Claude Code/Desktop, various agents) **ingest (observe)** knowledge and
  **query it semantically/graph-wise (search/traverse)**.
- Converges distributed knowledge via **local-first** operation + **synchronization** across hosts.

### Non-goals (initial version)
- Knowledge extraction via a built-in LLM - initially the **client (the calling agent) is responsible for extraction**,
  and supragnosis serves as a deterministic storage/resolution/query substrate (the extractor is separated behind a port and attached later).
- Large-scale multi-tenancy/real-time collaborative editing - only eventual consistency at the level of event-log merging is targeted.
- A full OWL reasoner - start with lightweight rule-based inference.

---

## 2. Core Concepts & Domain Model

Borrowing the description-logic convention, we split into **two layers**.

- **Schema layer (T-Box)** - which entity types/relation types exist (the ontology's definitions).
- **Instance layer (A-Box)** - the actual entities/relations/knowledge fragments.

### 2.1 Entity (concept node)
| Field | Description |
|------|------|
| `id` | Stable identifier (the resolved canonical entity) |
| `type` | T-Box type (`Concept`,`Person`,`Project`,`Tool`,`File`,`Decision`,`Task`...) |
| `canonical_name` | Canonical name |
| `aliases` | Synonyms/spelling variants |
| `properties` | Type-specific properties (JSON) |
| `embedding` | (optional) vector for semantic search |

### 2.2 Relation (edge)
- Directed **typed relations**: `depends_on`, `part_of`, `authored_by`, `relates_to`,
  `derived_from`, `mentions` ...
- **Relation-type canonicalization**: the kind spelling goes through deterministic normalization (trim, separators/camelCase -> `_`,
  lowercase) before being reflected into the id and storage - spelling jitter from LLM extractors
  (`depends-on`/`dependsOn`) does not diverge into different edge ids (a pure function, Principle 16).
- **Bitemporal attributes** (Principle 4): **valid time** `valid_from`/`valid_to` (the period it was true in the world)
  vs **transaction time** `observed_at` (when the system learned of it, in provenance). Disproof is handled not as deletion but as
  closing `valid_to`.
- Others: `confidence`, `provenance` (including trust tier).

### 2.3 Observation - **the source of truth**
Knowledge first arrives as an **immutable observation event**. The entity/relation graph is a
**materialized projection** derived from the observation log (event sourcing).

| Field | Description |
|------|------|
| `id` | **Content address** (blake3 hash) -> automatic dedup no matter which path (server/peer) it arrives by |
| `content` | The raw knowledge fragment (text/structured) |
| `assertions` | (optional) candidate entities/relations handed over by the client - kept in the log **exactly as spelled** (normalization is the projection's job) and **included in id computation** (assertions, unlike lineage/embedding, are content identity - the same text with different assertions is a different observation) |
| `provenance` | a **list** of attestations (at least 1): each with `host` (acting), `on_behalf_of` (the delegating principal), `workspace`, `source_ref`, `observed_at` (transaction time), `confidence`, `trust_tier`. Re-arrival under the same content address accumulates as a monotonic union rather than overwriting (the merge norm of Principle 3). The AI app that wrote an attestation is not part of it: a node records it locally, beside it (design-system.md Section 29.8) |
| `derived_from` | (optional) the source observation ids this observation was derived from - the recall list for contamination cleanup (Principle 18) |
| `provenance[].sync` | (optional, **per attestation** - not an observation-level field) the federation stamp of federation.md Section 3: `origin_node` (key-derived node id), `origin_seq` (monotonic per origin+workspace - the version-vector key), `hlc` (Hybrid Logical Clock - a **deterministic total order**: the attestation's authoring time plus a counter, so every node orders one log alike; causal across nodes only as far as their wall clocks agree, sync-correctness.md Section 3), `signature` (ed25519 by the origin - detects forgery/tampering even through relays), and the origin's signed lineage declaration. Excluded from the content address, and one observation can carry several origins' stamps |

### 2.4 Provenance - **first-class citizen, delegation chain, trust tier**
Every fact is stored with a provenance tag. Nothing is destructively overwritten.
- **Delegation chain** (Principle 2): "who" is expressed not as a flat host id but as `acting host` + `on_behalf_of`
  (e.g. `claude-code@macbook` acting on behalf of `ashon`). External/legacy observations without a chain are recorded with the
  acting host alone but treated as lower in trust evaluation.
- **Trust tier** (Principle 18): an observation carries a verification-level tier (human-confirmed > signed trusted host > a host's
  agent extraction > unverified) that feeds into resolution weighting/query ranking. Tier **promotion is explicit only**
  (human confirmation/cross-validation) - it does not rise merely with the passage of time.
- **Conflict preservation** (Principle 6): conflicting assertions all remain with their provenance, and the **resolution layer** (a swappable
  strategy) computes the "current belief" while leaving the existence of the contradiction queryable.

---

## 3. Architecture Overview (hexagonal / port-adapter)

The domain pure, IO as adapters. The store/embedding/extractor sit behind **traits (ports)**, making them swappable.

```mermaid
flowchart TB
    subgraph Clients["MCP clients (per host)"]
        C1["Claude Code / Desktop"]
        C2["Other agents"]
    end
    subgraph MCP["supragnosis-mcp (rmcp)"]
        T["Tools / Resources / Prompts"]
        TR["Transport: stdio, streamable-http"]
    end
    subgraph Engine["supragnosis-engine (service)"]
        ING["Ingest"]
        RES["Entity Resolution"]
        PRJ["Projector"]
        QRY["Query / Traverse"]
        SYN["Sync"]
    end
    subgraph Core["supragnosis-core (domain, no IO)"]
        M["Models: Observation, Entity, Relation, Schema, Provenance"]
        P["Ports: KnowledgeStore, EmbeddingProvider, ResolutionPolicy, Clock, EventSink (Extractor: M5)"]
    end
    subgraph Store["supragnosis-store (adapter)"]
        DB[("redb\nlog + graph + vectors")]
        LOG[("Observation Log\nappend-only")]
    end
    Clients --> TR --> T --> Engine
    Engine --> Core
    Core -. implements .-> Store
    SYN <-->|"event log replication"| Peers["Other hosts / shared remote"]
```

### Layers
1. **MCP protocol layer** (`rmcp`): tools/resources/prompts, transport (local stdio + remote HTTP).
2. **Service (engine) layer**: orchestration of the ingest/resolve/project/query/sync use cases.
3. **Domain layer**: models + port traits + schema/resolution/inference rules (zero IO dependencies, Principle 20).
4. **Storage layer**: the embedded store adapter (observation log + materialized graph + vector index).
5. **Synchronization layer**: observation-log replication across hosts.

---

## 4. Data Flow

### 4.1 Ingest
```mermaid
sequenceDiagram
    participant Cl as MCP Client
    participant Mcp as MCP Layer
    participant Eng as Engine
    participant Log as Observation Log
    participant Prj as Projector
    participant G as Graph+Vector Store
    Cl->>Mcp: observe(content, source?)
    Mcp->>Eng: ingest
    Eng->>Eng: (optional) Extractor -> candidate entities/relations
    Eng->>Log: append(Observation, provenance, blake3 id)
    Eng->>Prj: project(new events)
    Prj->>Prj: entity resolution (canonical key - embeddings only generate merge candidates)
    Prj->>G: upsert entities/relations (+vectors)
    Eng-->>Cl: ack (entity ids, link results)
```

### 4.2 Query
- `search_knowledge`: **vector (a brute-force cosine scan, Section 6) + keyword** hybrid for fragment/entity candidates -> graph-context enrichment -> ranking with provenance included.
- **The keyword match** is the one retrieval surface every build has (release builds ship without
  an embedder, P19), so it has to find what a person or an agent types, not only what was typed
  verbatim. A text matches when it contains the whole query, case-folded (a **phrase** match), or
  when it contains every whitespace-separated term of the query, in any order and anywhere (an
  **all-terms** match). An entity is matched spelling by spelling - its canonical name, then each
  alias - so terms never combine across two names. A phrase match ranks above an all-terms match of
  the same kind, entities above observations: entity phrase 1.0, entity all-terms 0.9, observation
  phrase 0.7, observation all-terms 0.6, ties by id (P16).
  - The rule only widens: a phrase contains every one of its own terms, so nothing that matched
    before stops matching, and a single-term query behaves exactly as before.
  - Every term is required. Matching any one term would answer `pg-boss crash` with every row that
    says `crash`, and a question made of common words with the whole store; a partial match is the
    semantic surface's job, which ranks by meaning instead of guessing from shared words.
  - Terms are split on whitespace only. `pg-boss` stays one term, and a term is matched as a
    substring, so `crash` finds `crashes`. An inflected form the text does not contain - a Korean
    particle glued to a noun, a plural the text never uses - is not found: that is morphology, which
    this surface does not do.
  - The rule is one pure function in `supragnosis-core` (`KeywordQuery`) that every store adapter
    calls, so two backends cannot disagree about what matches; the port conformance suite holds them
    to it (`search_matches_every_term_in_any_order`), and the recall eval measures it on the
    keyword-only surface (`keyword_recall_finds_the_terms_in_any_order`: reordered and gapped
    queries, recall@5 0.000 under the phrase-only rule, 1.000 under this one).
  - A keyword search with no hits tells the caller the rule - every term must appear - so a model
    retries with fewer or shorter terms instead of concluding the knowledge is absent (P5, P21).
  - Found running v0.4.9's `what-do-we-know-about` against a live store: `pg-boss` found fifteen
    rows and `pg-boss 부팅 크래시` found none, beside an entity named `pg-boss default import 부팅
    크래시` - the whole query was matched as one substring.
- `traverse`: n-hop traversal from an entity (relation-type filter). How the walk is expressed is the
  adapter's business - an explicit BFS in both shipping adapters, a recursive Datalog rule in the
  file-backed adapter that preceded them - while the
  port fixes what it must return: (depth, id) order, nearest-first truncation, and an unprojected
  endpoint traversed through but never described (Section 6, port conformance).

### 4.3 Sync - topology-independent replication
- Each host appends to its local observation log. Observations are **immutable + content-addressed + origin/HLC**.
- Sync = **version-vector delta replication** - nodes exchange `{host_id: max_seq}` with each other and pull/push only the shortfall.
- dedup via CAS (blake3), deterministic order via HLC -> converges to **the same log set -> the same graph** (CRDT-like strong eventual consistency).
- This replication primitive is **independent** of the path (local/server/peer) -> all topologies in Section 5 reuse the same logic.

---

## 5. Connection Topology / Federation (Topology & Federation)

**A single binary, composed roles.** A single supragnosis instance can hold the roles below in overlapping combinations.

- **Local node (always)** - ontologizes that host's knowledge via the embedded store + local MCP (stdio through the bridge, streamable-HTTP on loopback).
- **Sync client** - pull/push its own observation log against a remote (server/peer).
- **Server (hub) node** - aggregates/relays multiple nodes' logs, always available, central authz.
- **Peer** - direct node<->node sync without a center (mesh).

### Supported topologies
1. **Standalone** - local only (offline).
2. **Hub-and-spoke (client-server)** - hosts sync to a central server. The server is the canonical set/relay/always-available.
   Even when hosts are not online simultaneously, they catch up via the server.
3. **Peer-to-peer (mesh)** - hosts sync directly. No center needed, ad-hoc/offline-first.
4. **Hybrid** - some peer directly + also sync to a hub at the same time.

```mermaid
flowchart LR
    subgraph HostA["Host A (node)"]
        A1["Local store + MCP(stdio/loopback)"]
    end
    subgraph HostB["Host B (node)"]
        B1["Local store + MCP(stdio/loopback)"]
    end
    subgraph HostC["Host C (node)"]
        C1["Local store + MCP(stdio/loopback)"]
    end
    Hub[("Server / hub node\naggregate, relay, always-available")]
    A1 <-->|sync API| Hub
    B1 <-->|sync API| Hub
    C1 <-->|sync API| Hub
    A1 <-->|"peer sync (direct)"| C1
```

### Distinguishing the two kinds of connection
| | MCP transport | Sync (federation) transport |
|--|----------------|-------------------------------|
| Target | **agent <-> node** | **node <-> node/server** |
| Protocol | MCP (stdio local via the bridge / streamable-HTTP on loopback and the hub) | a dedicated sync API (HTTP(S), later gRPC) |
| What it does | observe/search/traverse tool calls | observation-log version-vector delta exchange |

> That is, "connecting to a server" is possible at both levels: (a) a remote agent connects to a node's MCP-HTTP,
> (b) a node syncs its log with a hub server. supragnosis supports both.

### Sync protocol (draft)
- `advertise` -> exchange the version vector `{host_id: max_seq}` (a summary of what I have).
- `pull(since)` -> stream in observations from the origin_seq ranges where the peer is ahead of me.
- `push(events)` -> send the ranges where I am ahead. The receiving side dedups via CAS, orders by HLC, then re-materializes.
- Trust: **sign** events with the node keypair -> guarantees source authenticity even through relays/peers.

### Selective sharing
Not all local knowledge should leave -> at the sync boundary, **filter/redact by workspace/sensitivity label**.
A node advertises only the workspaces it will share, and the server enforces per-node access.

---

## 6. Store Selection

**The store is `redb`**: an embedded, pure-Rust B-tree with a single writer and MVCC readers, and no
transitive dependencies. It is the only file-backed adapter; `InMemoryStore` remains for tests and
non-persistent runs. Both are held to the `KnowledgeStore` port by one suite
(`crates/supragnosis-store/tests/port_conformance.rs`) that runs every case against every adapter.

| Criterion | **redb** | CozoDB (used through v0.1.21) | Oxigraph (never adopted) |
|------|-------------------|-------------------|----------|
| Form | embedded key-value B-tree | embedded relational+graph+vector, Datalog | embedded RDF triplestore, SPARQL |
| Vector search | brute-force cosine (no ANN index) | native HNSW | needs a separate component |
| Graph traversal | explicit BFS over a secondary index | recursive Datalog | SPARQL property path |
| Native toolchain | **none** | C++ (cozorocks -> bindgen/libclang) | C (librocksdb) |
| Upstream | actively released | last release 2023-12-11 | actively released |

**Why Cozo was replaced.** Not preference - what its expressiveness was actually spent on was
measured. The adapter ran nineteen query shapes, of which exactly one was genuinely recursive
(`traverse`'s bounded BFS); the rest were point get/put, scans with a workspace filter, a two-rule
union for `relations_of`, and an ANN lookup. No time-travel operator was used at all. And the `query`
passthrough has never been opened (Principles 12/21), so Datalog was an implementation detail of one
adapter rather than a surface anything depended on. Against that, `cozorocks` is a C++ RocksDB bridge
and was the only reason the build required `clang`/`libclang-dev`.

Measured on the read path when both existed (800 observations, release build): `graph` 9.91ms ->
5.64ms, `curation` 22.66ms -> 14.13ms; with vectors attached, `graph` 33.07ms -> 6.20ms, because an
f32 decode costs about 2ns per component against roughly 75ns to parse a JSON float.

**What was given up.** The native ANN index. Semantic retrieval is a cosine scan, which measured
*faster* below roughly 5-6k embedded rows and slower above it (at 20k: 12.4ms with the index, 39.4ms
without). Two things bound the cost: the index engaged only in a `--features fastembed` build, and an
ANN index is a node-local retrieval aid exempt from the convergence norm (Principle 16, 4th revision) -
so adding one back changes no answer the graph must agree on.

**Migration.** v0.1.21 is the last release that reads a Cozo store; its `migrate-store` copies the
log and replays it. This build refuses to start when it finds an un-migrated store rather than coming
up empty beside one (`refuse_unmigrated_store`), which is also what keeps Principle 3's "every
encoding the log has ever used stays readable" honest: the older encodings remain reachable through
the release that wrote them, and skipping it fails loudly. Procedure:
[store-migration.md](store-migration.md). For the redb era the claim is carried differently: a store
records its format, a release refuses one a later release changed past it, and a store each format's
last release wrote is read back by every build ([compatibility.md](compatibility.md)).

> **Alternative condition**: if strict RDF/OWL standards compliance/SPARQL interoperability ever
> becomes a hard requirement, Oxigraph remains the documented alternative. Because of the
> port-adapter structure it is a matter of reimplementing only the `KnowledgeStore` port - which is
> no longer a claim about a shape: the port has now survived one full backend replacement with no
> change in `core` or `engine`, and the conformance suite is what a third adapter would be held to.

---

## 7. MCP Surface (Tools / Resources / Prompts)

### Tools (13 implemented)
| Tool | Role |
|------|------|
| `observe` | ingest a knowledge fragment (free text + optional entities/relations/descriptions/`valid_from`/`valid_to`/`on_behalf_of`/`derived_from`/`confidence`) -> creates an observation, links entities |
| `search_knowledge` | semantic + keyword hybrid search; `scope` = `local` \| `remote` \| `both` (federated retrieval), response labels the `mode` actually used (Principle 16 4th) |
| `get_entity` | open a search hit by its id: an entity + relations + provenance, or an observation in full |
| `traverse` | n-hop graph traversal from an entity |
| `workspace_map` | co-occurrence contexts (hyperedges) for cold-start orientation (Principle 11 second-order structure) |
| `define_type` | extend the T-Box (entity/relation type + mandatory description, workspace-scoped) |
| `propose` | open a canon-change proposal (Principle 23 - [proposal-workflow.md](proposal-workflow.md)) |
| `review` | cast a verdict on a proposal (merge/reject/comment/withdraw) |
| `list_proposals` / `get_proposal` | proposal list / one proposal's folded state |
| `sync_status` / `sync_pull` / `sync_push` | federation (version vector, delta pull+apply, stamped push) |

**Specified but not implemented**: `assert_relation` (subsumed by `observe`'s relations - not a
separate recurring intent, Principle 21), `list_sources` (provenance rides every query response
instead), `query` (the Datalog passthrough escape hatch - deliberately still closed; opening it needs
the authorization guard of Principle 12/21).

### Resources (read-only, addressable)
Implemented:
- `supragnosis://workspaces` - the workspaces that hold knowledge (agent-side discovery)
- `supragnosis://workspace/{ws}/graph` - the ontology graph (node-link projection)
- `supragnosis://workspace/{ws}/hypergraph` - the co-occurrence second-order structure (Principle 11)
- `supragnosis://workspace/{ws}/types` - the type glossary (T-Box, workspace-scoped - Principles 8/11)
- `supragnosis://observation/{id}` - observation (raw text + provenance + derived_from lineage).
  The dereference path for an observation id returned by a search hit - it fulfills the query surface's obligation to
  answer "where did this answer come from" (Principle 2) and the dereferenceability of observation identifiers (Principle 14).
- `supragnosis://entity/{id}` - an entity: the same answer as the `get_entity` tool (the entity, its
  attestations and, for a merged-away id, where it was forwarded), so an entity id a search hit or a
  graph hands out is dereferenceable as Principle 14 asks, not only callable. An unknown id is
  `resource_not_found` saying absence is not a negation (Principle 5).

- `supragnosis://proposal/{id}` - a proposal, read where it lives: the same answer as the
  `get_proposal` tool under `workspace: "*"` (its targets, verdicts, state, belief diff and checks).
  An unknown id is `resource_not_found` saying absence is not a negation.

Specified but not implemented: `supragnosis://workspace/{ws}/summary` and
`supragnosis://workspace/{ws}/canon-policy` (the canon-policy artifact itself is M4 Phase 5).

### Prompts
Four prompts on the local surface ([prompts.md](prompts.md)): `brief {workspace, focus}` (the
`summarize-workspace-knowledge` of earlier drafts, renamed for what it carries - contested points and
open decisions, which a summary would flatten), `what-do-we-know-about {topic}`, `curate
{workspace}` and `review-proposal {id}` (proposal-workflow.md Section 11). Each returns an instruction
and a bounded digest of current state; the client's model writes the answer, nothing is stored
(consolidation.md C11), and a judgment meant to last becomes a proposal the person decides in the
console.

### Long-running tasks / human mediation (Principle 21) - **not implemented**
- Target: `sync` / `consolidate` / bulk reprojection exposed **without blocking**, as pollable **task
  handles** (aligned with the MCP Tasks extension).
  **Today**: `sync_pull` / `sync_push` are ordinary blocking tool calls that return when the round
  finishes. Acceptable while a round is a single delta exchange over a small log; it becomes a real
  Principle 21 violation once a round can outlast a tool-call timeout.
- Target: merge approval / contradiction mediation / trust-tier promotion requesting human confirmation
  at the protocol level via MCP **elicitation (multi-round input)**.
  **Today**: human mediation happens out-of-band in the viewer's curation console (a local
  unix-socket confirmation surface that casts a verdict through `review`, never a direct write). The protocol-level
  elicitation path does not exist, so an agent-only client cannot route a decision to a human.

### LLM-friendly response conventions (Principles 5/21)
- Responses distinguish "not found (unknown)" from "false" (`{found:false}` vs an explicit negative assertion).
- A refused or failed call is flagged as an MCP tool error (`isError`); a not-found answer is a
  result, not an error (design-system.md Section 29.20).
- Failure responses carry "why it failed and what to do differently" so the LLM can self-correct.
- Query results must be able to be accompanied by provenance (source/trust tier).

---

## 8. Technology Stack (Rust crates)

| Purpose | Crate |
|------|----------|
| MCP server SDK | `rmcp` (`server`, `transport-io`, `macros`; `transport-streamable-http-server` in the CLI) |
| Async runtime | `tokio` |
| Embedded store | `redb` (pure Rust B-tree) *(documented alternative: `oxigraph`)* |
| Local embedding | `fastembed` (ONNX, local model, in the release binary - [semantic-retrieval.md](semantic-retrieval.md)); without its files, keyword search |
| Serialization | `serde`, `serde_json` |
| Content-address ID | `blake3` |
| Errors | `thiserror` (library) / `anyhow` (binary) |
| Observability/logging | `tracing`, `tracing-subscriber` |
| Sync transport | `axum` + `axum-server` (in-process `rustls` TLS) + `reqwest` (client) *(later: `tonic`/gRPC)* |
| Node identity/signing | `ed25519-dalek` (event signing, node keypair) |
| Time/identifiers | std `SystemTime` (epoch millis) + `blake3` content addresses / derived ids - no `time`/`uuid` crates |
| Configuration | `toml` + `serde` (`deny_unknown_fields` - a typo cannot silently disable a role) |
| Testing | plain `cargo test` + the in-memory store adapter; property-style convergence tests (no snapshot crate) |

---

## 9. Repository Structure (Cargo workspace)

```
supragnosis/
|- Cargo.toml                 # [workspace] - members: crates/*, e2e
|- docs/                      # architecture.md, principles.md, proposal-workflow.md, federation.md
|- crates/
|  |- supragnosis-core/       # domain models + port traits (zero IO)
|  |- supragnosis-store/      # adapters: redb, in-memory (one conformance suite over both)
|  |- supragnosis-engine/     # service: ingest/project/query/curation/proposals/reproject
|  |- supragnosis-embed/      # EmbeddingProvider adapter (fastembed/hashing/none)
|  |- supragnosis-sync/       # federation: version-vector delta replication, sync API, node signing
|  |- supragnosis-mcp/        # rmcp server: tools/resources + transport
|  |- supragnosis-viz/        # live viewer + curation console (embedded HTML/JS, no build step)
|  `- supragnosis-cli/        # bin: `supragnosis serve|start|sync|reproject|migrate|identity|...`
|- app/                       # desktop shell (Tauri, tray-resident): daemon lifecycle + viz:// -> unix-socket proxy + SSE bridge
`- e2e/                       # real-model measurement suite (scorecard, not a regression guard)
```

Keeping the domain (`core`) pure -> fast unit tests via an in-memory adapter, freedom to swap the store.
`e2e` is deliberately outside `crates/` (the deliverables): it drives live models (Ollama/Anthropic) and
its tests are `#[ignore]`d by default, so it measures behavior rather than guarding regressions.

---

## 10. Configuration & Deployment

Runtime options come from **flags > `SUPRAGNOSIS_*` env > defaults**. Federation is configured by file
only: `supragnosis.toml` at `SUPRAGNOSIS_CONFIG` or `~/.supragnosis/supragnosis.toml`. **No file = a
standalone node** (zero behavior change). Unknown keys are **rejected loudly** - a typo must not
silently disable a role.

```toml
[sync]
share_workspaces = ["supragnosis"]         # whitelist of workspaces to export outward (P17, default: none)
servers = ["https://hub.example:7420"]     # hub(s) this node syncs with
auth_token = "..."                         # bearer presented to the hub
                                           # a self-signed hub is trusted by `ca` in its
                                           # [[sync.server]] entry (insecure_tls is retired)
origin_keys = { }                          # node_id -> public key directory (manual until Phase 5)

[server]                                   # present only when this node runs a hub
listen = "0.0.0.0:7420"
tls_cert = "cert.pem"
tls_key  = "key.pem"
allowlist = [ ]                            # per node: node_id, public_key_hex, bearer_hash, shared_workspaces
```
Node identity is **not** configured: an ed25519 keypair is generated once at `~/.supragnosis/node.key`
(mode 0600) and `node_id = blake3(pubkey)` - self-certifying and immutable (federation.md Section 2).
The older sketch above (`host_id`, `[node] role`, `peers`) is superseded: roles are implied by which
sections are present, and `peers` awaits the P2P phase.

- **Local host (bridge)**: the MCP client launches `supragnosis bridge` as its stdio server (per
  chat). The bridge relays to the standalone daemon below, reading the token from its file on every
  connect, so no client configuration holds a secret ([client-connect.md](client-connect.md) Section 3).
  The **store-opening stdio server** (`supragnosis serve`, or the bare command a client launches
  through a pipe; typed in a terminal it prints its help) remains for where no daemon runs - a CI
  job, a one-off container - and is not recommended beside a daemon, where it would be the second
  writer (client-connect.md Section 6).
- **Standalone daemon**: given `--http` / `SUPRAGNOSIS_HTTP_ADDR` (e.g. 127.0.0.1:7373), it exposes
  MCP **streamable-HTTP** persistently instead of stdio (rmcp `StreamableHttpService` -> axum `/mcp`). Because the daemon is
  the sole holder of the db, the single-process lock problem disappears, and multiple agents connect via
  `claude mcp add --transport http http://127.0.0.1:7373/mcp --header "Authorization: Bearer ..."`
  (without spawning per chat).
  **Loopback and a bearer token** - two guards, because loopback alone answers the wrong question
  (Principle 17): it confines the surface to the local HOST, not to a single user, so on a
  multi-user host any local OS account reached the full tool surface, writes and `sync_push`
  included. That was an overdue M4 entry condition (Section 14). **Repaid**: the daemon now requires
  `Authorization: Bearer <token>` against `~/.supragnosis/mcp.token` (32 bytes of entropy, hex, mode
  0600, in the 0700 `~/.supragnosis` dir - a description until 2026-10, when the directory was found
  0755 and the store file 0644; every writer now closes the directory on start and secrets are
  created 0600 rather than chmodded after), generated once on first start. It is the viewer's repair
  applied to the surface that could not take it - the viewer moved to a unix socket and let the
  file's 0600 mode be the access control, and a daemon MCP clients reach as
  `http://127.0.0.1:7373/mcp` cannot follow, so the confinement moves from the socket to a secret
  that the same file mode protects. The check is the outermost layer, so an unauthenticated request
  is refused before the session bookkeeping can allocate state for it; it answers `401` with
  `WWW-Authenticate: Bearer`, deliberately not the `404` that the stale-session rewrite produces
  (that one means "re-handshake", which here would fail identically). `SUPRAGNOSIS_MCP_AUTH=off`
  disables it for a single-user box - opt-out, like the ingest secret scan, and it warns on every
  start naming what is exposed rather than that a setting is off; anything other than an explicit
  `off` means on, so a typo fails safe. Guarded by `only_the_exact_token_is_admitted` and
  `digest_equality_separates_digests_that_differ_anywhere`. The tool handlers offload
  blocking store calls via `spawn_blocking` to prevent runtime starvation - the Section 14 precondition
  for remote transport, now **discharged**.
  For operations (launchd, etc.) see [`deploy/README.md`](../deploy/README.md).
  - The local daemon's MCP stays loopback-bound, bearer token and all, and MCP never leaves the
    machine: the hub's TLS listener served it to admitted principals until 0.11.0 removed them
    ([remote-server.md](remote-server.md) Section 13).
- **Hub server (implemented, M4 Phase 4)**: the `[server]` section starts the sync API alongside the
  daemon - axum routes `/sync/ping|advertise|pull|push|search` under bearer auth matched against the
  allowlist, then per-workspace authorization. A **non-loopback bind requires TLS and at least one
  admitted node or open invitation** (`validate_bind`), checked at startup and again at serve time; a misconfigured `[server]`
  fails startup loudly rather than running without the role.

### Ontology live viewer (for local inspection)

Given `--viz` / `SUPRAGNOSIS_VIZ_SOCK` (daemon default `~/.supragnosis/viz.sock`), it brings up an
HTTP-over-unix-socket viewer (the `supragnosis-viz` crate) in the **same process** as the MCP server,
over a hand-rolled tokio server with the UI as embedded HTML/CSS/JS assets (no CDN). It draws the
`engine.graph()` projection on a canvas force-graph and refreshes by polling. It is the channel by
which a human visually inspects and curates the knowledge graph; clients are the desktop shell or any
HTTP-over-UDS client (`curl --unix-socket`).

- **Every write is gated or is observe ingest** (Principles 1/23): the viewer never writes the
  projection or the log directly. Its five knowledge-write endpoints all route through the same engine
  surfaces every client uses - `/api/review` and `/api/resolve` cast **verdict observations** through
  `engine.review_proposal` (the Principle 23 gate; resolve also opens the claim_promotion it
  confirms), `/api/propose_merge` and `/api/propose_split` open an entity_merge or entity_split
  proposal (a gate OPEN, not a commit - the verdict stays a separate act), and `/api/reify` asserts a
  group entity through the normal observe ingest (free ingest, Principle 22). One more endpoint writes
  configuration rather than knowledge: `POST /api/peer/share` narrows a peer's shared workspaces in
  `supragnosis.toml`, and the daemon refuses any widening (settings-page.md Section 3.4).
  Everything else is read-only. This bullet used to say "the sole
  write is /api/review"; the write surface grew with M3a/M3b and the sentence had not - what holds
  invariantly is not "one write path" but "no path that bypasses the gate or the observe ingest".
- **Bind policy** (Principle 17): a unix socket only - never TCP. The socket file (0600, in the 0700
  `~/.supragnosis` dir) is the whole access control: the OS admits only the owning user, so every
  request is attributable to the local principal (F19), and the browser-borne attack classes of a
  localhost port (DNS rebinding, CSRF, cross-site fetch) cannot reach it - those defenses were deleted
  with the TCP listener. The hub's read tier (federation Phase 3.5, [remote-viewer.md](remote-viewer.md)),
  which served the same page at `/viz/` to a hub's principals, was removed in 0.11.0
  (remote-server.md Section 13); on this socket a `*` read is the whole store.
  - **Precisely: no THIRD-PARTY origin can reach it.** The desktop shell is a webview that does reach
    the socket - `app/` proxies it through a `viz://` protocol handler, path and query verbatim - so
    "no browser is involved" is not the property that holds. What holds is that the only page on that
    surface is the one the daemon itself serves, so there is no attacker origin for rebinding, CSRF or
    cross-site fetch to come from. The class that survives is **stored XSS in that page**: it renders
    entity names, descriptions and proposal rationale, which under federation are synced,
    attacker-influenceable input. That is why output escaping there is a guarded invariant
    (`viz_source_escapes_untrusted_names`, plus `no-unsanitized` over the innerHTML sinks in CI) and
    not a matter of style. **Repaid**: every viewer response now carries a **Content-Security-Policy**
    (and `X-Content-Type-Options: nosniff`), so the second line of defence no longer rests on nobody
    ever missing an `esc()`. `script-src` is strict - the page carries no inline `<script>`, so an
    injected `<script>`, an `onclick=` attribute and a `javascript:` URI are all refused - while
    `style-src` takes `'unsafe-inline'` for the six generated `style="background:<color>"` spans,
    whose only exfiltration route is a URL fetch that `default-src 'none'` + `img-src 'self' data:`
    already close. Guarded by `every_response_carries_a_script_strict_csp`, which asserts the header
    on the page and on the API responses and pins `script-src` against widening - a policy dies not
    by deletion but by one directive loosened to make a feature work. The **desktop shell forwards
    it**: the `viz://` proxy kept only `content-type` and `cache-control`, so the one surface a human
    actually looks at was the one getting no policy. It now forwards the daemon's verbatim - never a
    restated copy, since the shell shares no code with the server and a second copy would be a second
    thing to keep in step - and applies a tighter shell-authored policy to the splash and error
    bodies it writes itself. This was the CSP half of the federation.md 6d web-hardening checklist,
    due earlier than the Phase 3.5 surface that named it because the shell renders synced content
    today.
- **Independent of the MCP tool surface** (Principle 21): being a separate human-facing channel, it does not add to the LLM's tools.
- **Single-process constraint**: an embedded store admits one process at a time (RocksDB and redb
  alike), so the viewer must be in-process with the server (sharing the same `Arc<Engine>`), and two
  server instances at once would contend for the port/db lock.
- Endpoints (GET except `/api/peer/share`, which is POST - a state-changing GET is acceptable here
  because the socket admits no third-party origin, per the bind policy above): `/` (viewer HTML),
  `/api/graph[?workspace=<ws>]` (unspecified = default
  workspace, `*`/`all`/empty = everything), `/api/hypergraph`, `/api/types`, `/api/curation`,
  `/api/proposals`, `/api/proposal?id=` (one proposal with its computed belief diff and check
  results - per-proposal because a diff is two belief folds),
  `/api/observations` (the observation-log browser - per workspace, or the evidence set behind one
  entity), `/api/explain` (one entity's belief explained: per-field candidates with their effective
  tiers and asserting observations), `/api/review` (the gated verdict), `/api/resolve` (contested-belief mediation:
  propose claim_promotion + Console merge verdict in one act - both gated appended events),
  `/api/propose_merge` (open an entity_merge proposal from a merge suggestion - a gate open, its
  rationale whitelisted to the surface that actually generated the candidate),
  `/api/propose_split` (open an entity_split proposal reversing a committed merge, unmerge.md - a gate
  open with a fixed rationale), `/api/peer/share` (POST: narrow a peer's shared workspaces,
  narrow-only),
  `/api/reify` (hyperedge promotion: assert a group entity + member_of relations as a
  lineage-bearing observation - free ingest, Principle 11/22),
  `/api/workspaces`, `/api/federation`, `/api/about` (the build), `/api/health` (what the store owes
  and last repaid, crash-recovery.md K5), `/api/surface` (which surface the page is on,
  remote-viewer.md Section 3.5), and `/api/events` (SSE live activity stream).
- **Implemented views**: the hyperedge overlay (co-occurrence hulls with density-based opacity),
  the **curation console** (contested-belief and merge-cycle signals with per-value confirm actions
  (M3a), duplicate/grab-bag/orphan signals, proposal list, accept/reject casting a
  verdict, the **computed belief diff and blocking-check results** on the selected proposal (before -> after
  rows; a failing check disables accept), plus the canvas preview - entity_merge fold arrows, tbox_change type
  scope), the contested amber ring on graph nodes with competitor rows in the inspector (M3a),
  the **type glossary** panel, and the
  **federation panel** (this node's id/role, per-hub health and per-workspace version-vector diff,
  known peers with last action). A derived view with no change to the storage model (binary Relation)
  (Principles 1/12): membership is deterministic and the hull shape is a rendering discretion
  (Principle 16). The norm for second-order structure is in [`principles.md`](principles.md) Principle 11.

---

## 11. Cross-cutting Concerns

Each concern names what is built and what is owed; the milestone of an owed part is in Section 14.

- **Provenance/trust/delegation**: every fact carries (acting host, on_behalf_of, workspace, time, trust_tier, and the source and confidence when stated). The effective tier decides belief and display; trust weighting of ranked retrieval is owed (M5/M6, consolidation.md Section 4.3).
- **Bitemporal** (Principle 4): observation = transaction time, relation = valid interval (valid_from/to), both captured. The two time-travel queries `as_of_valid(T)`/`as_of_recorded(T)` are owed (M3c).
- **Contamination defense** (Principle 18): trust tier + `derived_from` lineage are built; quarantine of lineage-less derived assertions and batch retraction by lineage back-tracing (the `recall` effect) are owed (M5). A signature is only transport integrity, not content authenticity.
- **Forgetting/consolidation** (Principle 7): the log is forever, retrieval is finite. Demotion touches only index weights (the log is immutable); consolidation is a deterministic idle-time reprojection that generates signals and candidate proposals and commits nothing; a probabilistic summary is generated node-local on read and never stored ([consolidation.md](consolidation.md) C10/C11).
- **Identity resolution**: canonical key first + embedding similarity only up to candidates, merge finalization deterministic/conservative. Merge history preserved/un-merge possible.
- **Security/privacy**: workspace scoping, an ingest redaction hook, a **sync-boundary filter** (sharing opt-in).
- **Node identity/transport**: node-keypair event **signing** (authenticity), sync over TLS with per-node bearer auth; mutual TLS is not used (the listener asks for no client certificate).

---

## 12. Roadmap (phases)

1. **M0 - Skeleton [o]**: workspace scaffold, `core` models, in-memory store, an `observe`+`get_entity`+`search` (keyword) stdio MCP server. (rmcp 0.16, E2E handshake verified)
2. **M1 - Embedded store [o]**: file-backed adapter (observations/entities/relations), `traverse`,
   file persistence. (E2E verified. Delivered on Cozo/RocksDB; replaced by redb in v0.2.0 - Section 6.)
3. **M2 - Semantic search [o]**: `EmbeddingProvider` (fastembed BGE-small-en-v1.5, 384d) + a native
   HNSW index in the then-current store, RRF fusion of keyword/semantic-observation/semantic-entity lists, 1-hop graph enrichment.
   Retrieval regression set in place (`recall_eval.rs`: mean recall@5 >= 0.9, entity-gold subset >= 0.99).
4. **M3 - Resolution/schema/bitemporal: M3a [o] and M3b [o] done (M3b except IR6), M3c open** (split into slices):
   - **M3a - belief resolution [o] ([resolution.md](resolution.md))**: a replaceable
     `ResolutionPolicy` port with the `TierWeighted` default (effective tier -> ordering HLC -> id;
     confidence carried verbatim, never selecting), receiver-evaluated **effective tier** (a remote
     claimed tier can never evaluate above HostSigned - the read-path repayment of overdue entry
     condition 2 below), contested-belief surfacing where trust ties + merge-cycle surfacing
     (Principle 6), `claim_promotion`/`claim_demotion` commit effects, and the human-direct
     **surface ceiling** so an agent-cast verdict cannot grant HumanConfirmed (Principle 18).
     Closes the "current belief" open decision (Section 13). The belief is policy-current on the
     read path (graph/curation/entity views - continuous fold) and materialized at `reproject`;
     the incremental observe upsert keeps its arrival-order interim within the same transient
     window that already exists (F5).
   - **M3b - identity resolution [o] ([resolution-identity.md](resolution-identity.md)), except IR6**:
     alias accumulation (IR1), the conservative merge band with embedding candidates (generation
     only - commitment stays gated, Principle 15), the unified resolution write path (materialize_entities
     shared by observe and reproject, so incremental == replay - IR3, and write_guard is no longer a
     divergence source), keyword-search alias parity + entity-embedding staleness (the Section 14
     latent conditions, repaid), and T-Box conflict surfacing (Principle 9 minimal + IR5).
     **Deferred to M5**: induced type candidates (IR6) - the recurring-set substrate is already
     surfaced (hyperedges/grab-bags/reify), but naming the induced type is probabilistic and belongs
     with the extractor (resolution-identity.md Section 7 [impl]).
   - **M3c - bitemporal query logic (split from M3b, after it)**: `as_of_valid`/`as_of_recorded`
     time-travel queries and the asserted close of a disproven relation's valid interval - needs
     negation semantics (Principle 5's explicit negative assertion is not yet modeled). Capture is complete, so the deferral stays
     non-destructive (Principle 4).
   - Landed ahead of the milestone: the **hyperedge (co-occurrence second-order structure) projection**
     (`workspace_map` / `hypergraph`) and **reprojection** (`reproject`, the declared first task and
     entry condition) - both were pulled forward because M3.5/M4 needed them.
   - Still open from this milestone: a **type-usage statistics aggregate view** exists only as
     per-graph `type_counts`, not as the induction input specified here (it feeds IR6 -> M5).
   - **Historical note, resolved.** This entry used to read "the resolution layer itself is still
     open - aliases never accumulate, kind is last-write-wins, `canonical_name` is first-write-wins"
     and called M3 the project's critical path, because M3.5 and M4 had shipped on top of an M0-era
     resolution layer and several of their guarantees rested on "one entity name, one spelling"
     holding by luck. M3a and M3b repaid exactly that: aliases accumulate and forward (IR1), kind and
     representative spelling are `TierWeighted` selections rather than write-order artifacts, and one
     shared write path makes an incremental write equal a fresh replay (IR3). The debt is recorded in
     Section 14 rather than deleted, since it is why those two slices exist.
5. **M3.5 - Proposal workflow [o]**: the gateway to canon promotion (Principle 23). Proposal =
   observation event, state = deterministic fold with merge as the absorbing outcome,
   `propose`/`list_proposals`/`get_proposal`/`review`, entity-merge effect with transitive id
   forwarding, read-only curation signals (duplicates/grab-bags/orphans), curation console in the viewer.
   Design -> [proposal-workflow.md](proposal-workflow.md).
   - **M3.5a and M3.5b are both complete** (proposal-workflow.md Section 13 defines the scope):
     M3.5a is the proposal entity, events, fold state machine and claim promotion/demotion; M3.5b is
     the belief diff, the blocking checks, and `propose`/`get_proposal`/`review`. Commit effects
     exist for `entity_merge` (transitive id forwarding) and, since M3a, for
     `claim_promotion`/`claim_demotion`. `tbox_change` and `recall` fold correctly and change
     nothing - and that is not an M3.5 gap: Section 13 assigns those two kinds, the quorum policy
     and the auto-merge executor to **M4+**. The
     **belief diff** exists as a canvas preview in the viewer, not as a computed artifact on
     `get_proposal`: `entity_merge` previews the fold (targets -> canonical), and `tbox_change` previews
     its scope by highlighting the affected edges/nodes carried on the proposal's `affected_types`
     (relation names normalized to the graph's edge kinds). **Repaid**: `get_proposal` now returns a
     COMPUTED diff for the two kinds with a commit effect, and the blocking checks of Section 6 are
     enforced by the fold - see the M3.5 entry in the compliance record below. The shipped state
     machine covers the solo decision rule; the base-frontier machinery (I7/I12, the Stale state)
     did not ship with it and is recorded as debt (Section 14; proposal-workflow.md Section 4
     [impl]).
6. **M4 - Federation [o] Phases 0-4 (the Phase 3.5 read tier was built, then removed in 0.11.0); Phase 5+ pending**: version-vector delta replication +
   sync API (hub-and-spoke), ed25519 per-attestation signing (Principle 2), selective sharing
   (Principle 17), HLC ordering (authoring time; the causal update of I11 is owed) + HLC-ordered
   re-materialization, federated retrieval, legacy-id migration. Design ->
   [federation.md](federation.md).
   - Open: peer-to-peer mesh and hybrid topology; a hub serving people, whose read tier was
     removed in 0.11.0 (remote-server.md Section 13);
     multi-principal governance - the `tbox_change` gate and the log-borne canon-policy artifact
     (Phase 5), which is why deployment is single-principal today; sync/consolidate as **MCP Tasks** and
     human mediation as **elicitation** (Principle 21) - see Section 7.
   - **Not scheduled (2026-10-23): the hub is kept minimal.** It is a hub-and-spoke meeting point for
     one person's machines: device sync and pairing, and nothing more. Each machine uses its own
     daemon and console, and its AI apps reach that daemon through the bridge as before. The remote MCP
     surface (server profiles that send AI apps to a server elsewhere, principals) and the hub's read
     tier, frozen on 2026-10-23, are removed in 0.11.0 (remote-server.md Section 13).
   - **Open (2026-10-23): a hub as the ledger.** The author asked whether a hub should be the ledger,
     with a conflict resolved by choosing local or hub to overwrite. Not adopted for now: sync is an
     append-only union with no replication-level conflict, the one conflict is a contested belief
     the console already decides, and an overwrite would contradict Principles 3, 6 and 16. It waits
     for a concrete case where the union does not serve. Phase 5 and every surface that serves several people on one
     hub - browser access, signed acts, the remote viewer in the app - come due when a second person
     uses a hub, and not before (CLAUDE.md, principles.md Appendix A, assurance against proportion).
7. **M5 - Inference/extraction/contamination defense [ ]**: lightweight inference, the `Extractor` port, mandatory `derived_from` lineage/quarantine/cleanup (Principle 18).
8. **M6 - Forgetting/consolidation [ ]**: deterministic idle-time reprojection + retrieval demotion (Principle 7, sleep-time). Selection of consolidation targets is based on hyperedge stability/corroboration/cohesion metrics (Principle 11 second-order structure). Design -> [consolidation.md](consolidation.md), which also carries the retrieval half of M5's P18 clause and the commit effect M3.5 left `recall` without: all three wait on one mechanism, a per-item retrieval weight. It now exists as a fold and is reported (`demotion_candidates`), and the three clauses stay unmet because nothing consumes it - `fuse_rrf` still fuses by rank position and has nowhere for a weight to enter. A weight that ranks nothing forgets nothing.

---

## 13. Open Decisions

**Decided**
- The identity of the "server" (Section 5): **a supragnosis hub node** for device sync and pairing (integrating an external backend is out of scope). [o] Revised: the remote MCP-HTTP exposure decided here was frozen on 2026-10-23 and removed in 0.11.0 ([remote-server.md](remote-server.md) Section 13); an AI app reaches its own device's daemon through the bridge.
- T-Box bootstrap: **a small default set + extension** - promoted to [`principles.md`](principles.md) Principle 10. [o]
- Embedding default: **local (fastembed)**, behind a compile feature. [o] Resolved in M2 - `fastembed`
  when built with the feature, else `none` (keyword degrade); `hashing` is a deterministic dev
  provider. Client-supplied and remote-API embedding were dropped: a remote API contradicts local-first
  and would make retrieval depend on network reachability.
- The first federation topology: **hub-and-spoke**. [o] Resolved in M4 - a hub gives always-available
  relay and catch-up between nodes that are never online together, and the replication primitive is
  topology-independent, so peer/mesh reuses it unchanged (federation.md).
- Store: **redb** - settled, and the second answer to this question. [o] The file-backed store was
  Cozo/RocksDB through v0.1.21 and is redb from v0.2.0 (Section 6): what the Datalog was actually
  spent on turned out to be one recursive query, while its C++ RocksDB bridge was the only reason the
  build needed `clang` - which it no longer does. Oxigraph remains the documented alternative; no
  RDF/SPARQL requirement has materialized. That the swap left the knowledge model untouched is the
  standing evidence for Principle 12.
- The "current belief" policy on conflict: **tier-weighted** (effective tier -> ordering HLC -> id),
  as a swappable strategy per Principle 1; confidence is carried verbatim but never selects (the
  Principle 2 combining rule, stated explicitly). [o] Decided and implemented in M3a
  ([resolution.md](resolution.md) Section 2).

**Open**
- Whether the **`query` Datalog passthrough** is ever opened, and under what authorization guard
  (Principles 12/21). Deliberately closed so far.

---

## 14. Principle Compliance Status (against [principles.md](principles.md))

Each milestone does not satisfy the entire set of principles at once. Below is a transparent record of
**intentional deferrals** (per the principles' preamble: expedient decisions are not allowed without documentation).

**Currently satisfied (as of M4 Phase 4)**
- Principle 2 (provenance first-class/delegation): every observation carries at least one attestation with
  acting `host` + workspace + `observed_at` + `trust_tier`, and `on_behalf_of`, `source_ref` and `confidence`
  when they were stated;
  under federation each attestation additionally carries `origin_node`/`origin_seq`/`hlc`/`signature`.
  Unspecified confidence is preserved as unspecified (no 1.0 substitution - 4th revision). An observation
  with no attestation is refused at ingest and by the store port (Section 14, entry condition 1).
- Principle 3 (supersede, don't delete + re-arrival merge norm): the log is immutable and content-addressed;
  `absorb` unions attestations and `derived_from` lineage monotonically; the 8th-revision **enrichment
  relation** is implemented element-wise (a sync stamp upgrades an attestation in place rather than
  forking a second one), so the join stays commutative/associative/idempotent. Guarded by a convergence
  test that shuffles arrival order with a seed-fixed LCG (no wall clock, no OS randomness).
- Principle 5 (open world): absence is `{found:false, note:...}`, never an error - and, symmetrically, a
  storage failure is never an empty result (the MCP layer returns a store-failure object; the viewer
  returns 500 with "NOT an empty graph").
- Principle 8 (clarity): `define_type` **rejects a type with no description**; entity/relation descriptions
  are optional at capture and are never erased by a later omission or a blank. The type glossary
  is a deterministic fold over the log, exposed as `supragnosis://workspace/{ws}/types`. Type
  definitions ride the observation log like any other assertion (Principles 1/23: no parallel
  storage). Descriptions are content identity (folded into the observation hash - Principle 14).
- Principles 12/20 (minimal encoding bias/hexagonal): `core` has zero IO dependencies and store
  concepts live only in the `store` adapter. This stopped being a claim about a shape and became one
  that was exercised end to end: a third adapter was added, and then the original backend was
  **deleted** - a different query paradigm, a different storage engine, a different dependency tree -
  with no change in `core` or `engine`. What made that possible is that the Datalog passthrough was
  never opened, so the query language was only ever an implementation detail of one adapter; and what
  made it safe is that the port's contract is checked by one suite every adapter runs
  (`crates/supragnosis-store/tests/port_conformance.rs`), so the demands outlived the backend that
  used to carry them.
- Principle 10 (schema open to extension, closed to modification): the core ontology (Observation,
  Entity, Relation, Provenance, Workspace) is fixed in `core`, while the domain vocabulary extends
  through `define_type` without touching it - a new domain type invalidates no existing observation,
  since the T-Box is a fold over the log like any other assertion, and `define_type` refuses the
  core's own type names (`p10_define_type_refuses_a_core_meta_type_name`). The clause with teeth is "a core
  change demands a migration path": the assertion encoding changed three times across 0.x (the
  description field, type_defs, proposal_events), and `migrate` is that path honored rather than
  promised - it re-creates pre-formula rows under the current content address so they can sync again.
  Guarded by `legacy_id_rows_never_cross_the_wire` and
  `p14_migration_rekeys_an_act_without_duplicating_it`.
  A **fourth** core change had no path and went unnoticed until a real store was inspected:
  `Observation.provenance` became a LIST of attestations (the Principle 3 merge norm), and rows written
  before it held a single bare object. Those rows failed reconstruction entirely - 23 of 141 in the
  author's own store - so they fell out of `all_observations` and `get_observation` and were invisible to
  every fold. `migrate` structurally could not repair them: migration walks `all_observations`, the very
  enumeration an unreadable row drops out of, so the rows needing repair were the ones it could not see.
  The repair was a **read shim** in that adapter, not a migration: migration could not reach a row the
  enumeration drops, while a shim could, and since the log is append-only every encoding it has ever
  used has to stay readable or Principle 3's "nothing is destroyed" quietly stops holding at the
  storage layer. The shim went with the adapter in v0.2.0, and the obligation moved rather than
  lapsing. redb never holds the pre-list encoding - every row in it was written by v0.2.0 or later,
  by a fresh observe or by `migrate-store` re-serializing through the current model - so there is
  nothing for a shim to read; what keeps the dropped encodings reachable is that this build refuses to
  start beside an un-migrated store instead of coming up empty next to it, which forces the read
  through the release that can still do it. Guarded by
  `a_legacy_store_is_recognised_by_its_rocksdb_marker` and
  `an_unmigrated_store_is_refused_with_the_way_out`. Within redb, the encodings a release wrote are
  held by a golden store per format and by known answers for the content id and the signing bytes
  ([compatibility.md](compatibility.md) Sections 4-5).
  Note what this does NOT change, since the blast radius was easy to overstate: keyword and semantic
  search read the observation table's columns directly and never reconstruct, so those rows were always
  retrievable. What was broken is everything downstream of reconstruction - the folds, the log browser,
  `supragnosis://observation/{id}` dereference (so a search could return a hit whose provenance could not
  be inspected, Principles 2/14), and `add_observation`'s merge baseline, which propagates a read failure
  by design and so refused to absorb a re-observation of that content at all.
- Principle 14 (stable identifiers + mechanical enforcement of structural evolution): observation id =
  blake3 content address over (workspace, content, assertions); entity id = canonical-name resolution;
  relation id = normalized kind (independent of spelling jitter). The hash uses length-prefix encoding, so
  planting a delimiter in the content cannot collide an id with another observation (Principle 18).
  `Assertions::hash_into`, `attestation_signing_bytes`, `provenance_order`, and `absorb` **exhaustively
  destructure** their inputs, so adding a model field is a compile error that forces the
  identity-vs-metadata and signed-vs-derived decisions to be explicit. Every entity, observation and
  proposal id the system hands out is a dereferenceable `supragnosis://` URI (Section 7).
- Principle 16 (topology-independent convergence): CAS dedup + HLC total order + deterministic
  re-materialization (`reproject` replays the log in `(ordering_hlc, id)` order). Query responses pin ties
  and truncation by stable id. Per the 8th revision, the two convergence points are distinguished:
  fold-projections (workspaces, types, proposal state) converge continuously, while the materialized
  entity/relation projection converges **at re-materialization**, which the sync apply path triggers.
- Principle 16 (4th revision, two layers of determinism): `search_knowledge` labels the `mode` it actually
  used (hybrid vs keyword), so a client can tell the convergence surface from the node-local retrieval aid,
  and the tool description states that score scale differs per mode. Embeddings deliberately do not
  replicate - they are a node-local retrieval aid, exempt from the convergence norm. The curation report
  applies the same rule to its one embedding-dependent signal: `merge_band`
  (`available`/`embedded`/`examined`/`held_back`) accompanies `merge_suggestions`, so an empty list
  separates "no near pairs" from "no embedder here" from "ran over part of the workspace" from "the
  near pairs are already answered" instead of collapsing them. The other curation signals are
  deterministic and always run; the name-variant ladder, which also leaves out what is answered,
  says how much in `name_ladder` (`held_back`, design-system.md Section 29.28).
- Principle 17 (knowledge sovereignty, sync boundary): sharing is a workspace whitelist defaulting to
  none; `export_delta` returns nothing for a non-shared workspace; the hub authenticates per node
  (bearer) and authorizes per workspace on every route. **Federated retrieval goes through the same
  authorization**, closing the "same knowledge through a different door" concern. A non-loopback hub bind
  requires TLS **and** at least one admitted node or open invitation; the viewer has no TCP listener to
  guard (its public read mode was removed with it, overdue entry 4 below).
- Principle 18 (transport authenticity portion): every exported attestation is ed25519-signed by its
  origin; the receiver **recomputes the content id** from (workspace, content, assertions) before
  verifying, so a forged or stale id never lands; the origin's lineage declaration is inside the signed
  bytes, so a relay cannot forge or strip it undetected.
- Principle 19 (deterministic core, probabilistic edge): embedding is a port. An absent or failing
  embedder degrades to keyword search and never blocks a write; an embedding failure is a warning while a
  store failure is an error - the two are not conflated.
- Principle 21 (narrow surface): 13 tools, each at the granularity of one recurring intent. Tool
  descriptions and failures are written for LLM self-correction. *Not satisfied*: non-blocking
  long-running work and elicitation (Section 7). *Caveat*: "one recurring intent per tool" is a
  **judgment, not a checked property** - the coverage registry files it as unguarded for exactly that
  reason, since a tool count is not a predicate and pretending it is would put a number where the
  argument belongs (Appendix B.1: items that stay judgments legitimately stay judgments). This bullet
  used to read as a satisfied clause, which is the one place the ledger and the registry answered the
  same question differently.
- Principle 11 (second-order structure as induction substrate): the hyperedge projection is implemented as
  a derived view identified by its member set, coexisting with (not replacing) binary Relations, generated
  deterministically, and exposed via `workspace_map` and the hypergraph resource. Membership resolves
  through accepted entity-merges (canonicalized sets union, merged-away rows drop - the former
  follow-up, repaid), and the **reify promotion path** exists: a recurring context can be asserted as
  a group entity + `member_of` relations through the normal observe ingest, `derived_from` naming
  every co-asserting observation (P18 lineage) - the hyperedge stays a derived view; only the
  asserted grouping becomes first-class and is managed like any other edge. Hyperedges themselves are
  deliberately NOT edge-managed (no direct edit/refute surface): a derived view has no state, and the
  management policy is projection hygiene + gated promotion (P1/P19), plus retrieval demotion at M6.
- Principle 23 (gate to canon, *structure*): a proposal is itself an observation; its state is a
  deterministic fold with merge as the **absorbing** outcome (convergent and monotonic); no verdict
  deletes an assertion; the viewer's accept casts a verdict observation rather than writing the
  projection. The belief diff is now a computed artifact and the blocking checks are enforced by the fold.
  *Not satisfied*: commit effects beyond `entity_merge`/`entity_split`/`claim_promotion`/`claim_demotion`,
  and the self-attested marker for the single-person exception (see deferrals).
- Principle 7 (7th revision, consolidation generates but does not commit): curation signals
  (duplicates/grab-bags/orphans/contradictions/merge-cycles) are a **read-only projection** that
  commits nothing, and the curation console routes acceptance through the verdict path. This landed
  ahead of its milestone.
- Principles 1/6/15/18/23 (M3a - belief resolution, [resolution.md](resolution.md)): the current
  belief is computed by a **replaceable pure policy** (`TierWeighted`: effective tier -> ordering
  HLC -> id; confidence carried verbatim, never selecting - the Principle 2 combining rule). The
  tier consumed by resolution and display is the **receiver's evaluation** (a wire claim caps at
  HostSigned; the claimed tier stays verbatim in the log for audit). The stamp-dropping re-key and
  migration paths clamp a carried claim to its pre-strip evaluation and to a merged demotion's
  grant, so an operator act cannot raise what a claim evaluates to (guarded by
  `p18_rekey_and_migration_clamp_a_synced_claim_to_its_evaluation` and
  `p18_a_rekey_or_a_migration_carries_a_demotion_not_a_promotion`). **Contested beliefs are
  surfaced** where trust ties (graph nodes carry contested/competitors; the curation report lists
  all live conflicts and contradictory merge cycles - the Principle 6 introspection query).
  `claim_promotion`/`claim_demotion` have their **commit effects** (a merged verdict sets the gate
  tier the policy consumes; a demotion overrides below base - the fast-path), capped by the
  **human-direct surface ceiling**: HumanConfirmed is grantable only from the console (viz unix
  socket, local principal); the agent MCP path caps at HostSigned. All of it is fold-derived from
  the log (I2/P16 - guarded by the extended convergence tests). The mediation UX: contested nodes
  ring amber in the viewer, the inspector/curation panel shows competitors with a confirm action
  that routes propose + Console verdict through the gate (never a direct write).

**Intentional deferrals (milestone-assigned)**
- Principles 1/6 (assertion<->belief separation, conflict preservation): **repaid by M3a + M3b** for
  entities - the swappable resolution policy computes kind/representative-spelling/aliases, conflicts
  are preserved AND surfaced, and `observe` and `reproject` now share one fold so the incremental
  write equals a fresh replay (IR3 - the arrival-order interim is gone on the local side). Spelling
  variants accumulate into **aliases** (IR1). **Relation attestations - repaid 2026-10-23**: a
  relation carries `attestations`, every attestation of every observation asserting the edge, credited
  once per observation as an entity's provenance is, and the graph's edges count them as `sources`, summed over the rows a merge collapses. The
  edge's tier (the highest effective tier among the observations stating it) and its confidence (from
  `provenance`, the authoring attestation of the HLC-latest asserting observation) are computed as before,
  so accumulating changes what an edge says about its support and nothing about how far it is trusted
  (the author's decision; a corroboration rule for edges belongs with P6's). `get_entity` leaves the
  list off the relations it returns, since each attestation is already an endpoint's provenance. Still open: relations have no belief resolution beyond last-write - deferred with negation
  semantics to M3c/M5 (a relation "conflict" needs an explicit negative assertion to be more than
  coexistence).
  Note: because structured assertions (`assertions` - including entity kind) are enclosed in the observation log exactly as spelled,
  any resolution policy can be applied retroactively by reprojecting the log - the grounds that this deferral is
  non-destructive. **This defense is now discharged rather than promised**: `reproject` is implemented (it was
  pulled forward for M4's re-materialization), so a new resolution policy really can be applied to existing logs.
  **Federation raised the cost of this deferral.** Over exact-name matching, two nodes that spelled the same
  subject differently produced two entities that only a manual `entity_merge` could join. M3b's merge band now
  generates those candidates (resolution-identity.md Section 3), so resolution is the substrate's job as
  Principle 15 asks, and the merge itself stays a verdict (IR2).
- Principle 3 (atomicity of projection merge): an entity upsert splits into two store calls, get -> put, and is not
  atomic - if concurrent observations touch the same entity, the **projection's**
  attestations may be lost. Because the observation log is atomically merged at the store layer, it is safe
  (the Principle 3 item above), and the loss is confined to the derived view and recoverable by reprojection
  - and since `reproject` now exists, that recovery is an actual procedure, not a theoretical guarantee.
  This deferral rested on the deployment fact that "concurrent tool calls are rare (a single stdio client)."
  **Update (introduction of the standalone daemon)**: the MCP-HTTP daemon permits concurrent tool calls, so that deployment
  premise breaks. So a write-serialization lock (`write_guard`) is introduced on the `Engine` to serialize observe's
  log-append + projection-upsert section - preventing attestation loss from concurrent same-entity observations
  (the read path is not locked, so it stays concurrent). M3b replaced the read-merge-write upsert with one fold
  shared by observe and reproject (resolution-identity.md Section 4), and the write section stays serialized by
  that same `write_guard` - the lock was kept, not absorbed.
  **Update (M4)**: `reproject` does **not** take `write_guard`, so a re-materialization concurrent with an `observe`
  can interleave. In practice re-materialization runs either from the CLI with the daemon stopped, or from the
  post-apply sync hook - but that is again a deployment fact, not a guard, and it is the same class of argument this
  section exists to retire. M3's write path was to repay it and shipped without it; it is owed to a store-level
  atomic upsert, the atomic-write follow-up crash-recovery.md Section 2 names.
  **Update (2026-10-23)**: repaid by the lock this section already relies on - `reproject` now takes
  `write_guard` for its whole read-then-write section, so an `observe` waits for it rather than having its
  projection overwritten by a snapshot taken before it. The failure was real: an observe landing between the
  reproject's log read and its write of the row the observe touched was lost from the graph with nothing owed,
  so the graph sat behind its log until the next re-materialization
  (`p3_a_reproject_and_an_observe_do_not_interleave` reproduces it with the lock removed). The cost is that a
  write waits out a reproject: about the per-workspace re-projection time crash-recovery.md Section 4 measures
  (about 2 s at today's scale). The vectors a reproject needs are computed before it takes the lock and used
  only for the text they were made for, as the backfill does (semantic-retrieval.md SR7), so a freshly pulled
  workspace or a changed model does not make writes wait out the embedder. The crash window, a different
  boundary, closed the same day: the engine's writers commit their row and its projection in one store
  transaction (crash-recovery.md Section 3a).
- Principles 3/4 (supersede/bitemporal) *logic*: supersede/retraction observation handling, the asserted close of a disproven relation's valid interval,
  `as_of_valid`/`as_of_recorded` time-travel queries -> **M3c** (split out of M3b, since it needs negation
  semantics rather than identity work - resolution-identity.md Section 8). (Fields were introduced in M1.
  Ingest-surface capture is implemented: `observe`'s relation accepts optional `valid_from`/`valid_to` and encloses them in
  the log's assertions and the projection - separation of capture and processing, a clue of Principle 4.)
  Note the schedule slipped: this was assigned "M3-M4", and M4 shipped without it.
- Principle 7 (forgetting/consolidation): retrieval demotion + idle-time consolidation -> **M6**. The
  generate-side (read-only curation signals) landed early with M3.5; the demotion side is computed and reported
  (`demotion_candidates`, consolidation.md Section 8 step 1) and consumed by nothing yet - a weight that ranks
  nothing forgets nothing.
- Principle 11 (induced schema): the **explicit `define_type` promotion act** is implemented (records entity/relation type
  definitions, workspace-scoped), and the induction **substrate** (hyperedges) now exists. What remains deferred is the
  **automatic candidate proposal** from repeated co-occurrence patterns (hyperedge -> type candidates) -> **M5**.
  M3b delivers everything that candidate needs except the type's NAME, and naming a T-Box type is not a
  deterministic function of a member set - it is the probabilistic extraction the `Extractor` port owns
  (resolution-identity.md Section 7 [impl], IR6). This entry read "-> M3" while Section 12 and the coverage
  registry both said M5.
- Principles 9/23 (T-Box coherence check / gate to canon) re `define_type`: `define_type` still validates only
  **well-formedness** (non-empty name/description, Principle 8) and writes to the canon **directly - the `tbox_change`
  proposal kind has no commit effect** (Section 13 of proposal-workflow.md assigns it, with `recall`, to M4+).
  Since M3.5b a `tbox_change` proposal IS gated by one structural check - a name its own affected_types declare on
  both the entity and relation axes blocks the merge (Principle 9: a structural contradiction is a bug, unlike a
  contradiction between assertions). Since design-system.md step 56 no `tbox_change` merge counts at all until the
  kind has its effect, so the check is shown on the proposal and gates nothing until then. The check is deliberately scoped to the proposal itself, not the live glossary:
  a glossary-scoped check could flip an already-merged proposal to blocked when a later `define_type` lands (the
  merged -> blocked direction I16 forbids), so the cross-glossary collision surfaces as an informative curation
  signal instead (proposal-workflow.md Section 6 [impl]). The rest of T-Box consistency (cyclic subtype / domain-range) stays unimplemented because no subtype
  hierarchy exists to check, and the **self-attested marker** that the single-person exception calls for is
  **still not attached**.
  This was acceptable while the deployment was a single-user workspace; **federation raises the stakes** - in a shared
  workspace any spoke could silently rewrite the vocabulary for everyone, HLC-latest-write winning on every node.
  Enforcing the gate is therefore a federation prerequisite (federation.md Section 1a, F18). -> **M4 Phase 5**.
- Principles 3/15/23 (un-merge must be possible): **repaid.** `entity_split` is a proposal kind with
  blocking and informative checks; a merged one stops its named merge forwarding, the separated pair
  is suppressed as a suggestion so the band cannot ask to undo it, and the act is reachable from the
  MCP `propose` tool and from an un-merge button on a committed merge in the console. Originally read:
  the `entity_split` half of the third gated intent **does not exist**. `PROPOSAL_KINDS` ships five names and the third is `entity_merge` alone, while
  Principle 3 requires that "un-merge must be possible", Principle 15 requires a wrong merge and a wrong
  split to be "both reversible", and proposal-workflow.md Section 3 names the kind "entity-merge /
  split". A merge is therefore the one canon change with no way back, and P23's "every proposal kind
  the surface accepts has a commit effect" is the same hole from the other side. The mechanism is
  cheap - `merge_forwarding` is a single chokepoint and the store port has no delete, so the separated
  rows are still there - and the cost was in the decisions [docs/unmerge.md](unmerge.md) fixes, of
  which the merge band re-suggesting a pair a human just split is the one that bit.
- Principle 13 (rigidity - essence vs role): no enforcement exists; `define_type` treats it as a written guideline only.
  There is no subtype hierarchy in the T-Box today, so the principle has nothing to bite on yet -> revisit when
  subtyping is introduced.
- Principle 15 (resolution is the substrate's responsibility): **repaid by M3b**. Entity identity is
  still exact canonical-name match, but the **conservative merge band** now generates entity-merge
  candidates from name-embedding similarity (a curation signal, `merge_suggestions`) - the substrate
  proposes, the gate commits (IR2). Aliases accumulate and forward (IR1/P14). What is intentionally
  NOT done: automatic merge (the top-band auto-merge executor stays M4+, I15 re-validation).
- Principle 18 (contamination defense) *logic*: **partially repaid by M3a** - the tier now decides
  resolution weighting and display through the receiver-evaluated **effective tier** (the
  max-over-claimed-tiers representative computation is retired; a wire claim caps at HostSigned),
  and tier promotion exists as an explicit gated act with the human-direct surface ceiling. Still
  open -> **M5** (with the extraction port): quarantine of lineage-less derived assertions, lineage
  back-tracing cleanup (sanitize, the `recall` effect), and trust-weighted **search/retrieval ranking**
  (the tier weights belief selection today, not the ranked retrieval surfaces).
- Principle 3 (the destruction-demand exception) - **unscheduled**: the tombstone (the absorbing record left by a
  regulation/privacy destruction demand, including its sync propagation and re-ingest refusal) exists only in
  principles.md. No milestone owns it. This is the one deferral in this ledger with no assigned repayment point;
  it must be scheduled no later than the first multi-principal federation deployment, because that is when a
  destruction demand can first arrive from a principal who is not the node's operator.
  **Now owned: M4 Phase 5.** That phase IS the first multi-principal deployment, so the condition
  above already named its own due date without anyone writing it down - which is exactly how an
  unscheduled item stays unscheduled. Recorded here so the ledger has no entry without a repayment
  point. **Specified in [excision.md](excision.md)**, which also records the demand that arrives before
  any regulator does - a secret an agent observed while working (P22 makes capture a by-product, so
  eventually one of them reads a credential) - and the ordering that follows from it: an ingest
  redaction hook, then detection without destruction, then containment, then excision. A partial
  excision is worse than none, because it reports a removal it did not perform (E9).
- Principle 21 (long-running tasks/human mediation): MCP Tasks exposure of sync/consolidate, merge/contradiction/promotion elicitation -> **M4 remainder** (see Section 7).
- Principle 17 (the secret-redaction hook at ingest): **met** - credential-shaped text is refused at
  every local ingest door, never rewritten (P1 forbids transforming before the log; a rewrite would
  also move the content address). Deliberately absent from the sync apply path, because a detector's
  patterns grow and acceptance must not become version-dependent (P16). Patterns are narrow by design:
  a generic entropy heuristic fires on hashes and ids, and a detector the operator learns to override
  is worse than none. Defence in depth, not a replacement for the sharing filter - and the reason it
  comes first is that the removal path it backstops does not exist ([excision.md](excision.md)).
- Principle 22 (a byproduct of work): partially met - the curation console surfaces curation as micro-decisions, and
  the MCP prompts (Section 7, prompts.md) bring the brief, the curation pass and a proposal's review to where the
  person already works. What is still owed is the agent-side half, which only tool descriptions can carry (P22):
  descriptions that make an agent observe and search *during* its own work without being asked -> revisit when
  the tool descriptions are next revised.
- Principle 23 (the gateway to canon) *enforcement*: the structure is in place, and **four kinds now
  have effects** - `entity_merge` (id forwarding) and `entity_split` (its reversal, unmerge.md), and
  since M3a `claim_promotion`/`claim_demotion` (the gate tier, surface-capped); `tbox_change`/`recall`
  have no effect (-> M4 Phase 5 / M6 step 5), and since design-system.md step 56 the fold counts no
  merge of either and no surface casts one until each has its effect. The **belief diff** is
  now a **computed artifact** on `get_proposal`, so "no merge without a diff" is a property of the gate rather than a UI
  convention: gate proposals report the tier moves and the beliefs they overturn (carrying contested before/after, so
  Section 5 item 3 falls out of the same comparison), and `entity_merge` reports the references that rewire and which
  edges become self-loops and therefore vanish from the graph. Both sides run the same `belief_fold` with a single
  input varied - the grants for a gate proposal, the forwarding map for a merge - so the "after" side IS the code path
  a merged verdict takes and cannot promise an outcome the merge would not deliver. The **blocking checks** of
  Section 6 are enforced as well (referential integrity, canonical-target well-formedness, T-Box axis collision):
  recomputed by the fold rather than read from a `check_reported` event (I13), so a merge verdict on a failing
  proposal folds to `blocked` instead of `merged` - and the commit-effect folds (gate grants, merge forwarding)
  consult that same folded state, so a blocked merge also grants and rewires nothing (the state fold and the effect
  folds give one answer to "did this merge commit"). The fold is the enforcement point on purpose - a replicated
  verdict arrives as an observation and never passes through `review_proposal`, so a gate living there would not be
  a gate. Still open: the informative checks (impact analysis, trust profile) and the authority check;
  self-approval is not prohibited.
  Also still open, and previously unrecorded in this ledger: the **base-frontier machinery of the state machine**
  does not exist. A proposal never pins its base at open (I7), the Stale state is never computed, and a verdict is
  not bound to the base it reviewed (I12) - so an approval of a stale diff can still merge. Of the validity
  conditions in proposal-workflow.md 7.1 the fold checks only (b), the blocking gate: (a) authority is the
  self-approval gap above, (c) base match and (d) the Open-state check are unimplemented - one concrete consequence
  of the missing (d) is that a merge verdict cast after a withdrawal still folds to merged, an edge the Section 4
  state machine does not have (`review` refuses such a merge on the local write path; one that arrives replicated
  still commits) - and (e) automatic-verdict routing re-validation (I15) rides the auto-merge executor
  already recorded as M4+. Low-stakes while solo (proposer and reviewer are the same principal, so a stale-diff
  approval is self-inflicted), and coming due with multi-principal operation.
  -> **M4 Phase 5** (with the quorum/revise rules of proposal-workflow.md Section 13).
  Moreover the fold **hardcodes `self_attested: true` on every proposal view** regardless of whether the reviewing
  principal differs from the proposer - as a solo-mode blanket label it is honest, but it is a view-level flag, not
  the log-borne marker the exception calls for, and it cannot distinguish a genuinely reviewed merge from a
  self-approved one. When multi-principal support lands, this flag must be **computed** from the proposer/reviewer
  delegation chains, or it will label reviewed merges as self-attested (the inverse error).
  The **recall verdict's non-delegability** (a human's direct act) now has its local mechanism: the fold counts a
  recall merge only when the verdict carries the engine-stamped console marker (resolution.md Section 6) and
  demotes any other to a comment, and the agent surface refuses to cast one (since design-system.md step 56,
  every recall merge is a comment until recall has its effect, which this rule then guards) - so a recall merge that reached the
  log through MCP before this guard, or arrives replicated without the marker, never folds to merged (guarded by
  `i17_a_recall_merge_without_the_console_marker_never_folds_to_merged` and
  `i17_the_agent_surface_refuses_a_recall_merge_and_the_log_is_unchanged`). It was built while `recall` still
  has no effect, on purpose: the day the effect lands, no merge that an agent cast earlier can fire. What stays
  owed is the principal-signed act (federation.md F20 strength (ii)) that replaces marker trust under
  multi-principal federation. -> **M4 Phase 5**.
  The **console marker proves a path, not a person**, on a single machine too. The console's socket is
  0600, open to every process of the owning OS user, and the coding agents this product serves run as
  that user with a shell, so one request to the socket casts a console verdict - a `human_confirmed`
  promotion now, and a recall merge once recall has its effect. What stands in its way today is that
  the MCP path caps a promotion at `host_signed` and the agent-facing text tells every agent the act
  is the person's (resolution.md Section 6). Telling a
  person from their own processes takes an act only the person can perform: a socket peer that must be
  the signed app, or a key behind Touch ID that signs each confirmation. Owed; **revisit when** an
  agent is seen casting a console verdict, or a second person's confirmations must be told apart.

**Milestone entry conditions (when deferrals are repaid)**

Deferrals are not indefinite. Among the items above, those whose defense rests on "harmless because the state is
currently unreachable" are repaid as the **entry conditions** of the milestone that makes that state reachable.

The point of this ledger is that an entry condition comes due **when the state becomes reachable, not when it becomes
convenient**. M4 shipped without three of its entry conditions, and they are recorded below as debt, not
silently re-scheduled. None is overdue now: entries 1 and 3 are repaid, and what remains of entry 2 is
Phase 5's.

**Repaid [o]**
- Reprojection (`reproject`) is implemented, and `all_observations` was added to `KnowledgeStore` as its prerequisite -
  the M3 first task, pulled forward because M4's re-materialization needed it.
- The random-order convergence property test exists (seed-fixed LCG shuffling in `core`, plus sync convergence tests),
  discharging the Principle 16 test obligation. Partition injection is now exercised for the fold
  surfaces - `i8_blocking_check_conclusion_is_arrival_order_independent` delivers one event set whole,
  reversed, and one event per batch. The batch-partitioned graph-identity sliver is now closed too:
  `p16_partitioned_and_duplicated_delivery_converges` compares the two nodes' graphs **serialized
  whole** rather than by shape, so belief values, contested flags, effective tiers, aliases and edge
  metadata are inside the equality. Shape-only comparison is not a smaller version of this check but a
  different one - it is what let an order-dependent duplicate-edge pick sit in `graph` while the P16
  suite stayed green.
- Every "guarded by <test>" claim in this ledger is now **actually enforced**: `.github/workflows/rust.yml`
  runs clippy and the test suite on push and PR. Until it existed, CI built release binaries and linted the
  viewer's JS but ran no Rust test, so each guard held only while someone remembered to run it - which is
  how the Principle 16 determinism guard `aliases_accumulate_and_converge` sat failing roughly 1 run in 8
  unnoticed. A guarantee that nothing checks is a guarantee only on paper.
- Blocking store/embedding calls are behind `spawn_blocking` on every MCP tool handler - the remote-transport
  precondition.
- The sharing opt-in whitelist and sync-boundary filter exist, and federated retrieval is governed by the same
  authorization (Principle 17 at the sync boundary).

**Overdue [x] - declared as M4 entry conditions, but M4 Phases 0-4 shipped without them**
1. **At least one provenance, enforced at the schema level** - REPAID. It was a guarantee of engine
   construction only, and M4 opened exactly the predicted bypass: `apply` builds an `Observation` from wire
   events. The type still permits an empty list, so the shape is refused where an observation enters:
   `check_well_formed` (the ingest check `apply` runs, which used to pass an empty list vacuously) and
   every store adapter's `add_observation`, before anything is written (Principle 2; guarded by
   `p2_an_observation_without_an_attestation_is_refused_at_ingest` and the port conformance case
   `an_unattested_observation_is_refused`).
2. **The receiving node does not re-evaluate `trust_tier`.** PARTIALLY REPAID (M3a, read path): every
   read surface now consumes the receiver-evaluated **effective tier** - a synced claim caps at
   HostSigned regardless of what it self-declares, and the representative-tier max-over-claims is
   retired ([resolution.md](resolution.md) Section 3). The apply path still stores the claim verbatim,
   which is now **by design** (log data, audit - F13), not a deferral. What remains for **Phase 5**:
   canon-policy-based evaluation (principal-to-key bindings deciding what a remote verdict/marker may
   grant - today a replicated console marker is honored under the single-principal premise).
3. **Cross-adapter `traverse` parity for dangling relation endpoints** - REPAID. A relation endpoint with
   no projected entity row is now **dropped by every adapter and traversed through** (the rule is a case
   of the port conformance suite, `traverse_passes_through_an_unprojected_endpoint`, so a new backend
   inherits it rather than rediscovering it), so a node behind the
   gap stays reachable while nothing is invented about the gap itself. Cozo's final rule already
   inner-joined `*entity`; the InMemory adapter was the outlier, emitting a hit whose `name` was the empty
   string - a node claimed to exist under a blank name. Dropping is also what `graph()` and `curation()`
   already do with an edge whose endpoint falls outside the node set, so the three projections now agree.
   The cross-adapter parity test that pinned this went with the second file-backed adapter in v0.2.0;
   the conformance case named above is what carries the rule now, and it carries it for every backend
   rather than for the pair that happened to exist. Sync's partial-ingest state, the condition that
   made this reachable, no longer splits the answer by adapter (Principle 16).

**Overdue [x] - from "on introducing remote transport"**
4. **No transport-aware guard confines workspace-scope-less global queries to the local trust surface** - RETIRED by
   removing the reachable state, not by building the guard: the viewer's TCP listener and the `SUPRAGNOSIS_VIZ_PUBLIC`
   opt-in were deleted when the viewer moved to a local unix socket, so `GET /api/graph?workspace=*` is once again
   reachable only by the local principal. The guard itself is still owed: the moment federation Phase 3.5 opens the
   authenticated network read tier, workspace enumeration and `workspace=*` MUST be filtered by that user's grants
   (already stated as a Phase 3.5 requirement in federation.md 6d).
   **Correction (2026-08): the retirement covered one of the two surfaces.** The MCP streamable-http
   daemon still served the same workspace-scope-less queries (`search_knowledge` with no workspace,
   `workspace_map` over `*`, the workspaces resource) - and every write tool - on loopback TCP with no
   auth, so on a multi-user host any local OS account reached them. Loopback is host-local, not
   single-user, and the P17 registry row that used to cite the viewer/sync guards as covering "the
   local read surface" over-claimed exactly this.
   **REPAID (2026-08)**, by the second of the two routes this entry named: an auth layer rather than a
   unix-socket transport, because MCP clients reach the daemon over HTTP and cannot speak the socket.
   A per-node bearer token at `~/.supragnosis/mcp.token` (0600) is now required on every request, so
   the confinement the viewer gets from its socket file is the same one this surface gets from its
   token file - one OS user, enforced by the OS. Section 10 carries the mechanism and the opt-out.
   What is NOT repaid by this and stays owed for federation Phase 3.5: the transport-aware guard
   proper - once the authenticated network read tier exists, workspace enumeration and `workspace=*`
   must be filtered by *that user's grants* rather than admitted wholesale to whoever holds the local
   token (federation.md 6d). A single-user gate is not a per-principal one; it is what makes the
   deployment single-principal, which is the premise the rest of this ledger already rests on.
   **REPAID for the network read tier (remote-viewer.md).** The hub's `/viz/` resolves every
   workspace against the reader's grants: enumeration is the grants, an omitted workspace is the
   first grant, `*` is the union of grants computed one workspace at a time, an id outside the grants
   reads as an unknown one, and the event stream carries only observes in the grants. The read tier
   and its tests were removed in 0.11.0 (remote-server.md Section 13); the P17 registry row now
   rests on federated retrieval over sync.

**Repaid by M3b (formerly M3 latent conditions)**
- Keyword-search alias parity - REPAID: the file-backed search matches aliases as InMemory does (an
  alias pass over the workspace's entity rows), guarded by `search_matches_canonical_name_and_alias`
  in the port conformance suite, so every adapter inherits it. (The original per-adapter guard was
  named here long after it was gone; the conformance case is the one that runs.) Now that aliases actually accumulate (IR1), the condition became reachable and was met in
  the same slice.
- Entity-embedding recomputation on text change - REPAID (IR4): `materialize_entities` recomputes the
  name-meaning vector only when `canonical_name + aliases` changed since the stored row, so it is
  never silently stale. Guarded by `embedding_recomputed_on_alias_change`.
- `canonical_name` representative-spelling determinism - REPAID (M3a for `reproject`, M3b for the
  incremental path): both paths now run the same `materialize_entities` fold, so the incremental write
  equals a fresh replay (IR3, `incremental_write_equals_replay`). The F5 transient window that
  affected the incremental path is closed on the local side; the cross-node window (stamps arriving)
  still converges at re-materialization as specified (8th revision).
- Entity projection write atomicity - the read-merge-write field-wise upsert is GONE: `observe`
  re-projects the touched entities from the log through the same fold `reproject` uses, so there is
  no field-wise interim to lose under concurrency, and the section stays serialized by the engine
  `write_guard`. A store-level atomic upsert would still be a refinement, but the divergence this
  condition guarded against no longer exists. The same boundary under a crash rather than under
  concurrency - append committed, projection not - was unguarded until 2026-10: it is now repaid by
  the owed-projection ledger at the next open ([crash-recovery.md](crash-recovery.md)), and since
  2026-10-23 the engine's writers commit the append and its projection in one transaction
  (crash-recovery.md Section 3a), so for them the boundary no longer exists.
