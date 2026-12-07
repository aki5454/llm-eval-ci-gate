import { readFileSync } from "node:fs";
import { formatMarkdownReport, parseJsonl, runEvalGate, type GoldenCase, type PredictionRecord } from "./eval-gate.ts";

function getArg(flag: string, fallback?: string): string | undefined {
  const idx = process.argv.indexOf(flag);
  return idx >= 0 && idx + 1 < process.argv.length ? process.argv[idx + 1] : fallback;
}

const goldenPath = getArg("--golden");
const predPath = getArg("--predictions");
const minPassRate = Number(getArg("--min-pass-rate", "0.95"));
const jsonOut = process.argv.includes("--json");

if (!goldenPath || !predPath) {
  console.error("Usage: node src/cli.ts --golden <golden.jsonl> --predictions <predictions.jsonl> [--min-pass-rate 0.95] [--json]");
  process.exit(2);
}

const golden = parseJsonl<GoldenCase>(readFileSync(goldenPath, "utf-8"));
const predictions = parseJsonl<PredictionRecord>(readFileSync(predPath, "utf-8"));
const summary = runEvalGate(golden, predictions, minPassRate);

if (jsonOut) {
  console.log(JSON.stringify(summary, null, 2));
} else {
  process.stdout.write(formatMarkdownReport(summary));
}

process.exit(summary.gatePassed ? 0 : 1);
