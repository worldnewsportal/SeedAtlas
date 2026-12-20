# Java 26.3 and Sunrise compatibility

## Correct project identity

The target Rust implementation is [sunrise-org/sunrise](https://github.com/sunrise-org/sunrise): Minecraft Java Edition rewritten in Rust. It is not the unrelated `calebtrueman/minecraft-rust-edition` repository.

## What Sunrise documents

The Sunrise repository pins Minecraft **26.3** in `research-lock.json`. Its world-generation documentation describes ports of the vanilla 26.3 generation stages and differential harnesses against vanilla.

The current Sunrise documentation reports:
- In its world comparison, spawn coordinates, biome cells and structure starts matched for the tested seeds.
- In a 372-chunk full-generation test for seed 12345, four chunks differed (three blocks and one block entity).
- The world comparison explains that decoration can depend on chunk scheduling/order, and that trees/features may differ between runs, including vanilla-versus-vanilla comparisons.
- A 13×13 decorated-region parity suite reports 3,549 chunks across 21 sites with zero differences for that test corpus.

These are strong compatibility results, but **not proof of universal, block-for-block identity for every possible seed, chunk, dimension, data pack and configuration**.

## SeedAtlas policy

- Pin the exact Sunrise commit and Minecraft version used by each scan.
- Record the fixed world preset (`minecraft:normal`) and each rule's `dimension` in the query snapshot stored with every result; omitted dimensions mean `minecraft:overworld`. The scanner currently uses the official bundled resources, not arbitrary data packs.
- Label a candidate `Sunrise 26.3 generated` only after the Sunrise engine actually generated and evaluated it.
- Label biome/structure claims only for the tested coordinate range and the relevant engine tests.
- Never label all blocks as universally identical to Java unless a corresponding differential test proves that scope.
- Keep decoration-sensitive results distinct from terrain, biome and structure-start results.

## Resource preparation

Sunrise provides `sunrise-prepare --server`, which downloads Mojang's pinned 26.3 server jar (SHA-1 checked) and prepares a server resource profile. SeedAtlas's calibration workflow uses this official preparer and the resulting resources; it does not bundle Minecraft assets in the website.

## Sources

- https://github.com/sunrise-org/sunrise
- https://github.com/sunrise-org/sunrise/blob/main/research-lock.json
- https://github.com/sunrise-org/sunrise/blob/main/docs/world-generation.md
- https://github.com/sunrise-org/sunrise/blob/main/docs/parity/world-compare.md
- https://github.com/sunrise-org/sunrise/blob/main/crates/sunrise-world/examples/chunkgen_bench.rs
