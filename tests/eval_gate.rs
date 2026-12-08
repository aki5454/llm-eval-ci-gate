use std::fs;
use std::path::PathBuf;

use llm_eval_ci_gate::json;
use llm_eval_ci_gate::{
    format_json_report, format_markdown_report, parse_golden_jsonl, parse_predictions_jsonl,
    run_eval_gate, GoldenCase, PredictionRecord,
};

fn example_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("examples")
        .join(name)
}

#[test]
fn passes_when_all_citations_json_keys_and_guardrails_match() {
    let golden = parse_golden_jsonl(&fs::read_to_string(example_path("golden.jsonl")).unwrap())
        .expect("golden jsonl should parse");
    let preds = parse_predictions_jsonl(
        &fs::read_to_string(example_path("predictions-pass.jsonl")).unwrap(),
    )
    .expect("pass jsonl should parse");

    let summary = run_eval_gate(&golden, &preds, 1.0);
    assert!(summary.gate_passed);
    assert_eq!(summary.passed, 3);
    assert_eq!(summary.failed, 0);
    assert!(format_markdown_report(&summary).contains("PASS"));

    let json_report = format_json_report(&summary);
    let parsed = json::parse(&json_report).expect("json report must be valid JSON");
    assert_eq!(parsed.get("gatePassed"), Some(&json::JsonValue::Bool(true)));
}

#[test]
fn fails_gate_when_citations_drop_forbidden_claims_appear_or_json_keys_missing() {
    let golden = parse_golden_jsonl(&fs::read_to_string(example_path("golden.jsonl")).unwrap())
        .expect("golden jsonl should parse");
    let preds = parse_predictions_jsonl(
        &fs::read_to_string(example_path("predictions-regress.jsonl")).unwrap(),
    )
    .expect("regress jsonl should parse");

    let summary = run_eval_gate(&golden, &preds, 0.95);
    assert!(!summary.gate_passed);
    assert_eq!(summary.failed, 3);
    let r0 = summary.results[0].failures.join(" ");
    assert!(r0.contains("Missing grounded citation"));
    assert!(r0.contains("Found forbidden substring"));
    let r1 = summary.results[1].failures.join(" ");
    assert!(r1.contains("Missing or empty JSON key"));
}

#[test]
fn fails_when_latency_or_token_budget_exceeds_threshold() {
    let golden = vec![GoldenCase {
        id: "budget-01".to_string(),
        required_substrings: vec!["ok".to_string()],
        required_citations: vec![],
        forbidden_substrings: vec![],
        required_json_keys: vec![],
        max_latency_ms: Some(500.0),
        max_tokens: Some(100),
    }];
    let preds = vec![PredictionRecord {
        id: "budget-01".to_string(),
        output: "ok".to_string(),
        citations: vec![],
        latency_ms: Some(800.0),
        total_tokens: Some(150),
    }];

    let summary = run_eval_gate(&golden, &preds, 1.0);
    assert!(!summary.gate_passed);
    assert_eq!(summary.results[0].failures.len(), 2);
}

#[test]
fn handles_missing_prediction_and_unicode_json_escapes() {
    let raw = r#"{"id":"jp-01","output":"{\"title\":\"\u6771\u4eac\ud83d\ude80\"}","citations":["doc:jp#1"]}"#;
    let preds = parse_predictions_jsonl(raw).expect("unicode escapes should parse");
    let golden = vec![
        GoldenCase {
            id: "jp-01".to_string(),
            required_substrings: vec![],
            required_citations: vec!["doc:jp#1".to_string()],
            forbidden_substrings: vec![],
            required_json_keys: vec!["title".to_string()],
            max_latency_ms: None,
            max_tokens: None,
        },
        GoldenCase {
            id: "missing-02".to_string(),
            required_substrings: vec!["hello".to_string()],
            required_citations: vec![],
            forbidden_substrings: vec![],
            required_json_keys: vec![],
            max_latency_ms: None,
            max_tokens: None,
        },
    ];

    let summary = run_eval_gate(&golden, &preds, 1.0);
    assert!(!summary.gate_passed);
    assert!(summary.results[0].passed);
    assert!(!summary.results[1].passed);
    assert!(summary.results[1].failures[0].contains("Missing prediction"));
}

#[test]
fn rejects_signed_hex_escape_and_accepts_utf8_bom_jsonl() {
    assert!(json::parse(r#"{"k":"\u+041"}"#).is_err());
    let bom_jsonl = "\u{feff}{\"id\":\"bom-01\",\"requiredSubstrings\":[\"ok\"]}\n";
    let parsed = parse_golden_jsonl(bom_jsonl).expect("BOM-prefixed JSONL should parse");
    assert_eq!(parsed.len(), 1);
    assert_eq!(parsed[0].id, "bom-01");
}
