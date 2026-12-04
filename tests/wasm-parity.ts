// Run after building the nodejs wasm-bindgen package; see README.
import { readFileSync } from 'node:fs';
const wasm = require('../target/wasm-node/thikana_wasm.js');
const model = process.argv[2] ?? 'models/Thikana-Tiny.int8';
let rejected = false;
try { wasm.initModel(new Uint8Array([0, 1, 2])); } catch { rejected = true; }
if (!rejected) throw new Error('invalid model was accepted');
wasm.initModel(new Uint8Array(readFileSync(model)));
const rows = (await Bun.file('evaluation/demo-100.tsv').text()).trimEnd().split('\n');
rows.push('dhka rajshahi\tUnknown', 'rajshahi dhaka\tUnknown', 'unicorn moon planet\tUnknown', 'Savar Dhaka 1340\tDhaka', 'Mirpur\tUnknown', 'Bakshigonj 2140\tUnknown');
let maxDelta = 0;
for (const row of rows) {
  const [address] = row.split('\t');
  const run = Bun.spawnSync(['target/release/thikana', 'predict', address, '--model', model]);
  if (run.exitCode !== 0) throw new Error(new TextDecoder().decode(run.stderr));
  const native = JSON.parse(new TextDecoder().decode(run.stdout));
  const web = wasm.detectCity(address);
  if (native.status !== web.status || native.district_id !== web.district_id || native.reason !== web.reason || native.evidence_truncated !== web.evidence_truncated || JSON.stringify(native.districts) !== JSON.stringify(web.districts) || JSON.stringify(native.locations) !== JSON.stringify(web.locations) || JSON.stringify(native.postcode_candidates) !== JSON.stringify(web.postcode_candidates)) throw new Error(`decision differs: ${address}`);
  for (const field of ['confidence', 'model_confidence', 'margin', 'unknown_probability']) maxDelta = Math.max(maxDelta, Math.abs(native[field] - web[field]));
}
if (maxDelta > 0.0001) throw new Error(`probability delta too large: ${maxDelta}`);
console.log(`native/WASM parity: ${rows.length} cases, max probability delta ${maxDelta}`);
