// Development-only static server: exactly four known files; no address requests.
const files: Record<string, [string, string]> = {
  '/': ['examples/browser/index.html', 'text/html; charset=utf-8'],
  '/pkg/thikana_wasm.js': ['examples/cloudflare/pkg/thikana_wasm.js', 'text/javascript; charset=utf-8'],
  '/pkg/thikana_wasm_bg.wasm': ['examples/cloudflare/pkg/thikana_wasm_bg.wasm', 'application/wasm'],
  '/model.bin': ['examples/cloudflare/model.bin', 'application/octet-stream'],
};
Bun.serve({ hostname: '127.0.0.1', port: 8788, fetch(req) {
  const item = files[new URL(req.url).pathname];
  return item ? new Response(Bun.file(item[0]), { headers: { 'content-type': item[1] } }) : new Response('Not found', {status: 404});
}});
console.log('Browser demo: http://127.0.0.1:8788');
