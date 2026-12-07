# llm-eval-ci-gate

Zero-dependency TypeScript CI gate for deterministic LLM and grounded RAG accuracy regression checks.

Most production LLM bugs happen silently: a prompt tweak drops exact source citations, a model swap breaks JSON extraction keys, or a system prompt edit re-introduces prohibited claims. This lightweight harness runs in GitHub Actions on every pull request and fails the build when predictions regress against your golden JSONL evaluation set.

## What It Checks
- **Grounded RAG Citations**: Verifies required document/span citation IDs are present.
- **Structured Extraction Schema**: Validates JSON parseability and non-empty required keys (e.g., AI-OCR invoices/contracts).
- **Forbidden Claim Guardrails**: Catches prohibited phrases or hallucinated guarantees.
- **Latency & Token Budgets**: Enforces hard `maxLatencyMs` and `maxTokens` caps per case.
- **Pass-Rate Gate**: Exits `0` when `passRate >= minPassRate`, exits `1` on regression.

## Quick Start (Node 22+, Zero Dependencies)
```bash
# Run unit tests
npm test

# Run passing sample gate (exits 0)
npm run demo:pass

# Run regressed sample gate (exits 1 with failure table)
npm run demo:regress
```

## Author
Maintained by **Akimitsu Koshikawa** ([torcheees Inc.](https://torcheees.com/en/global), Tokyo).  
Need a production CI LLM eval harness or grounded `pgvector` RAG pipeline wired into your repo? See [torcheees.com/en/global](https://torcheees.com/en/global).
