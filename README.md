# SeedAtlas

A mobile-first Minecraft 26.3 seed discovery workspace, with GitHub Pages and GitHub Actions compute.

## Engine target

SeedAtlas targets **Minecraft Java Edition 26.3** and **Sunrise**, the Rust reimplementation in [sunrise-org/sunrise](https://github.com/sunrise-org/sunrise), pinned to commit `206002f75491e35945f17d62335632c81f4a8c73`.

The Sunrise project reports matching spawn, biome cells and structure starts in its tested world-comparison cases. It also documents remaining full-generation differences, especially decoration-order-dependent trees/features and a small number of block differences. SeedAtlas therefore claims exact parity only for spawn, biomes and structure placement.

## What is real now

**SeedAtlas is a working seed finder.** The Rust worker depends directly on Sunrise's world generator (`sunrise-world`, the same git revision the benchmark pins) and the **SeedAtlas · Seed search** workflow really scans seeds on GitHub-hosted runners:

- **Real spawn search** for every candidate seed (Sunrise's `NoiseSpawnFinder`, the same algorithm the game uses).
- **Real structure placement**: rule evaluation walks Sunrise's `locate` (vanilla `findNearestMapStructure`) around the real spawn, with exact block distances, include/exclude, per-structure counts and registry-backed matching for grouped structures such as `minecraft:village` and `minecraft:ocean_ruin`.
- **Dimensions**: every rule accepts `dimension` (`minecraft:overworld` by default, or `minecraft:the_nether` / `minecraft:the_end`). Distances are measured from the real Overworld spawn; older queries without the field remain valid.
- **Real biome sampling**: noise biomes are sampled on a deterministic quart grid around the real spawn at heights 64 and 112, with an adaptive spacing (radius/100, clamped to 64-320 blocks) or your own `biomeSampleStepBlocks`. The sampler rejects grids exceeding 128 rings instead of silently searching only part of the requested radius.
- **Search space**: `seedRange` from `50000` to `10000000` by default, `candidateBudget` of 50,000-10,000,000 seeds actually inspected (and no larger than the selected range), `spawnRadiusBlocks` constraint, `AND`/`OR` rule logic, up to **20 parallel Actions runners x 4 threads**.
- **Results**: every shard uploads a report with the complete query snapshot, the seed, the real spawn coordinates and the evidence (found biomes/structures with positions and distances); a merge job verifies that every expected shard completed, that query/engine metadata agrees, and that the scanned count equals `candidateBudget` before producing one `seedatlas-matches` artifact and a run summary. A seed evaluation error fails the shard instead of being silently omitted.

## How to run a real search

1. Open the site, build your conditions, and **Export search query**.
2. Commit the JSON under `queries/` (or paste it into a new file).
3. Open **Actions → SeedAtlas · Seed search (Sunrise 26.3)** → **Run workflow**, and enter the query path, e.g. `queries/example.json`.
4. Watch `SCAN-PROGRESS` lines in each shard log for live seeds/second and match counts.
5. Download the **seedatlas-matches** artifact: `seedatlas-matches.json` lists every matching seed with spawn and evidence.

The workflow prepares the **official Minecraft 26.3 server resources** from Mojang's server jar using Sunrise's own `sunrise-prepare`, then runs the scanner against them. Prepared resources are cached across runs.

## Throughput and honesty

- Per-seed cost is dominated by the spawn search, biome sampling and structure spirals; expect roughly hundreds to a few thousand seeds per minute per runner depending on rule radii. Size `candidateBudget` accordingly: 50,000-500,000 seeds is a comfortable first search.
- Structure and spawn checks are exact. Biome rules are evaluated on a **sample grid**: a biome must carry at least one sampled column, so tiny pockets smaller than the sample spacing can be missed. Structure placement and spawn are not approximated. If a custom biome step would require more than 128 rings, query validation fails and asks for a larger step rather than returning incomplete biome evidence.
- A 10,000,000-seed budget is supported by the engine and sharding, but at measured throughput it can take many hours across the 20-runner ceiling; check `SCAN-PROGRESS` seeds/second before committing to it.

## Other workflows

- **Sunrise world-generation benchmark**: real chunk generation with per-stage timings (calibration, unchanged).
- **Validate query and partition seed range**: query validation and signed 64-bit-safe shard planning over the exact candidate budget.
- **CI**: locked Rust tests and a frontend production build run for pull requests and pushes to `main`.
- **Pages**: pushes to `main` build and deploy the static site (Settings → Pages → GitHub Actions).

## Query format

See [schemas/search-query.schema.json](schemas/search-query.schema.json) and [queries/example.json](queries/example.json). Rules carry registry identifiers (`minecraft:cherry_grove`, `minecraft:village`); short display names and structure groups are normalized against the prepared Sunrise registry. `minCount` is the match threshold for both include and exclude rules; an exclude rejects the seed when its count reaches that threshold. Add `dimension` to a rule to search the Nether or The End; it defaults to `minecraft:overworld`. `status: "seed-search"` marks executable queries, while `query-specification-only` can be validated without running a scan.

## Compatibility policy

See [compatibility policy](docs/COMPATIBILITY.md) and [engine roadmap](docs/ENGINE-ROADMAP.md). The engine is pinned to the Sunrise revision above; results record `sunriseRev` and Mojang's `dataVersion` so every match is reproducible.
