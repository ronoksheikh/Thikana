// Exercise the browser demo's UI wiring with the real bundled WASM and weights.
// Run with: bun tests/browser-demo.ts
class Node {
  className = '';
  textContent = '';
  value = '';
  disabled = false;
  dataset: Record<string, string> = {};
  children: Node[] = [];
  handlers: Record<string, Function> = {};
  classList = { add: (..._names: string[]) => {}, toggle: (_name: string, _value: boolean) => {} };
  append(...nodes: Node[]) { this.children.push(...nodes); }
  replaceChildren(...nodes: Node[]) { this.children = nodes; }
  addEventListener(type: string, listener: Function) { this.handlers[type] = listener; }
  focus() {}
  text(): string { return [this.textContent, ...this.children.map(node => node.text())].join(' '); }
}
const names = ['form', 'address', 'result', 'detect', 'button-text', 'status', 'status-dot', 'count'];
const nodes = Object.fromEntries(names.map(name => [name, new Node()]));
const chips = ['Savar Dhaka 1340', 'রাজশাহী বাংলাদেশ', 'dhka rajshahi', 'house 15 road 2'].map(example => { const n = new Node(); n.dataset.example = example; return n; });
(globalThis as any).document = {
  querySelector: (selector: string) => nodes[selector.slice(1)],
  querySelectorAll: () => chips,
  createElement: () => new Node(),
};
const realFetch = globalThis.fetch;
const fetched: string[] = [];
(globalThis as any).fetch = async (input: URL | string, options: unknown) => {
  const url = String(input);
  fetched.push(url);
  if (url.startsWith('file:')) {
    const file = Bun.file(new URL(url));
    return new Response(file, { headers: { 'content-type': url.endsWith('.wasm') ? 'application/wasm' : 'application/octet-stream' } });
  }
  return realFetch(input, options as RequestInit);
};
await import('../docs/demo.js');
const check = (condition: unknown, message: string) => { if (!condition) throw new Error(message); };
check(!nodes.detect.disabled && nodes.status.textContent.includes('ready'), 'model did not initialize');
const initialFetches = fetched.length;
for (const [index, expected] of [[0, 'Dhaka'], [1, 'Rajshahi'], [2, 'More than one district'], [3, 'Not enough certainty']] as const) {
  chips[index].handlers.click();
  check(nodes.result.text().includes(expected), `missing ${expected}: ${nodes.result.text()}`);
}
check(fetched.length === initialFetches, 'prediction made a network request');
nodes.address.value = 'a'.repeat(4097);
nodes.form.handlers.submit({ preventDefault() {} });
check(nodes.result.text().includes('4,096'), 'input limit not enforced');
console.log('Browser demo wiring and local WASM predictions passed; no requests during prediction.');
