mod scan;

use serde::{Deserialize, Serialize};
use std::{env, fs, path::Path};

pub(crate) const MAX_BIOME_SAMPLE_RINGS: u32 = 128;

fn default_dimension() -> String {
    "minecraft:overworld".into()
}

#[derive(Debug, Deserialize, Serialize, Clone)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Query {
    pub(crate) schema_version: u32,
    pub(crate) project: String,
    pub(crate) profile: String,
    pub(crate) engine: Engine,
    pub(crate) search: Search,
    pub(crate) rules: Vec<Rule>,
    pub(crate) status: String,
}
#[derive(Debug, Deserialize, Serialize, Clone)]
#[serde(deny_unknown_fields)]
pub(crate) struct Engine {
    pub(crate) edition: String,
    pub(crate) version: String,
}
#[derive(Debug, Deserialize, Serialize, Clone)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Search {
    pub(crate) seed_range: SeedRange,
    pub(crate) spawn_radius_blocks: u32,
    pub(crate) candidate_budget: usize,
    pub(crate) logic: String,
    pub(crate) parallel_worker_target: usize,
    /// Optional biome quart-grid spacing in blocks; 0 lets the scanner pick
    /// an adaptive spacing from each rule's distance.
    #[serde(default)]
    pub(crate) biome_sample_step_blocks: u32,
}
#[derive(Debug, Deserialize, Serialize, Clone)]
#[serde(deny_unknown_fields)]
pub(crate) struct SeedRange {
    pub(crate) from: String,
    pub(crate) to: String,
}
#[derive(Debug, Deserialize, Serialize, Clone)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Rule {
    #[serde(rename = "type")]
    pub(crate) kind: String,
    pub(crate) name: String,
    pub(crate) mode: String,
    #[serde(default = "default_dimension")]
    pub(crate) dimension: String,
    pub(crate) max_distance_blocks: u32,
    pub(crate) min_count: u32,
}
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct ShardManifest {
    schema_version: u32,
    project: &'static str,
    source_range: SeedRangeOut,
    requested_workers: usize,
    requested_candidate_budget: usize,
    actual_shards: usize,
    sharding_only: bool,
    shards: Vec<Shard>,
}
#[derive(Debug, Serialize)]
struct SeedRangeOut {
    from: String,
    to: String,
}
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct Shard {
    index: usize,
    seed_from: String,
    seed_to: String,
    seed_count: String,
}

fn parse_i64(value: &str, field: &str) -> Result<i64, String> {
    value
        .parse::<i64>()
        .map_err(|_| format!("{field} must be a signed 64-bit integer encoded as a string"))
}
pub(crate) fn validate(q: &Query) -> Result<(i64, i64, usize), String> {
    if q.schema_version != 1 {
        return Err("Unsupported schemaVersion; expected 1".into());
    }
    if q.project != "SeedAtlas" {
        return Err("project must be SeedAtlas".into());
    }
    if q.profile.trim().is_empty() {
        return Err("profile cannot be empty".into());
    }
    if !matches!(q.engine.edition.as_str(), "java" | "rust") {
        return Err("engine.edition must be java or rust".into());
    }
    if q.engine.version != "26.3" {
        return Err(
            "This worker milestone is pinned to Minecraft 26.3; other versions are not enabled until separately validated"
                .into(),
        );
    }
    if !matches!(q.search.logic.as_str(), "AND" | "OR") {
        return Err("search.logic must be AND or OR".into());
    }
    if q.search.spawn_radius_blocks > 30_000 {
        return Err("spawnRadiusBlocks cannot exceed 30000 in this schema".into());
    }
    if !(50_000..=10_000_000).contains(&q.search.candidate_budget) {
        return Err("candidateBudget must be between 50000 and 10000000".into());
    }
    if !(1..=20).contains(&q.search.parallel_worker_target) {
        return Err("parallelWorkerTarget must be between 1 and 20".into());
    }
    if q.search.biome_sample_step_blocks != 0
        && !(8..=4096).contains(&q.search.biome_sample_step_blocks)
    {
        return Err("biomeSampleStepBlocks must be 0 or between 8 and 4096".into());
    }
    if !matches!(
        q.status.as_str(),
        "query-specification-only" | "seed-search"
    ) {
        return Err("status must be query-specification-only or seed-search".into());
    }
    if q.rules.is_empty() {
        return Err("At least one rule is required".into());
    }
    for (i, r) in q.rules.iter().enumerate() {
        if !matches!(r.kind.as_str(), "biome" | "structure") {
            return Err(format!("rules[{i}].type must be biome or structure"));
        }
        if r.name.trim().is_empty() {
            return Err(format!("rules[{i}].name cannot be empty"));
        }
        if !matches!(r.mode.as_str(), "include" | "exclude") {
            return Err(format!("rules[{i}].mode must be include or exclude"));
        }
        if !matches!(
            r.dimension.as_str(),
            "minecraft:overworld" | "minecraft:the_nether" | "minecraft:the_end"
        ) {
            return Err(format!(
                "rules[{i}].dimension must be minecraft:overworld, minecraft:the_nether or minecraft:the_end"
            ));
        }
        if r.max_distance_blocks > 30_000 {
            return Err(format!("rules[{i}].maxDistanceBlocks cannot exceed 30000"));
        }
        if r.min_count == 0 {
            return Err(format!("rules[{i}].minCount must be at least 1"));
        }
        if r.kind == "biome" {
            let step = if q.search.biome_sample_step_blocks >= 8 {
                q.search.biome_sample_step_blocks
            } else {
                (r.max_distance_blocks / 100).clamp(64, 320)
            };
            if r.max_distance_blocks / step > MAX_BIOME_SAMPLE_RINGS {
                return Err(format!(
                    "rules[{i}] biome sample grid exceeds {MAX_BIOME_SAMPLE_RINGS} rings; increase biomeSampleStepBlocks"
                ));
            }
        }
    }
    let from = parse_i64(&q.search.seed_range.from, "search.seedRange.from")?;
    let to = parse_i64(&q.search.seed_range.to, "search.seedRange.to")?;
    if from > to {
        return Err("seed range start must be less than or equal to end".into());
    }
    let range_len = (to as i128) - (from as i128) + 1;
    if range_len < q.search.candidate_budget as i128 {
        return Err("seedRange must contain at least candidateBudget seeds".into());
    }
    Ok((from, to, q.search.parallel_worker_target))
}
fn partition_len(from: i64, len: u128, requested: usize) -> Vec<Shard> {
    let count = len.min(requested.max(1) as u128) as usize;
    if count == 0 {
        return Vec::new();
    }
    (0..count)
        .map(|i| {
            let start = (from as i128) + (len * i as u128 / count as u128) as i128;
            let end = (from as i128) + (len * (i + 1) as u128 / count as u128) as i128 - 1;
            Shard {
                index: i + 1,
                seed_from: start.to_string(),
                seed_to: end.to_string(),
                seed_count: (end - start + 1).to_string(),
            }
        })
        .collect()
}
#[cfg(test)]
fn partition(from: i64, to: i64, requested: usize) -> Vec<Shard> {
    let len = ((to as i128) - (from as i128) + 1) as u128;
    partition_len(from, len, requested)
}
fn partition_candidates(from: i64, budget: usize, requested: usize) -> Vec<Shard> {
    partition_len(from, budget as u128, requested)
}
fn run() -> Result<(), String> {
    let args: Vec<String> = env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("validate") => {
            if args.len() != 2 {
                return Err("Usage: seedatlas-worker validate <query.json>".into());
            }
            let raw = fs::read_to_string(&args[1])
                .map_err(|e| format!("Cannot read query file: {e}"))?;
            let q: Query =
                serde_json::from_str(&raw).map_err(|e| format!("Invalid query JSON: {e}"))?;
            let (from, to, workers) = validate(&q)?;
            let shards = partition_candidates(from, q.search.candidate_budget, workers);
            let total = (to as i128) - (from as i128) + 1;
            let manifest = ShardManifest {
                schema_version: 1,
                project: "SeedAtlas",
                source_range: SeedRangeOut {
                    from: from.to_string(),
                    to: to.to_string(),
                },
                requested_workers: workers,
                requested_candidate_budget: q.search.candidate_budget,
                actual_shards: shards.len(),
                sharding_only: true,
                shards,
            };
            let output = Path::new("seedatlas-shards.json");
            fs::write(output, serde_json::to_vec_pretty(&manifest).map_err(|e| e.to_string())?)
                .map_err(|e| format!("Cannot write manifest: {e}"))?;
            println!(
                "Validated query: {} rules, {} seeds in range, {} candidate seeds, {} shard(s).",
                q.rules.len(),
                total,
                q.search.candidate_budget,
                manifest.actual_shards
            );
            println!("Edition target: {} {}", q.engine.edition, q.engine.version);
            println!("Status: {}. Shard manifest written to {}.", q.status, output.display());
            println!(
                "This command plans shards only. Use `scan` for real Sunrise-backed seed evaluation."
            );
            Ok(())
        }
        Some("scan") => scan::run(&args[1..]),
        _ => Err(
            "Usage: seedatlas-worker validate <query.json>\n       seedatlas-worker scan --query <query.json> --resources <prepared-resources> [--shard N] [--shards M] [--threads T] [--out file]"
                .into(),
        ),
    }
}
fn main() {
    if let Err(error) = run() {
        eprintln!("error: {error}");
        std::process::exit(2);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn partitions_full_signed_seed_space_without_gaps() {
        let shards = partition(i64::MIN, i64::MAX, 16);
        assert_eq!(shards.len(), 16);
        assert_eq!(shards.first().unwrap().seed_from, i64::MIN.to_string());
        assert_eq!(shards.last().unwrap().seed_to, i64::MAX.to_string());
        for pair in shards.windows(2) {
            assert_eq!(
                pair[0].seed_to.parse::<i128>().unwrap() + 1,
                pair[1].seed_from.parse::<i128>().unwrap()
            );
        }
        let sum: i128 = shards
            .iter()
            .map(|s| s.seed_count.parse::<i128>().unwrap())
            .sum();
        assert_eq!(sum, 1_i128 << 64);
    }
    #[test]
    fn tiny_ranges_do_not_create_empty_shards() {
        let shards = partition(-2, 0, 16);
        assert_eq!(shards.len(), 3);
        assert_eq!(
            shards
                .iter()
                .map(|s| s.seed_count.parse::<i128>().unwrap())
                .sum::<i128>(),
            3
        );
    }

    #[test]
    fn candidate_partitions_use_the_budget_not_the_whole_range() {
        let shards = partition_candidates(50_000, 100_003, 7);
        assert_eq!(shards.len(), 7);
        assert_eq!(shards.first().unwrap().seed_from, "50000");
        assert_eq!(shards.last().unwrap().seed_to, "150002");
        assert_eq!(
            shards
                .iter()
                .map(|s| s.seed_count.parse::<u128>().unwrap())
                .sum::<u128>(),
            100_003
        );
        for pair in shards.windows(2) {
            assert_eq!(
                pair[0].seed_to.parse::<u128>().unwrap() + 1,
                pair[1].seed_from.parse::<u128>().unwrap()
            );
        }
    }
}
