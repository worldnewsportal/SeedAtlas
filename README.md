# SeedAtlas

A mobile-first Minecraft 26.3 seed discovery workspace, with GitHub Pages and GitHub Actions compute.

## Engine target

SeedAtlas targets **Minecraft Java Edition 26.3** and **Sunrise**, the Rust reimplementation in [sunrise-org/sunrise](https://github.com/sunrise-org/sunrise). Sunrise is not a separate unrelated Rust game engine.

The Sunrise project reports matching spawn, biome cells and structure starts in its tested world-comparison cases. It also documents remaining full-generation differences, especially decoration-order-dependent trees/features and a small number of block differences. Therefore SeedAtlas must not claim that every generated block is always identical across all seeds and coordinates.

Pinned Sunrise source used for the first calibration workflow:
`206002f75491e35945f17d62335632c81f4a8c73`

## Implemented

- Responsive React + TypeScript search workspace.
- Biome and structure condition builder with include/exclude, distance and count.
- Signed 64-bit seed inputs preserved as strings.
- Requested candidate budget configurable from 50,000 to 10,000,000 in the query designer (planning metadata only at this stage).
- Query JSON export and strict JSON Schema.
- Rust CLI query validation and overflow-safe seed-range partitioning.
- GitHub Actions Rust worker tests and Pages build.
- **Real Sunrise world-generation calibration workflow**: builds Sunrise's `sunrise-world` chunk-generation benchmark, prepares the pinned 26.3 server resources from Mojang's official server jar using Sunrise's own preparer, generates actual chunks, and saves measured throughput as an artifact.

## Important: what is not implemented yet

The benchmark workflow is a genuine chunk-generation benchmark, **not yet a seed-search engine**. It does not scan 50,000–10,000,000 distinct seeds or evaluate all biome/structure rules. The current Rust worker still validates and partitions query ranges; it does not return matching seeds. The map canvas is illustrative, not a generated world map.

Do not treat the benchmark's chunks/second as seeds/second. A seed-search throughput measurement must be taken after the actual candidate-filtering pipeline is implemented.

## Run the real Sunrise benchmark

1. Open **Actions → SeedAtlas · Sunrise world-generation benchmark**.
2. Select **Run workflow**.
3. Choose a seed, chunks per side, and thread count.
4. Wait for the workflow and download the `seedatlas-sunrise-benchmark` artifact.
5. Read `seedatlas-sunrise-benchmark.log` for the actual chunks/second and per-stage timings.

The workflow uses GitHub-hosted standard runners. The Free plan currently allows up to 20 concurrent standard jobs; each standard Ubuntu runner has 4 vCPUs and 16 GB RAM, and each job is limited to six hours. Standard runner usage is free and unlimited for public repositories, subject to GitHub's fair-use policy and runner availability. The search planner allows up to 20 target workers to match that concurrency ceiling.

## Query worker (planning only)

1. Export a query from the website.
2. Add the JSON file under `queries/`.
3. Open **Actions → Validate SeedAtlas query and partition seed range**.
4. Run it with the query path, for example `queries/example.json`.
5. Download the shard manifest.

This validates and partitions a range; it does not generate worlds or find seeds.

## Deploy the website

In repository **Settings → Pages**, set the source to **GitHub Actions**. Pushes to `main` build and deploy the static site.

## Roadmap

1. Measure Sunrise 26.3 chunk-generation performance on GitHub runners. (current milestone)
2. Implement a Sunrise-backed biome candidate scanner with deterministic resource/version fingerprints.
3. Implement structure-start scanning and exact distance/count evaluation.
4. Add bounded, resumable seed batches, checkpoints, cancellation and merged result artifacts.
5. Add generated map tiles from actual chunk output.
6. Add Java 26.3 differential fixtures and explicit parity-scope labels.

See [compatibility policy](docs/COMPATIBILITY.md) and [engine roadmap](docs/ENGINE-ROADMAP.md).
