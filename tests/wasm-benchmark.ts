// Bun-hosted WebAssembly timing smoke test, not a browser or Worker CPU benchmark.
import { readFileSync } from 'node:fs';
const started = performance.now();
const wasm = require('../target/wasm-node/thikana_wasm.js');
wasm.initModel(new Uint8Array(readFileSync(process.argv[2] ?? 'models/Thikana-Tiny.int8')));
const coldMs = performance.now() - started;
const cases = ['boalia rajshai', 'রাজশাহী বাংলাদেশ', 'house 15 road 2', 'mirpur dhka', 'চট্রগ্রাম', 'x'.repeat(2000)];
for (let i = 0; i < 2000; i++) wasm.detectCity(cases[i % cases.length]);
const ns: number[] = [];
for (let i = 0; i < 30000; i++) {
  const start = performance.now(); wasm.detectCity(cases[i % cases.length]); ns.push((performance.now()-start)*1000);
}
ns.sort((a,b)=>a-b);
console.log(JSON.stringify({runtime:'Bun', iterations:ns.length, cold_init_ms:coldMs, unit:'microseconds', p50:ns[Math.floor(ns.length*.50)],p95:ns[Math.floor(ns.length*.95)],p99:ns[Math.floor(ns.length*.99)]}));
