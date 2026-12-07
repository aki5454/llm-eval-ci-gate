import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { formatMarkdownReport, parseJsonl, runEvalGate, type GoldenCase, type PredictionRecord } from "../src/eval-gate.ts";

test("passes when all citations, JSON keys, and guardrails match", () => {
  const golden = parseJsonl<GoldenCase>(readFileSync(new URL("../examples/golden.jsonl", import.meta.url), "utf-8"));
  const preds = parseJsonl<PredictionRecord>(readFileSync(new URL("../examples/predictions-pass.jsonl", import.meta.url), "utf-8"));
  const summary = runEvalGate(golden, preds, 1.0);
  assert.equal(summary.gatePassed, true);
  assert.equal(summary.passed, 3);
  assert.equal(summary.failed, 0);
  assert.match(formatMarkdownReport(summary), /PASS/);
});

test("fails gate when citations drop, forbidden claims appear, or JSON keys are missing", () => {
  const golden = parseJsonl<GoldenCase>(readFileSync(new URL("../examples/golden.jsonl", import.meta.url), "utf-8"));
  const preds = parseJsonl<PredictionRecord>(readFileSync(new URL("../examples/predictions-regress.jsonl", import.meta.url), "utf-8"));
  const summary = runEvalGate(golden, preds, 0.95);
  assert.equal(summary.gatePassed, false);
  assert.equal(summary.failed, 3);
  assert.match(summary.results[0].failures.join(" "), /Missing grounded citation/);
  assert.match(summary.results[0].failures.join(" "), /Found forbidden substring/);
  assert.match(summary.results[1].failures.join(" "), /Missing or empty JSON key/);
});

test("fails when latency or token budget exceeds threshold", () => {
  const summary = runEvalGate(
    [{ id: "budget-01", requiredSubstrings: ["ok"], maxLatencyMs: 500, maxTokens: 100 }],
    [{ id: "budget-01", output: "ok", latencyMs: 800, totalTokens: 150 }],
    1.0,
  );
  assert.equal(summary.gatePassed, false);
  assert.equal(summary.results[0].failures.length, 2);
});
