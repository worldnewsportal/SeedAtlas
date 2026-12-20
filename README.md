# SeedAtlas

A mobile-first Minecraft 26.3 seed discovery workspace, with GitHub Pages and GitHub Actions compute.

## Engine target

SeedAtlas targets **Minecraft Java Edition 26.3** and **Sunrise**, the Rust reimplementation in [sunrise-org/sunrise](https://github.com/sunrise-org/sunrise), pinned to commit `206002f75491e35945f17d62335632c81f4a8c73`.

The Sunrise project reports matching spawn, biome cells and structure starts in its tested world-comparison cases. It also documents remaining full-generation differences, especially decoration-order-dependent trees/features and a small number of block differences. SeedAtlas therefore claims exact parity only for spawn, biomes and structure placement.

## What is real now

**SeedAtlas is a working seed finder.** The Rust worker depends directly on Sunrise's world generator (`sunrise-world`, the same git revision the benchmark pins) and the **SeedAtlas · Seed search** workflow really scans seeds on GitHub-hosted runners:

- **Real spawn search** for every candidate seed (Sunrise's `NoiseSpawnFinder`, the same algorithm the game uses).
- **Real structure placement**: rule evaluation walks Sunrise's `locate` (vanilla `findNearestMapStructure`) around the real spawn, with exact block distances, include/exclude, per-structure counts and prefix matching for grouped structures such as `minecraft:ocean_ruin`.
- **Real biome sampling**: noise biomes are sampled on a deterministic quart grid around the real spawn at heights 64 and 112, with an adaptive spacing (radius/100, clamped to 64-320 blocks) or your own `biomeSampleStepBlocks`.
- **Search space**: `seedRange` from `50000` to `10000000` by default, `candidateBudget` of 50,000-10,000,000 seeds actually inspected, `spawnRadiusBlocks` constraint, `AND`/`OR` rule logic, up to **20 parallel Actions runners x 4 threads**.
- **Results**: every shard uploads a report with the seed, the real spawn coordinates and the evidence (found biomes/structures with positions and distances); a merge job produces one `seedatlas-matches` artifact and a run summary.

## How to run a real search

1. Open the site, build your conditions, and **Export search query**.
2. Commit the JSON under `queries/` (or paste it into a new file).
3. Open **Actions → SeedAtlas · Seed search (Sunrise 26.3)** → **Run workflow**, and enter the query path, e.g. `queries/example.json`.
4. Watch `SCAN-PROGRESS` lines in each shard log for live seeds/second and match counts.
5. Download the **seedatlas-matches** artifact: `seedatlas-matches.json` lists every matching seed with spawn and evidence.

The workflow prepares the **official Minecraft 26.3 server resources** from Mojang's server jar using Sunrise's own `sunrise-prepare`, then runs the scanner against them. Prepared resources are cached across runs.

## Throughput and honesty

- Per-seed cost is dominated by the spawn search, biome sampling and structure spirals; expect roughly hundreds to a few thousand seeds per minute per runner depending on rule radii. Size `candidateBudget` accordingly: 50,000-500,000 seeds is a comfortable first search.
- Structure and spawn checks are exact. Biome rules are evaluated on a **sample grid**: a biome must carry at least one sampled column, so tiny pockets smaller than the sample spacing can be missed. Structure placement and spawn are not approximated.
- A 10,000,000-seed budget is supported by the engine and sharding, but at measured throughput it can take many hours across the 20-runner ceiling; check `SCAN-PROGRESS` seeds/second before committing to it.

## Other workflows

- **Sunrise world-generation benchmark**: real chunk generation with per-stage timings (calibration, unchanged).
- **Validate query and partition seed range**: query validation and signed 64-bit-safe shard planning.
- **Pages**: pushes to `main` build and deploy the static site (Settings → Pages → GitHub Actions).

## Query format

See [schemas/search-query.schema.json](schemas/search-query.schema.json) and [queries/example.json](queries/example.json). Rules carry registry identifiers (`minecraft:cherry_grove`, `minecraft:village`); short display names are normalized by the scanner. `status: "seed-search"` marks executable queries.

## Compatibility policy

See [compatibility policy](docs/COMPATIBILITY.md) and [engine roadmap](docs/ENGINE-ROADMAP.md). The engine is pinned to the Sunrise revision above; results record `sunriseRev` and Mojang's `dataVersion` so every match is reproducible.
