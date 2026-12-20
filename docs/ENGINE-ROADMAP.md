# SeedAtlas engine roadmap

## Milestone 1 — actual engine calibration

- Pin Sunrise source commit and Minecraft 26.3.
- Prepare the pinned server-side world-generation resources using Sunrise's `sunrise-prepare`.
- Build Sunrise's real `sunrise-world` chunk-generation benchmark.
- Generate chunks on GitHub-hosted runners and archive measured chunks/second and stage timings.
- Keep this separate from seed-search throughput.

## Milestone 2 — candidate scanning

- Use Sunrise's public world-generation APIs directly, not a synthetic or unrelated generator.
- Add biome sampling and structure-start extraction with exact versioned registry/resource data.
- Test against Sunrise's own parity fixtures and known vanilla outputs.
- Define precisely what "within distance of spawn" means and how biome area/count is measured.

## Milestone 3 — resumable distributed search

- Partition inclusive signed 64-bit seed intervals without gaps or overlaps.
- Use bounded batches, with checkpoints persisted as workflow artifacts.
- Retry failed shards idempotently; merge and de-duplicate results deterministically.
- Support cancellation and restart from the last completed checkpoint.
- Enforce a maximum runner matrix and avoid unbounded workflow fan-out.

## Milestone 4 — real map and result verification

- Generate map data from actual chunk/biome/structure output.
- Export verified seeds to CSV and JSON with generator commit and query fingerprint.
- Keep terrain/biome/structure parity labels separate from decoration-sensitive full-block parity.

## Capacity rule

Do not promise a 10-million-seed runtime from chunks/second. Measure candidates/second for the actual candidate scanner, then estimate:

`estimated_seconds = requested_seed_count / measured_candidates_per_second / effective_parallelism`

Also account for resource preparation, startup, queue time, artifact upload, failed shards and the six-hour per-job ceiling.
