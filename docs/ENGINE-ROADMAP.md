# SeedAtlas engine milestones

## Phase 2 — deterministic query validation and worker partitioning

Delivered in this commit:
- A strict query schema for edition/version/range/filters.
- A Rust CLI that validates exported query JSON.
- Signed 64-bit seed parsing without JavaScript-number precision loss.
- Overflow-safe partitioning across 1–16 non-empty worker shards, including the entire signed 64-bit seed space.
- Unit tests for full-range coverage and tiny ranges.

This phase does **not** execute world generation or claim seed matches. It creates the validated, reproducible job boundary needed by the generator.

## Phase 3 — Java 26.3 reference generation
- Integrate a pinned Java 26.3 worldgen adapter.
- Evaluate biome and structure rules against the real generator.
- Store a query fingerprint, exact engine build, data-pack hashes and candidate evidence.
- Add known-seed regression fixtures and compare generated chunks against vanilla.

Candidate reference: `chunker-worldgen` 0.2.1, which documents Java 26.3 support and differential checks. It is a separate project and is not the Rust Edition engine.

## Phase 4 — Rust Edition differential verification
- Pin the exact Rust Edition commit and its matching Java target.
- Run the project's own worldgen parity harnesses.
- Export comparable chunks from both engines for the same seed/settings/coordinates.
- Compare biome IDs, block states, structure starts and pieces; report mismatches by coordinate.
- Only certify the tested scope. Never infer complete equivalence from partial parity.

## Phase 5 — real map and search jobs
- Generate map tiles from verified world data.
- Run shard jobs in parallel and persist checkpoints/results as workflow artifacts.
- Reassemble, deduplicate and re-verify candidates.
- Keep the UI read-only for results; no private token in GitHub Pages.

## Security and resource limits
GitHub Actions is the worker host, not a permanent backend. Public static pages cannot safely store a private PAT. Dispatch is currently a manual GitHub Actions operation. Runner parallelism and minutes are subject to GitHub plan/repository quotas; no throughput guarantee is made before benchmarking.
