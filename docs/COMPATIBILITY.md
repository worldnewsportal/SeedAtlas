# Edition compatibility policy

## What “same seed” means

A numeric seed is only an input. Exact world equivalence requires the same versioned world-generation behavior, registries, world preset, enabled data packs, structure settings, dimension settings, and generation algorithms. A matching seed string alone is not proof.

## Verified facts as of 2026-12-20

- The selected Minecraft: Rust Edition repository is an unofficial Rust implementation/fork of Horizon. Its README says it is work in progress and not a finished Java Edition replacement.
- Its parity document targets Java Edition 26.3 and explicitly says one-to-one parity has not been reached. It reports working vanilla-like terrain generation, but also lists complete terrain integration, biome placement, and structure placement parity as incomplete/pending.
- `chunker-worldgen` 0.2.1 is a separate Rust library, not the Rust Edition game's engine. Its published documentation says it supports Java 26.3 and compares generation steps against the original Java server. It must not be represented as proof that Rust Edition uses the same implementation.

## SeedAtlas decision

- The initial reference target is Minecraft Java 26.3.
- Rust Edition is shown as a separate target with an explicit **parity not certified** state.
- A seed found by the Java reference engine may be labelled **Java 26.3 verified** only after the matching engine tests pass.
- It must not be labelled **Rust Edition verified** until the same seed and matched settings are checked against Rust Edition's own world output.
- “Exact same world” requires differential comparison of generated chunk data, including biome palettes, block states, structure starts/pieces and relevant chunk metadata across a defined coordinate corpus. A terrain screenshot or a successful world launch is insufficient.
- Data packs and non-default world presets must be part of the query fingerprint. Unsupported configurations must fail closed rather than silently fall back.

## Version gate

The first milestone pins both selectors to the shared documented target, 26.3. Other versions remain disabled until the reference engine and Rust Edition both have explicit version-specific tests.

## Sources

- https://github.com/calebtrueman/minecraft-rust-edition
- https://github.com/calebtrueman/minecraft-rust-edition/blob/main/docs/rust-parity.md
- https://github.com/mochensky/chunker-worldgen
- https://docs.rs/chunker-worldgen/0.2.1/chunker_worldgen/
