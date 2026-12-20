# SeedAtlas

A mobile-first Minecraft seed discovery workspace, with a GitHub Pages interface and GitHub Actions worker tooling.

## Current target

The initial compatibility target is **Minecraft Java Edition 26.3**. Rust Edition is selected separately but is not certified as block-for-block equivalent to Java 26.3. The same numeric seed does not by itself guarantee the same generated world.

Read [the compatibility policy](docs/COMPATIBILITY.md) before relying on cross-edition results.

## What is implemented

- Responsive React + TypeScript search workspace.
- Biome and structure condition builder with include/exclude, distance and count settings.
- Full signed 64-bit seed range represented as strings, avoiding JavaScript number precision loss.
- JSON query export and a published JSON Schema.
- Rust CLI validation for exported query files.
- Overflow-safe seed-range partitioning into 1–16 contiguous, non-overlapping worker shards.
- GitHub Actions workflow to validate a query and upload its shard manifest.
- GitHub Pages deployment workflow.

## What is not implemented yet

The worker currently validates and partitions a search request. It does **not** yet generate Minecraft chunks, test biome/structure conditions, or return matching seeds. The map canvas is illustrative, not a live world map. No candidate is labelled verified.

## Use the query worker

1. Export a query from the website.
2. Add the JSON file under `queries/` in this repository.
3. Open **Actions → Validate SeedAtlas query and partition seed range → Run workflow**.
4. Enter the query path, for example `queries/example.json`.
5. Download the `seedatlas-shard-manifest` artifact.

This is a job-planning step only. It does not scan seeds yet.

## Deploy the website

In repository **Settings → Pages**, set the source to **GitHub Actions**. Pushes to `main` build and deploy the static site.

## Engine roadmap

1. Integrate a version-pinned Java 26.3 reference world-generation engine.
2. Implement biome and structure evaluation against generated data.
3. Add resumable parallel seed scanning and result artifacts.
4. Run differential chunk tests against Minecraft: Rust Edition at the exact pinned commit.
5. Only then enable a cross-edition “same world” certification.

See [engine milestones](docs/ENGINE-ROADMAP.md).
