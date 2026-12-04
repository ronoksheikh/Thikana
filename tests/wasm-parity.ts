// Run after building the nodejs wasm-bindgen package; see README.
import { readFileSync } from 'node:fs';
const wasm = require('../target/wasm-node/thikana_wasm.js');
const model = process.argv[2] ?? 'models/Thikana-Tiny.int8';
let rejected = false;
try { wasm.initModel(new Uint8Array([0, 1, 2])); } catch { rejected = true; }
if (!rejected) throw new Error('invalid model was accepted');
wasm.initModel(new Uint8Array(readFileSync(model)));
const rows = (await Bun.file('evaluation/demo-100.tsv').text()).trimEnd().split('\n');
let maxDelta = 0;
for (const row of rows) {
  const [address] = row.split('\t');
  const run = Bun.spawnSync(['target/release/thikana', 'predict', address, '--model', model]);
  if (run.exitCode !== 0) throw new Error(new TextDecoder().decode(run.stderr));
  const native = JSON.parse(new TextDecoder().decode(run.stdout));
  const web = wasm.detectCity(address);
  if (native.status !== web.status || native.district_id !== web.district_id) throw new Error(`decision differs: ${address}`);
  for (const field of ['confidence', 'margin', 'unknown_probability']) maxDelta = Math.max(maxDelta, Math.abs(native[field] - web[field]));
}
if (maxDelta > 0.0001) throw new Error(`probability delta too large: ${maxDelta}`);
console.log(`native/WASM parity: ${rows.length} cases, max probability delta ${maxDelta}`);
