export interface GoldenCase {
  id: string;
  requiredSubstrings?: string[];
  requiredCitations?: string[];
  forbiddenSubstrings?: string[];
  requiredJsonKeys?: string[];
  maxLatencyMs?: number;
  maxTokens?: number;
}

export interface PredictionRecord {
  id: string;
  output: string;
  citations?: string[];
  latencyMs?: number;
  totalTokens?: number;
}

export interface CaseResult {
  id: string;
  passed: boolean;
  failures: string[];
}

export interface GateSummary {
  total: number;
  passed: number;
  failed: number;
  passRate: number;
  minPassRate: number;
  gatePassed: boolean;
  results: CaseResult[];
}

export function parseJsonl<T>(raw: string): T[] {
  return raw
    .split(/\r?\n/)
    .map((line) => line.trim())
    .filter((line) => line.length > 0 && !line.startsWith("#"))
    .map((line, idx) => {
      try {
        return JSON.parse(line) as T;
      } catch (err) {
        throw new Error(`Invalid JSON on line ${idx + 1}: ${(err as Error).message}`);
      }
    });
}

export function evaluateCase(golden: GoldenCase, pred: PredictionRecord | undefined): CaseResult {
  const failures: string[] = [];
  if (!pred) {
    return { id: golden.id, passed: false, failures: ["Missing prediction for case id"] };
  }

  const normalizedOutput = pred.output.toLowerCase();

  for (const needle of golden.requiredSubstrings ?? []) {
    if (!normalizedOutput.includes(needle.toLowerCase())) {
      failures.push(`Missing required substring: "${needle}"`);
    }
  }

  for (const banned of golden.forbiddenSubstrings ?? []) {
    if (normalizedOutput.includes(banned.toLowerCase())) {
      failures.push(`Found forbidden substring: "${banned}"`);
    }
  }

  if ((golden.requiredCitations ?? []).length > 0) {
    const cited = new Set((pred.citations ?? []).map((c) => c.trim()));
    for (const reqCite of golden.requiredCitations ?? []) {
      if (!cited.has(reqCite)) {
        failures.push(`Missing grounded citation: "${reqCite}"`);
      }
    }
  }

  if ((golden.requiredJsonKeys ?? []).length > 0) {
    try {
      const parsed = JSON.parse(pred.output) as Record<string, unknown>;
      if (!parsed || typeof parsed !== "object" || Array.isArray(parsed)) {
        failures.push("Output JSON is not an object");
      } else {
        for (const key of golden.requiredJsonKeys ?? []) {
          if (!(key in parsed) || parsed[key] === null || parsed[key] === "") {
            failures.push(`Missing or empty JSON key: "${key}"`);
          }
        }
      }
    } catch {
      failures.push("Output is not valid JSON");
    }
  }

  if (typeof golden.maxLatencyMs === "number" && typeof pred.latencyMs === "number") {
    if (pred.latencyMs > golden.maxLatencyMs) {
      failures.push(`Latency ${pred.latencyMs}ms exceeded cap ${golden.maxLatencyMs}ms`);
    }
  }

  if (typeof golden.maxTokens === "number" && typeof pred.totalTokens === "number") {
    if (pred.totalTokens > golden.maxTokens) {
      failures.push(`Token usage ${pred.totalTokens} exceeded cap ${golden.maxTokens}`);
    }
  }

  return { id: golden.id, passed: failures.length === 0, failures };
}

export function runEvalGate(
  goldenCases: GoldenCase[],
  predictions: PredictionRecord[],
  minPassRate = 0.95,
): GateSummary {
  const byId = new Map<string, PredictionRecord>();
  for (const pred of predictions) {
    byId.set(pred.id, pred);
  }
  const results = goldenCases.map((g) => evaluateCase(g, byId.get(g.id)));
  const passed = results.filter((r) => r.passed).length;
  const total = results.length;
  const passRate = total === 0 ? 0 : passed / total;
  return {
    total,
    passed,
    failed: total - passed,
    passRate,
    minPassRate,
    gatePassed: total > 0 && passRate >= minPassRate,
    results,
  };
}

export function formatMarkdownReport(summary: GateSummary): string {
  const pct = (summary.passRate * 100).toFixed(1);
  const targetPct = (summary.minPassRate * 100).toFixed(1);
  const lines = [
    `# LLM Evaluation CI Gate — ${summary.gatePassed ? "PASS" : "FAIL"}`,
    "",
    `- **Score**: ${summary.passed}/${summary.total} (${pct}%, threshold >= ${targetPct}%)`,
    "",
    "| Case ID | Status | Details |",
    "|---|---|---|",
  ];
  for (const r of summary.results) {
    const details = r.passed ? "OK" : r.failures.join("; ");
    lines.push(`| \`${r.id}\` | ${r.passed ? "PASS" : "FAIL"} | ${details} |`);
  }
  return lines.join("\n") + "\n";
}
