import wasmModule from './generated/thikana_wasm_bg.wasm';
import modelBytes from './model.bin';
import { initSync, initModel, detectCity, modelInfo } from './generated/thikana_wasm.js';

// Both the compiled module and the trained weights are initialized once per isolate.
initSync({ module: wasmModule });
initModel(new Uint8Array(modelBytes));

const cors = {
  'access-control-allow-origin': '*',
  'access-control-allow-methods': 'GET, POST, OPTIONS',
  'access-control-allow-headers': 'content-type, x-api-key',
  'cache-control': 'no-store',
};
const json = (body, status = 200) => Response.json(body, { status, headers: cors });

async function readJson(request, limit) {
  const size = request.headers.get('content-length');
  if (size && (!/^\d+$/.test(size) || Number(size) > limit)) throw new RangeError('Request body too large');
  if (!request.body) throw new SyntaxError('Missing JSON body');
  const reader = request.body.getReader();
  const chunks = [];
  let length = 0;
  while (true) {
    const { value, done } = await reader.read();
    if (done) break;
    length += value.length;
    if (length > limit) {
      await reader.cancel();
      throw new RangeError('Request body too large');
    }
    chunks.push(value);
  }
  const bytes = new Uint8Array(length);
  let offset = 0;
  for (const chunk of chunks) { bytes.set(chunk, offset); offset += chunk.length; }
  return JSON.parse(new TextDecoder('utf-8', { fatal: true }).decode(bytes));
}

export default {
  async fetch(request, env) {
    const path = new URL(request.url).pathname;
    if (request.method === 'OPTIONS') return new Response(null, { status: 204, headers: cors });
    if (path === '/health' && request.method === 'GET') return json({ status: 'ok' });
    if (env.THIKANA_API_KEY && request.headers.get('x-api-key') !== env.THIKANA_API_KEY) {
      return json({ error: 'Unauthorized' }, 401);
    }
    if (path === '/v1/model/info' && request.method === 'GET') return json(modelInfo());
    const batch = path === '/v1/detect/batch';
    if ((path !== '/v1/detect' && !batch) || request.method !== 'POST') return json({ error: 'Not found' }, 404);
    let body;
    try { body = await readJson(request, batch ? 512 * 1024 : 8192); }
    catch (error) { return json({ error: error instanceof RangeError ? 'Request body too large' : 'Invalid JSON body' }, error instanceof RangeError ? 413 : 400); }
    const addresses = batch ? body?.addresses : [body?.address];
    if (!Array.isArray(addresses) || addresses.length > 100 || addresses.some(a => typeof a !== 'string' || new TextEncoder().encode(a).length > 4096)) {
      return json({ error: 'Expected addresses of at most 4096 UTF-8 bytes; batches are limited to 100' }, 400);
    }
    try {
      const results = addresses.map(address => detectCity(address));
      return json(batch ? { results } : results[0]);
    } catch (_) { return json({ error: 'Invalid address' }, 400); }
  },
};
