# llm-eval-ci-gate

Zero-dependency Rust CI gate for deterministic LLM and grounded RAG accuracy regression checks.

Most production LLM bugs happen silently: a prompt tweak drops exact source citations, a model swap breaks JSON extraction keys, or a system prompt edit re-introduces prohibited claims. This lightweight, single-binary Rust harness runs in GitHub Actions on every pull request with zero external crate dependencies and fails the build when predictions regress against your golden JSONL evaluation set.

## What It Checks
- **Grounded RAG Citations**: Verifies required document/span citation IDs are present.
- **Structured Extraction Schema**: Validates RFC 8259 JSON parseability and non-empty required keys (e.g., AI-OCR invoices/contracts).
- **Forbidden Claim Guardrails**: Catches prohibited phrases or hallucinated guarantees.
- **Latency & Token Budgets**: Enforces hard `maxLatencyMs` and `maxTokens` caps per case.
- **Pass-Rate Gate**: Exits `0` when `passRate >= minPassRate`, exits `1` on regression.

## Quick Start (Rust 1.75+, Zero External Crates)
```bash
# Run unit & integration tests
cargo test

# Run passing sample gate (exits 0)
cargo run -- --golden examples/golden.jsonl --predictions examples/predictions-pass.jsonl --min-pass-rate 1.0

# Run regressed sample gate (exits 1 with Markdown failure table)
cargo run -- --golden examples/golden.jsonl --predictions examples/predictions-regress.jsonl --min-pass-rate 0.95

# Emit machine-readable JSON output
cargo run -- --golden examples/golden.jsonl --predictions examples/predictions-pass.jsonl --json
```

## Author
Maintained by **Akimitsu Koshikawa** ([torcheees Inc.](https://torcheees.com/en/global), Tokyo).  
Need a production CI LLM eval harness or grounded `pgvector` RAG pipeline wired into your repo? See [torcheees.com/en/global](https://torcheees.com/en/global).
