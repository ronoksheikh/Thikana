// Build the WebAssembly package and copy the model as described in README.md.
// Modules are compiled/loaded once per Worker isolate.
import wasmModule from './pkg/thikana_wasm_bg.wasm';
import modelBytes from './model.bin';
import { initSync, initModel, detectCity } from './pkg/thikana_wasm.js';

initSync({ module: wasmModule });
initModel(new Uint8Array(modelBytes));

export default {
  async fetch(request) {
    const url = new URL(request.url);
    if (request.method === 'GET' && url.pathname === '/health') {
      return new Response('ok');
    }
    if (request.method !== 'POST' || url.pathname !== '/v1/detect') {
      return new Response('Not found', { status: 404 });
    }
    // Enforce bounds on both declared and actual body sizes.
    if (Number(request.headers.get('content-length') || 0) > 8192) {
      return new Response('Request too large', { status: 413 });
    }
    const reader = request.body?.getReader();
    if (!reader) return new Response('Invalid body', { status: 400 });
    const chunks = []; let size = 0;
    while (true) {
      const { done, value } = await reader.read();
      if (done) break;
      size += value.byteLength;
      if (size > 8192) { await reader.cancel(); return new Response('Request too large', { status: 413 }); }
      chunks.push(value);
    }
    const bytes = new Uint8Array(size); let offset = 0;
    for (const chunk of chunks) { bytes.set(chunk, offset); offset += chunk.byteLength; }
    try {
      const body = JSON.parse(new TextDecoder().decode(bytes));
      if (typeof body.address !== 'string') return new Response('Invalid address', { status: 400 });
      return Response.json(detectCity(body.address));
    } catch {
      return new Response('Invalid request', { status: 400 });
    }
  }
};
