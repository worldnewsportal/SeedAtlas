//! Real Sunrise-backed seed scanning.
//!
//! Evaluates the biome, structure and spawn rules of a SeedAtlas query over a
//! seed range on the pinned Sunrise 26.3 world generator: every reported seed
//! was checked against real world generation, not against stored tables.

use crate::{Query, Rule};
use serde::Serialize;
use serde_json::Value;
use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering},
    },
    time::Instant,
};
use sunrise_core::nbt::Tag;
use sunrise_world::{
    DATA_VERSION,
    registry::BlockRegistry,
    worldgen::generator::{GeneratorData, GeneratorWorker, OverworldGenerator},
};

type Error = Box<dyn std::error::Error + Send + Sync>;

/// The pinned Sunrise source revision SeedAtlas is calibrated against.
pub(crate) const SUNRISE_REV: &str = "206002f75491e35945f17d62335632c81f4a8c73";

const DEFAULT_THREADS: usize = 4;
const PROGRESS_EVERY: usize = 250;
/// At most this many biome sample rings around spawn per rule.
const MAX_SAMPLE_RINGS: i32 = 128;
/// Biome sampling heights: lowland and highland columns.
const SAMPLE_HEIGHTS: [i32; 2] = [64, 112];

// ---------------------------------------------------------------------------
// Resources
// ---------------------------------------------------------------------------

fn tag(v: &Value) -> Tag {
    match v {
        Value::String(s) => Tag::String(s.as_str().into()),
        Value::Number(n) => Tag::Int(n.as_i64().unwrap() as i32),
        Value::Array(a) => Tag::List(a.iter().map(tag).collect()),
        Value::Object(o) => {
            Tag::Compound(o.iter().map(|(k, v)| (k.as_str().into(), tag(v))).collect())
        }
        _ => panic!("invalid registry metadata"),
    }
}

/// The block registry of the prepared official 26.3 resources, as the
/// Sunrise benchmark builds it.
fn registry(resources: &Path) -> Result<&'static BlockRegistry, Error> {
    let facts: Value = serde_json::from_str(&fs::read_to_string(resources.join("facts.json"))?)?;
    let registry = BlockRegistry::from_nbt(&Tag::compound([
        ("DataVersion", Tag::Int(DATA_VERSION)),
        (
            "states",
            Tag::List(
                facts["states"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|v| tag(&v[4]))
                    .collect(),
            ),
        ),
        ("defaults", tag(&facts["defaults"])),
    ]))?;
    Ok(Box::leak(Box::new(registry)))
}

fn load_generator_data(resources: &Path) -> Result<Arc<GeneratorData>, Error> {
    let registry = registry(resources)?;
    let data = GeneratorData::load(&resources.join("worldgen"), registry)?;
    Ok(Arc::new(data))
}

// ---------------------------------------------------------------------------
// Query helpers
// ---------------------------------------------------------------------------

/// `Cherry Grove` and `cherry_grove` both become `minecraft:cherry_grove`.
fn normalize_name(name: &str) -> String {
    let cleaned = name.trim().to_lowercase().replace([' ', '-'], "_");
    if cleaned.contains(':') {
        cleaned
    } else {
        format!("minecraft:{cleaned}")
    }
}

/// A structure rule such as `minecraft:village` must match starts the game
/// actually names (`minecraft:village`), and grouped names such as
/// `minecraft:ocean_ruin` must match both variants.
fn structure_matches(start_name: &str, rule_name: &str) -> bool {
    start_name == rule_name
        || start_name.starts_with(&format!("{rule_name}_"))
        || rule_name.starts_with(&format!("{start_name}_"))
}

fn distance_blocks(ax: i32, az: i32, bx: i32, bz: i32) -> u32 {
    let dx = f64::from(ax - bx);
    let dz = f64::from(az - bz);
    (dx * dx + dz * dz).sqrt().round() as u32
}

// ---------------------------------------------------------------------------
// Evaluation
// ---------------------------------------------------------------------------

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct Found {
    name: String,
    x: i32,
    y: i32,
    z: i32,
    distance_blocks: u32,
}

#[derive(Debug, Serialize, Clone)]
struct RuleEvidence {
    #[serde(rename = "type")]
    kind: String,
    name: String,
    matched: bool,
    found: Vec<Found>,
}

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct SeedMatch {
    seed: String,
    spawn: [i32; 2],
    rules: Vec<RuleEvidence>,
}

/// Structures: exact vanilla placement through `locate`, the same
/// `findNearestMapStructure` spiral the game and `/locate` use.
fn count_structure(
    worker: &mut GeneratorWorker,
    rule: &Rule,
    spawn: [i32; 2],
) -> Result<(u32, Vec<Found>), Error> {
    let name = normalize_name(&rule.name);
    let radius_chunks: i32 = ((rule.max_distance_blocks as i32 / 16) + 1).clamp(8, 128);
    let names = [name.clone()];
    let mut skipped: HashSet<(i32, i32)> = HashSet::new();
    let mut found = Vec::new();
    while (found.len() as u32) < rule.min_count.max(1) {
        let hit = worker.locate_skipping(
            &names,
            [spawn[0], 0, spawn[1]],
            radius_chunks,
            &|_start: &str, pos: sunrise_core::position::ChunkPos| {
                skipped.contains(&(pos.x, pos.z))
            },
        );
        let Some((start_name, pos)) = hit else { break };
        skipped.insert((pos[0] >> 4, pos[2] >> 4));
        if !structure_matches(&start_name, &name) {
            continue;
        }
        let distance = distance_blocks(spawn[0], spawn[1], pos[0], pos[2]);
        if distance > rule.max_distance_blocks {
            // locate walks outward: the nearest start is already too far.
            break;
        }
        found.push(Found {
            name: start_name,
            x: pos[0],
            y: pos[1],
            z: pos[2],
            distance_blocks: distance,
        });
    }
    Ok((found.len() as u32, found))
}

/// Biomes: deterministic quart-grid sampling of real noise biomes around
/// spawn at two heights (64 and 112, clamped into the world). A biome
/// "exists" for a rule when at least one sampled column carries it.
fn count_biome(
    worker: &mut GeneratorWorker,
    rule: &Rule,
    spawn: [i32; 2],
    min_y: i32,
    max_y: i32,
    sample_step: Option<u32>,
) -> Result<(u32, Vec<Found>), Error> {
    let name = normalize_name(&rule.name);
    let radius = rule.max_distance_blocks as i32;
    let step: i32 = match sample_step {
        Some(s) if s >= 8 => s as i32,
        _ => (radius / 100).clamp(64, 320),
    };
    let rings = (radius / step).clamp(1, MAX_SAMPLE_RINGS);
    let heights: Vec<i32> = {
        let set: HashSet<i32> = SAMPLE_HEIGHTS
            .iter()
            .map(|y| (*y).clamp(min_y, max_y))
            .collect();
        set.into_iter().collect()
    };
    let mut quarts: Vec<[i32; 3]> = Vec::new();
    for dz in -rings..=rings {
        for dx in -rings..=rings {
            if dx * dx + dz * dz > rings * rings {
                continue;
            }
            let x = spawn[0].wrapping_add(dx * step);
            let z = spawn[1].wrapping_add(dz * step);
            for &y in &heights {
                quarts.push([x >> 2, y >> 2, z >> 2]);
            }
        }
    }
    let sampled = worker.noise_biomes(&quarts);
    let mut count = 0u32;
    let mut found = Vec::new();
    for (point, biome) in quarts.iter().zip(sampled) {
        if biome.as_deref() == Some(name.as_str()) {
            count += 1;
            if found.len() < 8 {
                let (x, y, z) = (point[0] << 2, point[1] << 2, point[2] << 2);
                found.push(Found {
                    name: name.clone(),
                    x,
                    y,
                    z,
                    distance_blocks: distance_blocks(spawn[0], spawn[1], x, z),
                });
            }
        }
    }
    Ok((count, found))
}

fn evaluate_rule(
    worker: &mut GeneratorWorker,
    rule: &Rule,
    spawn: [i32; 2],
    min_y: i32,
    max_y: i32,
    sample_step: Option<u32>,
) -> Result<(u32, Vec<Found>), Error> {
    match rule.kind.as_str() {
        "structure" => count_structure(worker, rule, spawn),
        "biome" => count_biome(worker, rule, spawn, min_y, max_y, sample_step),
        other => Err(format!("unsupported rule type {other}").into()),
    }
}

/// Real per-seed evaluation: spawn, then excludes, then includes.
fn evaluate(
    data: &Arc<GeneratorData>,
    query: &Query,
    seed: i64,
    sample_step: Option<u32>,
) -> Result<Option<SeedMatch>, Error> {
    let generator = OverworldGenerator::for_dimension(
        data.clone(),
        seed,
        "minecraft:normal",
        "minecraft:overworld",
    )?;
    let spawn = generator.spawn_position()?;
    if query.search.spawn_radius_blocks > 0 {
        let d = distance_blocks(spawn[0], spawn[1], 0, 0);
        if d > query.search.spawn_radius_blocks {
            return Ok(None);
        }
    }
    let mut worker = generator.worker();
    let (min_y, max_y) = generator.level();
    for rule in query.rules.iter().filter(|r| r.mode == "exclude") {
        let (count, _) = evaluate_rule(&mut worker, rule, spawn, min_y, max_y, sample_step)?;
        if count > 0 {
            return Ok(None);
        }
    }
    let mut evidence = Vec::new();
    for rule in query.rules.iter().filter(|r| r.mode == "include") {
        let (count, found) = evaluate_rule(&mut worker, rule, spawn, min_y, max_y, sample_step)?;
        evidence.push(RuleEvidence {
            kind: rule.kind.clone(),
            name: rule.name.clone(),
            matched: count >= rule.min_count,
            found,
        });
    }
    let satisfied = if evidence.is_empty() {
        true
    } else if query.search.logic == "OR" {
        evidence.iter().any(|r| r.matched)
    } else {
        evidence.iter().all(|r| r.matched)
    };
    if !satisfied {
        return Ok(None);
    }
    Ok(Some(SeedMatch {
        seed: seed.to_string(),
        spawn,
        rules: evidence,
    }))
}

// ---------------------------------------------------------------------------
// Seed range sharding
// ---------------------------------------------------------------------------

/// The candidate seeds this shard inspects: the first `candidateBudget`
/// seeds of the query range, cut into contiguous shards.
fn shard_seeds(query: &Query, shard: usize, shards: usize) -> Vec<i64> {
    let from: i64 = query.search.seed_range.from.parse().unwrap_or(0);
    let to: i64 = query.search.seed_range.to.parse().unwrap_or(0);
    let total = ((i128::from(to) - i128::from(from) + 1) as u128)
        .min(query.search.candidate_budget as u128);
    let shards = shards.max(1) as u128;
    let shard = shard.clamp(1, shards as usize) as u128;
    let base = total / shards;
    let extra = total % shards;
    let start = (shard - 1) * base + (shard - 1).min(extra);
    let count = base + u128::from(shard <= extra);
    (0..count)
        .map(|k| (i128::from(from) + (start + k) as i128) as i64)
        .collect()
}

// ---------------------------------------------------------------------------
// CLI
// ---------------------------------------------------------------------------

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct EngineInfo {
    edition: String,
    version: String,
    sunrise_rev: &'static str,
    data_version: i32,
}

#[derive(Debug, Serialize)]
struct ShardId {
    index: usize,
    total: usize,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct ShardReport {
    schema_version: u32,
    project: &'static str,
    engine: EngineInfo,
    query_path: String,
    shard: ShardId,
    seeds_scanned: u64,
    match_count: usize,
    wall_seconds: f64,
    biome_sample_step_blocks: u32,
    biome_sampling: &'static str,
    matches: Vec<SeedMatch>,
}

fn parse_arg(args: &[String], flag: &str) -> Option<String> {
    args.iter()
        .position(|a| a == flag)
        .and_then(|i| args.get(i + 1))
        .cloned()
}

pub(crate) fn run(args: &[String]) -> Result<(), String> {
    let Some(query_path) = parse_arg(args, "--query") else {
        return Err("scan requires --query <path>".into());
    };
    let Some(resources) = parse_arg(args, "--resources") else {
        return Err("scan requires --resources <prepared Sunrise resources directory>".into());
    };
    let shards: usize = parse_arg(args, "--shards")
        .and_then(|v| v.parse().ok())
        .unwrap_or(1);
    let shard: usize = parse_arg(args, "--shard")
        .and_then(|v| v.parse().ok())
        .unwrap_or(1);
    let threads: usize = parse_arg(args, "--threads")
        .and_then(|v| v.parse().ok())
        .unwrap_or(DEFAULT_THREADS)
        .clamp(1, 8);
    let out = parse_arg(args, "--out")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("seedatlas-matches.json"));

    let raw = fs::read_to_string(&query_path)
        .map_err(|e| format!("Cannot read query file {query_path}: {e}"))?;
    let query: Query =
        serde_json::from_str(&raw).map_err(|e| format!("Invalid query JSON: {e}"))?;
    crate::validate(&query)?;
    if shards < 1 || shards > 20 {
        return Err("shards must be between 1 and 20".into());
    }
    if shard < 1 || shard > shards {
        return Err(format!("shard must be between 1 and {shards}"));
    }
    let sample_step = (query.search.biome_sample_step_blocks > 0)
        .then_some(query.search.biome_sample_step_blocks);

    println!(
        "SeedAtlas scan: shard {shard}/{shards}, threads {threads}, query {}",
        query_path
    );
    println!(
        "Engine: Sunrise {} (Minecraft {} {}), pin calibrated against the official server resources.",
        SUNRISE_REV,
        query.engine.edition,
        query.engine.version
    );
    let started = Instant::now();
    let data = load_generator_data(Path::new(&resources))
        .map_err(|e| format!("Cannot load prepared resources from {resources}: {e}"))?;
    println!("Loaded Sunrise generator resources in {:.2?}", started.elapsed());

    let seeds = shard_seeds(&query, shard, shards);
    let total = seeds.len();
    println!(
        "Scanning {} candidate seed(s): {}..={} (budget {}, shard {shard}/{shards}).",
        total,
        seeds.first().map(|s| s.to_string()).unwrap_or_default(),
        seeds.last().map(|s| s.to_string()).unwrap_or_default(),
        query.search.candidate_budget
    );

    let next = AtomicUsize::new(0);
    let scanned = AtomicUsize::new(0);
    let matches: Mutex<Vec<(usize, SeedMatch)>> = Mutex::new(Vec::new());
    let scan_started = Instant::now();
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                loop {
                    let index = next.fetch_add(1, Ordering::Relaxed);
                    if index >= total {
                        break;
                    }
                    let seed = seeds[index];
                    match evaluate(&data, &query, seed, sample_step) {
                        Ok(Some(m)) => matches.lock().unwrap().push((index, m)),
                        Ok(None) => {}
                        Err(error) => eprintln!("seed {seed} evaluation failed: {error}"),
                    }
                    let done = scanned.fetch_add(1, Ordering::Relaxed) + 1;
                    if done % PROGRESS_EVERY == 0 || done == total {
                        let per_second =
                            done as f64 / scan_started.elapsed().as_secs_f64().max(1e-9);
                        println!(
                            "SCAN-PROGRESS {{\"shard\":{shard},\"scanned\":{done},\"total\":{total},\"matches\":{},\"seedsPerSecond\":{per_second:.2}}}",
                            matches.lock().unwrap().len()
                        );
                    }
                }
            });
        }
    });

    let mut results = matches.into_inner().unwrap();
    results.sort_by_key(|(index, _)| *index);
    let matches: Vec<SeedMatch> = results.into_iter().map(|(_, m)| m).collect();
    let report = ShardReport {
        schema_version: 1,
        project: "SeedAtlas",
        engine: EngineInfo {
            edition: query.engine.edition.clone(),
            version: query.engine.version.clone(),
            sunrise_rev: SUNRISE_REV,
            data_version: DATA_VERSION,
        },
        query_path: query_path.clone(),
        shard: ShardId {
            index: shard,
            total: shards,
        },
        seeds_scanned: scanned.load(Ordering::Relaxed) as u64,
        match_count: matches.len(),
        wall_seconds: scan_started.elapsed().as_secs_f64(),
        biome_sample_step_blocks: sample_step.unwrap_or(0),
        biome_sampling: "quart grid at heights 64 and 112; spacing radius/100 clamped to 64..320 blocks unless biomeSampleStepBlocks is set",
        matches,
    };
    fs::write(&out, serde_json::to_vec_pretty(&report).map_err(|e| e.to_string())?)
        .map_err(|e| format!("Cannot write {out:?}: {e}"))?;
    println!(
        "Done: {} seed(s) scanned, {} match(es), {:.2?}; report written to {}.",
        report.seeds_scanned,
        report.match_count,
        scan_started.elapsed(),
        out.display()
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Engine, Search, SeedRange};

    fn query(from: &str, to: &str, budget: usize) -> Query {
        Query {
            schema_version: 1,
            project: "SeedAtlas".into(),
            profile: "test".into(),
            engine: Engine {
                edition: "java".into(),
                version: "26.3".into(),
            },
            search: Search {
                seed_range: SeedRange {
                    from: from.into(),
                    to: to.into(),
                },
                spawn_radius_blocks: 0,
                candidate_budget: budget,
                logic: "AND".into(),
                parallel_worker_target: 4,
                biome_sample_step_blocks: 0,
            },
            rules: vec![Rule {
                kind: "biome".into(),
                name: "minecraft:cherry_grove".into(),
                mode: "include".into(),
                max_distance_blocks: 2500,
                min_count: 1,
            }],
            status: "seed-search".into(),
        }
    }

    #[test]
    fn shards_cover_the_budget_exactly_once() {
        let q = query("50000", "10000000", 100_003);
        let mut seen: Vec<i64> = Vec::new();
        for shard in 1..=7 {
            seen.extend(shard_seeds(&q, shard, 7));
        }
        assert_eq!(seen.len(), 100_003);
        assert_eq!(seen[0], 50000);
        assert_eq!(*seen.last().unwrap(), 150_002);
        for pair in seen.windows(2) {
            assert_eq!(pair[0] + 1, pair[1], "shards must not overlap or skip");
        }
    }

    #[test]
    fn budget_smaller_than_the_range_is_respected() {
        let q = query("50000", "10000000", 50_000);
        let seeds = shard_seeds(&q, 1, 1);
        assert_eq!(seeds.len(), 50_000);
        assert_eq!(seeds[0], 50000);
        assert_eq!(*seeds.last().unwrap(), 99_999);
    }

    #[test]
    fn structure_names_match_groups_and_variants() {
        assert!(structure_matches("minecraft:village", "minecraft:village"));
        assert!(structure_matches(
            "minecraft:ocean_ruin_warm",
            "minecraft:ocean_ruin"
        ));
        assert!(!structure_matches(
            "minecraft:mineshaft_mesa",
            "minecraft:mineshaft_x"
        ));
        assert!(structure_matches(
            "minecraft:mineshaft_mesa",
            "minecraft:mineshaft"
        ));
    }

    #[test]
    fn names_normalize_to_registry_identifiers() {
        assert_eq!(normalize_name("Cherry Grove"), "minecraft:cherry_grove");
        assert_eq!(
            normalize_name("minecraft:ancient_city"),
            "minecraft:ancient_city"
        );
        assert_eq!(normalize_name("woodland-mansion"), "minecraft:woodland_mansion");
    }
}
