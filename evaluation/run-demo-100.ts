// Run with: bun evaluation/run-demo-100.ts [base-url]
const base = process.argv[2] ?? "http://127.0.0.1:8080";
const lines = (await Bun.file("evaluation/demo-100.tsv").text()).trimEnd().split("\n");
if (lines.length !== 100) throw new Error(`Expected 100 cases, got ${lines.length}`);
const results = [];
for (const [i, line] of lines.entries()) {
  const [address, expected] = line.split("\t");
  if (!address || !expected) throw new Error(`Malformed line ${i + 1}`);
  const response = await fetch(`${base}/v1/detect`, {
    method: "POST", headers: { "content-type": "application/json" },
    body: JSON.stringify({ address }),
  });
  if (!response.ok) throw new Error(`HTTP ${response.status} for case ${i + 1}`);
  const prediction = await response.json();
  // Multiple district mentions are not accepted as a single courier district.
  const actual = prediction.status === "matched" ? prediction.district : "Unknown";
  results.push({ case: i + 1, address, expected, actual, confidence: prediction.confidence, correct: expected === actual });
}
await Bun.write("evaluation/demo-100-results.jsonl", results.map(r => JSON.stringify(r)).join("\n") + "\n");
const known = results.filter(r => r.expected !== "Unknown");
const unknown = results.filter(r => r.expected === "Unknown");
const knownAccepted = known.filter(r => r.actual !== "Unknown");
const unknownPredicted = results.filter(r => r.actual === "Unknown");
const summary = {
  cases: results.length,
  correct: results.filter(r => r.correct).length,
  known_total: known.length,
  known_correct: known.filter(r => r.correct).length,
  known_accepted: knownAccepted.length,
  known_accepted_correct: knownAccepted.filter(r => r.correct).length,
  known_rejected: known.length - knownAccepted.length,
  known_wrong_district: knownAccepted.filter(r => !r.correct).length,
  unknown_total: unknown.length,
  unknown_correct: unknown.filter(r => r.correct).length,
  unknown_wrong_district: unknown.filter(r => !r.correct).length,
  predicted_unknown_total: unknownPredicted.length,
  wrong: results.filter(r => !r.correct),
};
console.log(JSON.stringify(summary, null, 2));
