import init, { initModel, detectCity } from './demo/thikana_wasm.js';

const form = document.querySelector('#form');
const address = document.querySelector('#address');
const result = document.querySelector('#result');
const button = document.querySelector('#detect');
const buttonText = document.querySelector('#button-text');
const status = document.querySelector('#status');
const dot = document.querySelector('#status-dot');
const count = document.querySelector('#count');
const encoder = new TextEncoder();
let ready = false;

function element(tag, className, text) {
  const node = document.createElement(tag);
  if (className) node.className = className;
  if (text !== undefined) node.textContent = text;
  return node;
}
function detail(container, label, value, hint) {
  const block = element('div');
  block.append(element('span', 'detail-label', label));
  if (Array.isArray(value)) {
    const list = element('ul', 'detail-value');
    for (const item of value) list.append(element('li', '', item));
    block.append(list);
  } else block.append(element('div', 'detail-value', value));
  if (hint) block.append(element('div', 'hint', hint));
  container.append(block);
}
function percentage(value) {
  return typeof value === 'number' && Number.isFinite(value) ? `${(value * 100).toFixed(1)}%` : 'Unavailable';
}
function reasonText(reason) {
  const reasons = {
    no_geographic_evidence: 'No supported geographic clues were found.',
    model_unknown: 'The model could not confidently identify one district.',
    low_model_confidence: 'The model did not meet its confidence threshold.',
    multiple_district_mentions: 'More than one district was mentioned.',
    disputed_postal_evidence: 'The postcode evidence is disputed.',
    conflicting_evidence: 'The geographic clues conflict.',
    empty_input: 'Enter an address with geographic clues.',
  };
  return reasons[reason] || 'The available clues were not enough for a confident match.';
}
function render(prediction) {
  result.replaceChildren();
  result.className = 'result';
  const type = prediction.status;
  const label = type === 'matched' ? 'District matched' : type === 'multiple' ? 'Multiple districts' : 'Unknown';
  result.append(element('span', `result-status ${type}`, label));
  if (type === 'matched' && prediction.district) {
    result.append(element('h3', 'district-name', prediction.district));
    if (prediction.district_bn) result.append(element('div', 'district-bn', prediction.district_bn));
    result.append(element('p', 'result-note', 'A district match, not an exact delivery location.'));
  } else {
    result.append(element('h3', 'district-name', type === 'multiple' ? 'More than one district' : 'Not enough certainty'));
    result.append(element('p', 'result-note', reasonText(prediction.reason)));
  }
  const details = element('div', 'details');
  if (type === 'multiple' && prediction.districts?.length) {
    detail(details, 'District mentions, in order', prediction.districts.map(d => `${d.district}${d.district_bn ? ` · ${d.district_bn}` : ''}${d.ambiguous ? ' (ambiguous)' : ''}`), 'Mentions do not establish which destination is intended.');
  }
  if (prediction.locations?.length) {
    detail(details, 'Location clues', prediction.locations.slice(0, 8).map(p => `${p.name}${p.name_bn ? ` · ${p.name_bn}` : ''} (${p.kind}${p.ambiguous ? ', shared name' : ''})`), prediction.locations.length > 8 ? 'Showing the first eight candidates.' : 'Location names may be shared between districts.');
  }
  if (prediction.postcode_candidates?.length) {
    detail(details, 'Postcode candidates', prediction.postcode_candidates.map(p => `${p.code}${p.disputed ? ' (disputed)' : ''}`), 'A number in an address may not be a postcode.');
  }
  detail(details, 'Top model score', percentage(prediction.model_confidence), 'Raw score for the model’s leading class, which can be Unknown; not a guarantee of correctness.');
  detail(details, 'Uncertainty', `Unknown score ${percentage(prediction.unknown_probability)} · margin ${percentage(prediction.margin)}`, 'A low margin means the leading scores are close.');
  if (prediction.evidence_truncated) detail(details, 'Processing limit', 'Some potential evidence was skipped.');
  result.append(details);
}
function updateCount() {
  const bytes = encoder.encode(address.value).length;
  count.textContent = `${bytes.toLocaleString()} / 4,096 bytes`;
  count.classList.toggle('error-message', bytes > 4096);
  return bytes;
}
function predict() {
  if (!ready) return;
  if (!address.value.trim()) { address.focus(); return; }
  if (updateCount() > 4096) {
    result.className = 'result';
    result.replaceChildren(element('p', 'error-message', 'Please use an address of at most 4,096 UTF-8 bytes.'));
    return;
  }
  try { render(detectCity(address.value)); }
  catch (_) {
    result.className = 'result';
    result.replaceChildren(element('p', 'error-message', 'Could not process this address. Please try another.'));
  }
}
address.addEventListener('input', updateCount);
form.addEventListener('submit', event => { event.preventDefault(); predict(); });
for (const chip of document.querySelectorAll('[data-example]')) {
  chip.addEventListener('click', () => { address.value = chip.dataset.example; updateCount(); predict(); });
}
try {
  const [, response] = await Promise.all([init(), fetch(new URL('./demo/model.bin', import.meta.url))]);
  if (!response.ok) throw new Error('Model download failed');
  initModel(new Uint8Array(await response.arrayBuffer()));
  ready = true;
  button.disabled = false;
  buttonText.textContent = 'Find the district';
  status.textContent = 'Model ready · runs in your browser';
  dot.classList.add('ready');
} catch (_) {
  buttonText.textContent = 'Model unavailable';
  status.textContent = 'Could not load the model. Please reload the page.';
  status.classList.add('loading-error');
  dot.classList.add('error');
}
