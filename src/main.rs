use std::env;
use std::fs;
use std::process;

use llm_eval_ci_gate::{
    format_json_report, format_markdown_report, parse_golden_jsonl, parse_predictions_jsonl,
    run_eval_gate,
};

fn usage() -> &'static str {
    "Usage: llm-eval-ci-gate --golden <golden.jsonl> --predictions <predictions.jsonl> [--min-pass-rate 0.95] [--json]"
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let mut golden_path: Option<String> = None;
    let mut pred_path: Option<String> = None;
    let mut min_pass_rate: f64 = 0.95;
    let mut json_out = false;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--golden" => {
                i += 1;
                golden_path = args.get(i).cloned();
            }
            "--predictions" => {
                i += 1;
                pred_path = args.get(i).cloned();
            }
            "--min-pass-rate" => {
                i += 1;
                let Some(raw) = args.get(i) else {
                    eprintln!("Missing value for --min-pass-rate\n{}", usage());
                    process::exit(2);
                };
                match raw.parse::<f64>() {
                    Ok(v) if v.is_finite() && (0.0..=1.0).contains(&v) => min_pass_rate = v,
                    _ => {
                        eprintln!("Invalid --min-pass-rate '{raw}' (expected 0.0..=1.0)");
                        process::exit(2);
                    }
                }
            }
            "--json" => json_out = true,
            "-h" | "--help" => {
                println!("{}", usage());
                process::exit(0);
            }
            unknown => {
                eprintln!("Unknown argument: {unknown}\n{}", usage());
                process::exit(2);
            }
        }
        i += 1;
    }

    let (Some(golden_path), Some(pred_path)) = (golden_path, pred_path) else {
        eprintln!("{}", usage());
        process::exit(2);
    };

    let golden_raw = fs::read_to_string(&golden_path).unwrap_or_else(|e| {
        eprintln!("Failed to read golden file '{golden_path}': {e}");
        process::exit(2);
    });
    let pred_raw = fs::read_to_string(&pred_path).unwrap_or_else(|e| {
        eprintln!("Failed to read predictions file '{pred_path}': {e}");
        process::exit(2);
    });

    let golden = parse_golden_jsonl(&golden_raw).unwrap_or_else(|e| {
        eprintln!("Failed to parse golden JSONL: {e}");
        process::exit(2);
    });
    let predictions = parse_predictions_jsonl(&pred_raw).unwrap_or_else(|e| {
        eprintln!("Failed to parse predictions JSONL: {e}");
        process::exit(2);
    });

    let summary = run_eval_gate(&golden, &predictions, min_pass_rate);
    if json_out {
        print!("{}", format_json_report(&summary));
    } else {
        print!("{}", format_markdown_report(&summary));
    }

    process::exit(if summary.gate_passed { 0 } else { 1 });
}
