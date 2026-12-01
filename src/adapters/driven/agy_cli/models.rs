//! Model aliases, live discovery, and self-healing selection for Antigravity CLI.
//!
//! # Dynamic Model Discovery & Auto-Selection
//! `fetch_models_from_agy_cli()` calls `agy models` at runtime and parses the
//! tab-separated output into `DynamicModelEntry` structs. `select_compatible_model()`
//! matches `"auto"` or retired model IDs against the live CLI catalog so Aina
//! seamlessly adapts when Google retires older models or upgrades `agy`.

use serde::{Deserialize, Serialize};
use tracing::{info, warn};

/// Default balanced concrete model when Tier-1/auto discovery resolves a Gemini medium model.
pub const DEFAULT_MODEL: &str = "gemini-4-hydrogen-medium";
/// Sentinel model value that delegates model selection completely to `agy` CLI (omits `--model`/`--effort`).
pub const CLI_DEFAULT_MODEL: &str = "cli-default";
/// Sentinel model value that delegates selection to live `agy models` discovery.
pub const AUTO_MODEL_ALIAS: &str = "auto";

/// A single model entry returned by the dynamic discovery endpoint.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DynamicModelEntry {
    pub id: String,
    pub name: String,
    /// Inferred category: "gemini" | "claude" | "gpt" | "other"
    pub category: String,
}

impl DynamicModelEntry {
    fn infer_category(id: &str) -> String {
        let lower = id.to_lowercase();
        if lower.contains("gemini") {
            "gemini".into()
        } else if lower.contains("claude") {
            "claude".into()
        } else if lower.contains("gpt") {
            "gpt".into()
        } else {
            "other".into()
        }
    }
}

/// Static fallback catalog used when `agy models` is unreachable.
fn static_model_catalog() -> Vec<DynamicModelEntry> {
    vec![
        ("gemini-4-hydrogen-medium", "Gemini 4 Hydrogen (Medium) — Default Cepat & Seimbang"),
        ("gemini-4-hydrogen-high",   "Gemini 4 Hydrogen (High) — Penalaran Mendalam"),
        ("gemini-4-hydrogen-xhigh",  "Gemini 4 Hydrogen (XHigh) — Penalaran Ekstra Tinggi"),
        ("gemini-4-hydrogen-low",    "Gemini 4 Hydrogen (Low) — Respons Kilat & Kasual"),
    ]
    .into_iter()
    .map(|(id, name)| {
        let category = DynamicModelEntry::infer_category(id);
        DynamicModelEntry { id: id.into(), name: name.into(), category }
    })
    .collect()
}

/// Validates whether a candidate model identifier looks like a genuine model slug.
fn is_valid_model_id(id: &str) -> bool {
    !id.is_empty()
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | ':' | '/'))
}

/// Parses a single line of `agy models` output.
/// Supports `<model-id>\t<Display Name>` and space-aligned `<model-id>  <Display Name>`.
fn parse_agy_models_line(line: &str) -> Option<DynamicModelEntry> {
    let clean_line = line.rsplit('\r').next().unwrap_or(line).trim();
    if clean_line.is_empty() {
        return None;
    }

    let (raw_id, raw_name) = if let Some((id, name)) = clean_line.split_once('\t') {
        (id.trim(), name.trim())
    } else if let Some(gap_idx) = clean_line.find("  ") {
        let id = clean_line[..gap_idx].trim();
        let name = clean_line[gap_idx..].trim();
        // Guard against prose lines: space-separated IDs must include a model delimiter (`-` or `.`).
        if !id.contains('-') && !id.contains('.') {
            return None;
        }
        (id, name)
    } else {
        return None;
    };

    if !is_valid_model_id(raw_id) || raw_name.is_empty() {
        return None;
    }
    let category = DynamicModelEntry::infer_category(raw_id);
    Some(DynamicModelEntry {
        id: raw_id.to_string(),
        name: raw_name.to_string(),
        category,
    })
}

/// Parses full `agy models` stdout, supporting JSON arrays/objects as well as text tables.
pub fn parse_agy_models_output(stdout: &str) -> Vec<DynamicModelEntry> {
    let trimmed = stdout.trim();
    if let Ok(val) = serde_json::from_str::<serde_json::Value>(trimmed) {
        let arr_opt = val
            .as_array()
            .or_else(|| val.get("models").and_then(|m| m.as_array()));
        if let Some(arr) = arr_opt {
            let mut parsed = Vec::new();
            for item in arr {
                let id = item
                    .get("id")
                    .or_else(|| item.get("model"))
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .unwrap_or("");
                let name = item
                    .get("name")
                    .or_else(|| item.get("displayName"))
                    .or_else(|| item.get("display_name"))
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .unwrap_or(id);
                if is_valid_model_id(id) && !name.is_empty() {
                    parsed.push(DynamicModelEntry {
                        id: id.to_string(),
                        name: name.to_string(),
                        category: DynamicModelEntry::infer_category(id),
                    });
                }
            }
            if !parsed.is_empty() {
                return parsed;
            }
        }
    }

    stdout.lines().filter_map(parse_agy_models_line).collect()
}

/// The source of a dynamic discovery result.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModelSource {
    /// Parsed live from the `agy models` CLI output.
    Dynamic,
    /// Static catalog used because the CLI failed, timed out, or
    /// returned no valid entries.
    StaticFallback,
}

/// Result of a dynamic model discovery call.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DynamicModelDiscovery {
    pub models: Vec<DynamicModelEntry>,
    pub source: ModelSource,
}

/// Calls `agy models` using the configured binary path (`AGY_BIN`, `AGY_BINARY_PATH`,
/// or standard install paths) and parses the tab-separated output.
pub async fn fetch_models_from_agy_cli() -> DynamicModelDiscovery {
    let agy_bin = std::env::var("AGY_BIN")
        .or_else(|_| std::env::var("AGY_BINARY_PATH"))
        .ok()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| {
            for cand in ["/usr/local/bin/agy", "/root/.local/bin/agy"] {
                if std::path::Path::new(cand).is_file() {
                    return cand.to_string();
                }
            }
            "agy".to_string()
        });
    fetch_models_from_agy_cli_with_binary(&agy_bin).await
}

/// Discovers live models by shelling out to `agy models` at the given binary
/// path. Same fallback semantics as [`fetch_models_from_agy_cli`].
pub async fn fetch_models_from_agy_cli_with_binary(agy_bin: &str) -> DynamicModelDiscovery {
    let result = tokio::time::timeout(
        std::time::Duration::from_secs(8),
        tokio::process::Command::new(agy_bin)
            .arg("models")
            .output(),
    )
    .await;

    match result {
        Ok(Ok(output)) if output.status.success() => {
            let stdout = String::from_utf8_lossy(&output.stdout);
            let entries = parse_agy_models_output(&stdout);

            if !entries.is_empty() {
                info!("Dynamic model list fetched from AGY CLI: {} models", entries.len());
                DynamicModelDiscovery { models: entries, source: ModelSource::Dynamic }
            } else {
                warn!("AGY CLI returned 0 valid model lines — using static catalog");
                static_catalog_fallback()
            }
        }
        Ok(Ok(output)) => {
            let stderr = String::from_utf8_lossy(&output.stderr);
            warn!("agy models exited non-zero ({}): {}", output.status, stderr.trim());
            static_catalog_fallback()
        }
        Ok(Err(e)) => {
            warn!("Failed to spawn agy models: {}", e);
            static_catalog_fallback()
        }
        Err(_) => {
            warn!("agy models timed out after 8s — using static catalog");
            static_catalog_fallback()
        }
    }
}

/// Wraps `static_model_catalog()` in a `DynamicModelDiscovery` with the
/// `StaticFallback` source marker.
fn static_catalog_fallback() -> DynamicModelDiscovery {
    DynamicModelDiscovery { models: static_model_catalog(), source: ModelSource::StaticFallback }
}

/// Extracts the CLI `--effort` flag tier from a model identifier.
/// Checks `-xhigh` before `-high` so suffix matching cannot misclassify xhigh as high.
pub fn effort_tier_for_model(model_id: &str) -> Option<&'static str> {
    let lower = model_id.trim().to_ascii_lowercase();
    if lower.ends_with("-xhigh") || lower.contains("-xhigh-") {
        Some("xhigh")
    } else if lower.ends_with("-high") || lower.contains("-high-") {
        Some("high")
    } else if lower.ends_with("-medium") || lower.contains("-medium-") {
        Some("medium")
    } else if lower.ends_with("-low") || lower.contains("-low-") {
        Some("low")
    } else if lower.ends_with("-max") || lower.contains("-max-") {
        Some("max")
    } else if lower.contains("thinking") {
        Some("high")
    } else {
        None
    }
}

/// Extracts numeric version components (e.g. `gemini-4-hydrogen-medium` -> `[4]`,
/// `gemini-4.5-flash-medium` -> `[4, 5]`) for deterministic newest-generation ordering.
fn parse_model_version(model_id: &str) -> Vec<u32> {
    for token in model_id.split(['-', '_']) {
        if token.chars().next().is_some_and(|c| c.is_ascii_digit())
            && token.chars().all(|c| c.is_ascii_digit() || c == '.')
        {
            let parts: Vec<u32> = token
                .split('.')
                .filter_map(|p| p.parse::<u32>().ok())
                .collect();
            if !parts.is_empty() {
                return parts;
            }
        }
    }
    Vec::new()
}

/// Selects the best live model matching `requested` (or `"auto"` / retired IDs).
///
/// Ranking priority:
/// 1. Exact case-insensitive match in `models` (when `requested` is not `"auto"`/`"default"`).
/// 2. Matching model family (`claude`/`gpt` if explicitly requested, else `gemini`), with `gemini` as cross-family fallback.
/// 3. Matching reasoning tier (`xhigh`/`high`/`medium`/`low`/`max`), falling back through `medium` -> `high` -> `low` -> `xhigh`.
/// 4. Highest numeric model version (so newer generations like `5` beat `4`).
pub fn select_compatible_model(models: &[DynamicModelEntry], requested: &str) -> Option<String> {
    if models.is_empty() {
        return None;
    }

    let req_lower = requested.trim().to_ascii_lowercase();
    let is_auto = req_lower.is_empty() || req_lower == AUTO_MODEL_ALIAS || req_lower == "default";

    if !is_auto {
        if let Some(exact) = models.iter().find(|m| m.id.eq_ignore_ascii_case(requested.trim())) {
            return Some(exact.id.clone());
        }
    }

    let preferred_family = if !is_auto {
        let inferred = DynamicModelEntry::infer_category(&req_lower);
        if inferred == "other" {
            "gemini".to_string()
        } else {
            inferred
        }
    } else {
        "gemini".to_string()
    };

    let preferred_tier = if is_auto {
        "medium"
    } else {
        effort_tier_for_model(&req_lower).unwrap_or("medium")
    };

    let mut tier_order: Vec<&'static str> = vec![preferred_tier];
    for fallback_tier in ["medium", "high", "low", "xhigh", "max"] {
        if !tier_order.contains(&fallback_tier) {
            tier_order.push(fallback_tier);
        }
    }

    models
        .iter()
        .enumerate()
        .max_by(|(idx_a, a), (idx_b, b)| {
            let fam_score = |cat: &str| -> u8 {
                if cat == preferred_family {
                    3
                } else if cat == "gemini" {
                    2
                } else {
                    1
                }
            };
            let tier_score = |id: &str| -> usize {
                let t = effort_tier_for_model(id).unwrap_or("medium");
                let pos = tier_order.iter().position(|&cand| cand == t).unwrap_or(tier_order.len());
                tier_order.len().saturating_sub(pos)
            };

            let key_a = (
                fam_score(&a.category),
                tier_score(&a.id),
                parse_model_version(&a.id),
                std::cmp::Reverse(*idx_a),
            );
            let key_b = (
                fam_score(&b.category),
                tier_score(&b.id),
                parse_model_version(&b.id),
                std::cmp::Reverse(*idx_b),
            );
            key_a.cmp(&key_b)
        })
        .map(|(_, entry)| entry.id.clone())
}

/// Detects CLI errors caused by a retired/removed model selection or unsupported `--effort`.
pub fn is_unsupported_model_error(err: &str) -> bool {
    let lower = err.to_ascii_lowercase();
    lower.contains("invalid model selection")
        || lower.contains("invalid model")
        || lower.contains("is not recognized as a known model")
        || lower.contains("--effort is not supported for model")
        || lower.contains("does not support --effort")
        || lower.contains("unsupported model")
        || lower.contains("unknown model")
        || lower.contains("no such model")
        || lower.contains("model not found")
        || lower.contains("model is deprecated")
        || lower.contains("has been retired")
        || (lower.contains("available models:") && lower.contains("model"))
}

/// Detects CLI errors specifically rejecting `--effort` on an otherwise valid model ID.
pub fn is_effort_unsupported_error(err: &str) -> bool {
    err.to_ascii_lowercase()
        .contains("--effort is not supported for model")
}

/// Converts a discovery result into the engine-agnostic `ModelCatalog` exposed
/// through `AgentEnginePort::list_models()`.
impl From<DynamicModelDiscovery> for crate::core::ports::ModelCatalog {
    fn from(d: DynamicModelDiscovery) -> Self {
        let source = match d.source {
            ModelSource::Dynamic => "dynamic",
            ModelSource::StaticFallback => "static_fallback",
        };
        let mut models: Vec<crate::core::ports::ModelInfo> = d
            .models
            .into_iter()
            .map(|e| crate::core::ports::ModelInfo {
                id: e.id,
                name: e.name,
                category: e.category,
            })
            .collect();
        if !models
            .iter()
            .any(|m| m.id.eq_ignore_ascii_case(CLI_DEFAULT_MODEL))
        {
            models.insert(
                0,
                crate::core::ports::ModelInfo {
                    id: CLI_DEFAULT_MODEL.to_string(),
                    name: "Default Bawaan AGY CLI (Tanpa Flag --model, Anti-Break)".to_string(),
                    category: "auto".to_string(),
                },
            );
        }
        crate::core::ports::ModelCatalog { models, source }
    }
}

// ---------------------------------------------------------------------------
// Sync alias normalizer (runtime discovery & healing handle upstream changes)
// ---------------------------------------------------------------------------

/// Normalizes and resolves model name aliases, prioritizing Gemini 4 Hydrogen (Medium)
/// as default while keeping explicit model IDs and `"auto"` forward-compatible.
pub fn resolve_model_name(raw: &str) -> anyhow::Result<String> {
    let lower = raw.trim().to_lowercase();
    match lower.as_str() {
        CLI_DEFAULT_MODEL | "cli_default" | "native" | "agy-default" | "server-default"
        | "default" => Ok(CLI_DEFAULT_MODEL.to_string()),
        AUTO_MODEL_ALIAS => Ok(AUTO_MODEL_ALIAS.to_string()),

        // Gemini 4 Hydrogen Family & retired 3.8-flash aliases
        "gemini-4-hydrogen-medium"
        | "hydrogen-medium"
        | "gemini-hydrogen-medium"
        | "gemini-3.8-flash-medium"
        | "flash-medium"
        | "medium"
        | "gemini-medium"
        | "gemini-flash-medium"
        | "flash"
        | "gemini-flash" => Ok(DEFAULT_MODEL.to_string()),

        "gemini-4-hydrogen-high"
        | "hydrogen-high"
        | "gemini-hydrogen-high"
        | "gemini-3.8-flash-high"
        | "flash-high"
        | "high"
        | "gemini-high"
        | "gemini-flash-high" => Ok("gemini-4-hydrogen-high".to_string()),

        "gemini-4-hydrogen-xhigh"
        | "hydrogen-xhigh"
        | "gemini-hydrogen-xhigh"
        | "xhigh"
        | "gemini-xhigh" => Ok("gemini-4-hydrogen-xhigh".to_string()),

        "gemini-4-hydrogen-low"
        | "hydrogen-low"
        | "gemini-hydrogen-low"
        | "gemini-3.8-flash-low"
        | "flash-low"
        | "low"
        | "gemini-low"
        | "gemini-flash-low" => Ok("gemini-4-hydrogen-low".to_string()),

        // Legacy explicit aliases kept for explicit override / runtime healing
        "gemini-3.1-pro-high" | "pro-high" | "pro" | "gemini-pro" => {
            Ok("gemini-3.1-pro-high".to_string())
        }
        "gemini-3.1-pro-low" | "pro-low" => Ok("gemini-3.1-pro-low".to_string()),
        "claude-sonnet-4-6" | "claude-sonnet" | "sonnet" => Ok("claude-sonnet-4-6".to_string()),
        "claude-opus-4-6-thinking" | "claude-opus" | "opus" | "opus-thinking" => {
            Ok("claude-opus-4-6-thinking".to_string())
        }
        "gpt-oss-120b-medium" | "gpt-oss" => Ok("gpt-oss-120b-medium".to_string()),

        other => {
            // Accept any valid future model ID not in an explicit deny list (forward-compat)
            if !other.is_empty()
                && other
                    .chars()
                    .all(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | '.' | ':' | '/'))
            {
                Ok(raw.trim().to_string())
            } else {
                anyhow::bail!("Model '{}' mengandung karakter tidak valid.", other)
            }
        }
    }
}

/// Legacy sync accessor — returns static (id, display_name) tuples.
/// Prefer `fetch_models_from_agy_cli()` for dynamic discovery.
pub fn get_available_models() -> Vec<(&'static str, &'static str)> {
    vec![
        ("gemini-4-hydrogen-medium", "Gemini 4 Hydrogen (Medium) - Default Cepat & Seimbang"),
        ("gemini-4-hydrogen-high",   "Gemini 4 Hydrogen (High) - Penalaran Mendalam"),
        ("gemini-4-hydrogen-xhigh",  "Gemini 4 Hydrogen (XHigh) - Penalaran Ekstra Tinggi"),
        ("gemini-4-hydrogen-low",    "Gemini 4 Hydrogen (Low) - Respons Kilat & Kasual"),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_hydrogen_catalog() -> Vec<DynamicModelEntry> {
        vec![
            DynamicModelEntry {
                id: "gemini-4-hydrogen-high".into(),
                name: "Gemini 4 Hydrogen (High)".into(),
                category: "gemini".into(),
            },
            DynamicModelEntry {
                id: "gemini-4-hydrogen-xhigh".into(),
                name: "Gemini 4 Hydrogen (XHigh)".into(),
                category: "gemini".into(),
            },
            DynamicModelEntry {
                id: "gemini-4-hydrogen-medium".into(),
                name: "Gemini 4 Hydrogen (Medium)".into(),
                category: "gemini".into(),
            },
            DynamicModelEntry {
                id: "gemini-4-hydrogen-low".into(),
                name: "Gemini 4 Hydrogen (Low)".into(),
                category: "gemini".into(),
            },
        ]
    }

    #[test]
    fn test_effort_tier_distinguishes_xhigh_from_high() {
        assert_eq!(effort_tier_for_model("gemini-4-hydrogen-xhigh"), Some("xhigh"));
        assert_eq!(effort_tier_for_model("gemini-4-hydrogen-high"), Some("high"));
        assert_eq!(effort_tier_for_model("gemini-4-hydrogen-medium"), Some("medium"));
        assert_eq!(effort_tier_for_model("gemini-4-hydrogen-low"), Some("low"));
    }

    #[test]
    fn test_select_compatible_model_handles_auto_retired_and_future_generations() {
        let catalog = sample_hydrogen_catalog();
        assert_eq!(
            select_compatible_model(&catalog, "auto").as_deref(),
            Some("gemini-4-hydrogen-medium")
        );
        assert_eq!(
            select_compatible_model(&catalog, "gemini-3.8-flash-high").as_deref(),
            Some("gemini-4-hydrogen-high")
        );
        assert_eq!(
            select_compatible_model(&catalog, "gemini-4-hydrogen-xhigh").as_deref(),
            Some("gemini-4-hydrogen-xhigh")
        );

        let future_catalog = vec![
            DynamicModelEntry {
                id: "gemini-4-hydrogen-medium".into(),
                name: "Gemini 4 Hydrogen (Medium)".into(),
                category: "gemini".into(),
            },
            DynamicModelEntry {
                id: "gemini-5-helium-high".into(),
                name: "Gemini 5 Helium (High)".into(),
                category: "gemini".into(),
            },
            DynamicModelEntry {
                id: "gemini-5-helium-medium".into(),
                name: "Gemini 5 Helium (Medium)".into(),
                category: "gemini".into(),
            },
        ];
        assert_eq!(
            select_compatible_model(&future_catalog, "auto").as_deref(),
            Some("gemini-5-helium-medium")
        );
        // Existing still-supported explicit model stays pinned until retired.
        assert_eq!(
            select_compatible_model(&future_catalog, "gemini-4-hydrogen-medium").as_deref(),
            Some("gemini-4-hydrogen-medium")
        );
    }

    #[test]
    fn test_parse_agy_models_line_handles_spinner_cr_prefix() {
        let line = "\rFetching available models...\rgemini-4-hydrogen-medium\tGemini 4 Hydrogen (Medium)";
        let parsed = parse_agy_models_line(line).expect("must parse clean model after CR");
        assert_eq!(parsed.id, "gemini-4-hydrogen-medium");
        assert_eq!(parsed.category, "gemini");
        assert!(parse_agy_models_line("Fetching available models...").is_none());
    }

    #[test]
    fn test_parse_agy_models_output_handles_json_and_space_columns() {
        let json_out = r#"[{"id":"gemini-5-helium-medium","name":"Gemini 5 Helium (Medium)"}]"#;
        let json_parsed = parse_agy_models_output(json_out);
        assert_eq!(json_parsed.len(), 1);
        assert_eq!(json_parsed[0].id, "gemini-5-helium-medium");

        let spaced_out = "gemini-5-helium-high    Gemini 5 Helium (High)\nFetching models...\n";
        let spaced_parsed = parse_agy_models_output(spaced_out);
        assert_eq!(spaced_parsed.len(), 1);
        assert_eq!(spaced_parsed[0].id, "gemini-5-helium-high");
    }

    #[test]
    fn test_unsupported_model_error_detection() {
        let prod_err = r#"error: invalid model selection (--model "gemini-3.8-flash-medium" --effort "medium"): --effort is not supported for model "gemini-3.8-flash-medium""#;
        assert!(is_unsupported_model_error(prod_err));
        assert!(is_effort_unsupported_error(prod_err));
        assert!(!is_unsupported_model_error("429 quota exceeded"));
    }
}
