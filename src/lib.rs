pub mod json;

use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;

use crate::json::{escape_json_string, JsonValue};

#[derive(Debug, Clone, PartialEq)]
pub struct GoldenCase {
    pub id: String,
    pub required_substrings: Vec<String>,
    pub required_citations: Vec<String>,
    pub forbidden_substrings: Vec<String>,
    pub required_json_keys: Vec<String>,
    pub max_latency_ms: Option<f64>,
    pub max_tokens: Option<u64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PredictionRecord {
    pub id: String,
    pub output: String,
    pub citations: Vec<String>,
    pub latency_ms: Option<f64>,
    pub total_tokens: Option<u64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CaseResult {
    pub id: String,
    pub passed: bool,
    pub failures: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GateSummary {
    pub total: usize,
    pub passed: usize,
    pub failed: usize,
    pub pass_rate: f64,
    pub min_pass_rate: f64,
    pub gate_passed: bool,
    pub results: Vec<CaseResult>,
}

fn parse_jsonl_objects(raw: &str) -> Result<Vec<(usize, JsonValue)>, String> {
    let clean = raw.strip_prefix('\u{feff}').unwrap_or(raw);
    let mut out = Vec::new();
    for (idx, line) in clean.lines().enumerate() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let line_no = idx + 1;
        let value =
            json::parse(trimmed).map_err(|err| format!("Invalid JSON on line {line_no}: {err}"))?;
        if value.as_object().is_none() {
            return Err(format!("Expected JSON object on line {line_no}"));
        }
        out.push((line_no, value));
    }
    Ok(out)
}

fn get_required_string(obj: &JsonValue, key: &str, line_no: usize) -> Result<String, String> {
    match obj.get(key) {
        Some(v) => v
            .as_str()
            .map(ToOwned::to_owned)
            .ok_or_else(|| format!("Field '{key}' must be a string on line {line_no}")),
        None => Err(format!("Missing required field '{key}' on line {line_no}")),
    }
}

fn get_optional_string_vec(
    obj: &JsonValue,
    key: &str,
    line_no: usize,
) -> Result<Vec<String>, String> {
    let Some(val) = obj.get(key) else {
        return Ok(Vec::new());
    };
    if val.is_null() {
        return Ok(Vec::new());
    }
    let arr = val
        .as_array()
        .ok_or_else(|| format!("Field '{key}' must be an array on line {line_no}"))?;
    let mut result = Vec::with_capacity(arr.len());
    for item in arr {
        let s = item.as_str().ok_or_else(|| {
            format!("Every element of '{key}' must be a string on line {line_no}")
        })?;
        result.push(s.to_string());
    }
    Ok(result)
}

fn get_optional_f64(obj: &JsonValue, key: &str, line_no: usize) -> Result<Option<f64>, String> {
    let Some(val) = obj.get(key) else {
        return Ok(None);
    };
    if val.is_null() {
        return Ok(None);
    }
    let n = val
        .as_f64()
        .ok_or_else(|| format!("Field '{key}' must be a number on line {line_no}"))?;
    Ok(Some(n))
}

fn get_optional_u64(obj: &JsonValue, key: &str, line_no: usize) -> Result<Option<u64>, String> {
    let Some(n) = get_optional_f64(obj, key, line_no)? else {
        return Ok(None);
    };
    if n < 0.0 || n.fract() != 0.0 || n > (u64::MAX as f64) {
        return Err(format!(
            "Field '{key}' must be a non-negative integer on line {line_no}"
        ));
    }
    Ok(Some(n as u64))
}

pub fn parse_golden_jsonl(raw: &str) -> Result<Vec<GoldenCase>, String> {
    let rows = parse_jsonl_objects(raw)?;
    let mut cases = Vec::with_capacity(rows.len());
    for (line_no, obj) in rows {
        cases.push(GoldenCase {
            id: get_required_string(&obj, "id", line_no)?,
            required_substrings: get_optional_string_vec(&obj, "requiredSubstrings", line_no)?,
            required_citations: get_optional_string_vec(&obj, "requiredCitations", line_no)?,
            forbidden_substrings: get_optional_string_vec(&obj, "forbiddenSubstrings", line_no)?,
            required_json_keys: get_optional_string_vec(&obj, "requiredJsonKeys", line_no)?,
            max_latency_ms: get_optional_f64(&obj, "maxLatencyMs", line_no)?,
            max_tokens: get_optional_u64(&obj, "maxTokens", line_no)?,
        });
    }
    Ok(cases)
}

pub fn parse_predictions_jsonl(raw: &str) -> Result<Vec<PredictionRecord>, String> {
    let rows = parse_jsonl_objects(raw)?;
    let mut records = Vec::with_capacity(rows.len());
    for (line_no, obj) in rows {
        records.push(PredictionRecord {
            id: get_required_string(&obj, "id", line_no)?,
            output: get_required_string(&obj, "output", line_no)?,
            citations: get_optional_string_vec(&obj, "citations", line_no)?,
            latency_ms: get_optional_f64(&obj, "latencyMs", line_no)?,
            total_tokens: get_optional_u64(&obj, "totalTokens", line_no)?,
        });
    }
    Ok(records)
}

pub fn evaluate_case(golden: &GoldenCase, pred: Option<&PredictionRecord>) -> CaseResult {
    let Some(pred) = pred else {
        return CaseResult {
            id: golden.id.clone(),
            passed: false,
            failures: vec!["Missing prediction for case id".to_string()],
        };
    };

    let mut failures = Vec::new();
    let normalized_output = pred.output.to_lowercase();

    for needle in &golden.required_substrings {
        if !normalized_output.contains(&needle.to_lowercase()) {
            failures.push(format!("Missing required substring: \"{needle}\""));
        }
    }

    for banned in &golden.forbidden_substrings {
        if normalized_output.contains(&banned.to_lowercase()) {
            failures.push(format!("Found forbidden substring: \"{banned}\""));
        }
    }

    if !golden.required_citations.is_empty() {
        let cited: HashSet<&str> = pred.citations.iter().map(|c| c.trim()).collect();
        for req_cite in &golden.required_citations {
            if !cited.contains(req_cite.as_str()) {
                failures.push(format!("Missing grounded citation: \"{req_cite}\""));
            }
        }
    }

    if !golden.required_json_keys.is_empty() {
        match json::parse(&pred.output) {
            Ok(parsed) => {
                if parsed.as_object().is_none() {
                    failures.push("Output JSON is not an object".to_string());
                } else {
                    for key in &golden.required_json_keys {
                        match parsed.get(key) {
                            None => {
                                failures.push(format!("Missing or empty JSON key: \"{key}\""));
                            }
                            Some(val) if val.is_null() || val.as_str() == Some("") => {
                                failures.push(format!("Missing or empty JSON key: \"{key}\""));
                            }
                            Some(_) => {}
                        }
                    }
                }
            }
            Err(_) => {
                failures.push("Output is not valid JSON".to_string());
            }
        }
    }

    if let (Some(max_latency), Some(actual_latency)) = (golden.max_latency_ms, pred.latency_ms) {
        if actual_latency > max_latency {
            failures.push(format!(
                "Latency {actual_latency}ms exceeded cap {max_latency}ms"
            ));
        }
    }

    if let (Some(max_tokens), Some(actual_tokens)) = (golden.max_tokens, pred.total_tokens) {
        if actual_tokens > max_tokens {
            failures.push(format!(
                "Token usage {actual_tokens} exceeded cap {max_tokens}"
            ));
        }
    }

    CaseResult {
        id: golden.id.clone(),
        passed: failures.is_empty(),
        failures,
    }
}

pub fn run_eval_gate(
    golden_cases: &[GoldenCase],
    predictions: &[PredictionRecord],
    min_pass_rate: f64,
) -> GateSummary {
    let mut by_id: HashMap<&str, &PredictionRecord> = HashMap::with_capacity(predictions.len());
    for pred in predictions {
        by_id.insert(pred.id.as_str(), pred);
    }

    let results: Vec<CaseResult> = golden_cases
        .iter()
        .map(|g| evaluate_case(g, by_id.get(g.id.as_str()).copied()))
        .collect();

    let passed = results.iter().filter(|r| r.passed).count();
    let total = results.len();
    let pass_rate = if total == 0 {
        0.0
    } else {
        (passed as f64) / (total as f64)
    };

    GateSummary {
        total,
        passed,
        failed: total - passed,
        pass_rate,
        min_pass_rate,
        gate_passed: total > 0 && pass_rate >= min_pass_rate,
        results,
    }
}

pub fn format_markdown_report(summary: &GateSummary) -> String {
    let status = if summary.gate_passed { "PASS" } else { "FAIL" };
    let pct = summary.pass_rate * 100.0;
    let target_pct = summary.min_pass_rate * 100.0;

    let mut out = String::new();
    let _ = writeln!(out, "# LLM Evaluation CI Gate — {status}");
    let _ = writeln!(out);
    let _ = writeln!(
        out,
        "- **Score**: {}/{} ({pct:.1}%, threshold >= {target_pct:.1}%)",
        summary.passed, summary.total
    );
    let _ = writeln!(out);
    let _ = writeln!(out, "| Case ID | Status | Details |");
    let _ = writeln!(out, "|---|---|---|");
    for r in &summary.results {
        let row_status = if r.passed { "PASS" } else { "FAIL" };
        let details = if r.passed {
            "OK".to_string()
        } else {
            r.failures.join("; ").replace('|', "\\|")
        };
        let _ = writeln!(out, "| `{}` | {row_status} | {details} |", r.id);
    }
    out
}

pub fn format_json_report(summary: &GateSummary) -> String {
    let mut out = String::from("{\n");
    let _ = writeln!(out, "  \"total\": {},", summary.total);
    let _ = writeln!(out, "  \"passed\": {},", summary.passed);
    let _ = writeln!(out, "  \"failed\": {},", summary.failed);
    let _ = writeln!(out, "  \"passRate\": {},", summary.pass_rate);
    let _ = writeln!(out, "  \"minPassRate\": {},", summary.min_pass_rate);
    let _ = writeln!(out, "  \"gatePassed\": {},", summary.gate_passed);
    let _ = writeln!(out, "  \"results\": [");
    for (idx, r) in summary.results.iter().enumerate() {
        let comma = if idx + 1 < summary.results.len() {
            ","
        } else {
            ""
        };
        let failures_json: Vec<String> = r.failures.iter().map(|f| escape_json_string(f)).collect();
        let _ = writeln!(
            out,
            "    {{\"id\": {}, \"passed\": {}, \"failures\": [{}]}}{comma}",
            escape_json_string(&r.id),
            r.passed,
            failures_json.join(", ")
        );
    }
    let _ = writeln!(out, "  ]");
    out.push_str("}\n");
    out
}
