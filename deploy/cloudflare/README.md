# Thikana on Cloudflare Workers

This directory is a self-contained Worker with compiled WebAssembly and the trained Thikana-Base-v3 INT8 model. The geographic index is included in the WASM module. You do not need Rust or model training to deploy it.

Use the Deploy to Cloudflare button in the [Thikana repository](https://github.com/ronoksheikh/Thikana). Cloudflare will ask you to sign in, connect a Git account, and configure a Worker in your account. After deployment, use the URL Cloudflare provides:

```sh
curl https://YOUR-WORKER.workers.dev/v1/detect \
  -H 'content-type: application/json' \
  -d '{"address":"Savar Dhaka 1340"}'
```

`POST /v1/detect/batch` accepts `{"addresses":["Dhaka", "রাজশাহী"]}` and returns `results`. `GET /health` and `GET /v1/model/info` are also available. Requests are limited to 8 KiB for single detection, 512 KiB for batches, 100 addresses per batch, and 4,096 UTF-8 bytes per address. The Worker does not log addresses.

To require an API key, add the `THIKANA_API_KEY` secret in the Cloudflare dashboard or run `bunx wrangler secret put THIKANA_API_KEY` after configuring Wrangler. Supply it as the `x-api-key` header. Health checks remain public. Browser code cannot keep a bundled API key secret.

The response can contain location and postcode candidates, multiple district mentions, or an unknown result. Candidates are clues, and the model confidence is not a guarantee. See the repository's evaluation report for the measured results and their limits.

For local development, run `bun install` and `bun run dev`. To deploy from this directory, run `bun run deploy`. License information for the source datasets is included in `licenses/`.

To check the local endpoints, start `bun run dev -- --port 8799` in one terminal and run `bun run test` in another. From the full Thikana repository, maintainers can refresh the checked-in WASM and weights with `./scripts/build-worker.sh` (requires the `wasm32-unknown-unknown` target and `wasm-bindgen-cli` 0.2.105).
