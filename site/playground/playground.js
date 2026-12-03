// Thrift's playground: the Rust lint use case, compiled to WebAssembly, run on pasted text.
// Nothing is sent anywhere: the only requests this page makes are for its own files.

const WASM = "/playground/thrift.wasm";
const MAX_BYTES = 1_000_000;

const form = document.getElementById("form");
const input = document.getElementById("requests");
const provider = document.getElementById("provider");
const result = document.getElementById("result");
const presets = [...document.querySelectorAll("[data-preset]")];

const make = (tag, className, ...children) => {
  const node = document.createElement(tag);
  if (className) node.className = className;
  node.append(...children);
  return node;
};

let module;
let exports;

async function start() {
  const response = await fetch(WASM);
  if (!response.ok) throw new Error(`could not load ${WASM} (HTTP ${response.status})`);
  module = await WebAssembly.compile(await response.arrayBuffer());
  await restart();
}

async function restart() {
  exports = (await WebAssembly.instantiate(module, {})).exports;
}

/** Lint text in the module; returns {report, text} or {error}. */
function lint(text, providerCode) {
  const bytes = new TextEncoder().encode(text);
  if (bytes.length > MAX_BYTES) {
    return {
      error: `input is ${bytes.length} bytes; the playground takes up to ${MAX_BYTES} bytes. Use the CLI for larger logs.`,
    };
  }
  const ptr = exports.thrift_alloc(bytes.length);
  new Uint8Array(exports.memory.buffer, ptr, bytes.length).set(bytes);
  const len = exports.thrift_lint(ptr, bytes.length, providerCode);
  const out = new Uint8Array(exports.memory.buffer, exports.thrift_output(), len);
  return JSON.parse(new TextDecoder().decode(out));
}

const usd = (value) => `$${value.toFixed(4)}`;
const count = (n, word) => `${n.toLocaleString("en")} ${word}${n === 1 ? "" : "s"}`;
/** Show line breaks and tabs as escapes so each side of the diff stays on one line. */
const visible = (text) => text.replaceAll("\n", "\\n").replaceAll("\t", "\\t").replaceAll("\r", "\\r");

function summary(report) {
  const t = report.totals;
  const states = make("div", "states");
  if (!report.findings.length) states.append(make("span", "state ok", "No cache breakers found"));
  if (t.errors) states.append(make("span", "state fail", count(t.errors, "error")));
  if (t.warnings) states.append(make("span", "state warn", count(t.warnings, "warning")));
  const line =
    `${count(report.requests, "request")}, ${count(report.pairs, "compared pair")}. ` +
    `~${t.lost_tokens.toLocaleString("en")} cached tokens lost, est. ${usd(t.wasted_usd)} over these requests.`;
  const parts = [states, make("p", "muted", line)];
  if (t.unpriced_models.length) {
    parts.push(make("p", "meta", `Not in the price table: ${t.unpriced_models.join(", ")}.`));
  }
  return make("div", "totals", ...parts);
}

function finding(f) {
  const caption = make("figcaption", "", `${f.severity} · ${f.rule} · ${f.request}`);
  const text = make("div", "text", make("p", "", `${f.location}: ${f.message}`));
  const price = f.wasted_usd === undefined ? "no price for this model" : `est. ${usd(f.wasted_usd)}`;
  const cost =
    f.lost_tokens > 0
      ? `Lost ~${f.lost_tokens.toLocaleString("en")} cached tokens, ${price} (${f.model}).`
      : `No cached tokens lost (${f.model}).`;
  text.append(make("p", "meta", f.previous ? `${cost} Compared with ${f.previous}.` : cost));
  const block = make("figure", "block", caption, text);
  if (f.changed) {
    const c = f.changed;
    const lines = [
      `  ${c.segment} at byte ${c.offset}, after: ${visible(c.context)}`,
      `- ${visible(c.before)}`,
      `+ ${visible(c.after)}`,
    ].join("\n");
    const code = make("code", "", lines);
    code.dataset.lang = "diff";
    block.append(make("pre", "wrapped", code));
    window.ink?.code(code);
  }
  return make("li", "", block);
}

function textReport(text) {
  const code = make("code", "", text);
  const block = make("figure", "block", make("figcaption", "", "Terminal report"), make("pre", "wrapped", code));
  window.ink?.code(code);
  return block;
}

function show(out) {
  if (out.error) {
    const box = make("p", "out error", out.error);
    box.setAttribute("role", "alert");
    result.replaceChildren(make("span", "state fail", "Could not lint this input"), box);
    return;
  }
  const report = out.report;
  const pre = make("pre", "json", JSON.stringify(report, null, 2));
  const json = make("figure", "block", make("figcaption", "", "JSON report"), pre);
  const list = report.findings.length ? [make("ol", "findings", ...report.findings.map(finding))] : [];
  result.replaceChildren(summary(report), ...list, textReport(out.text), json);
  window.ink?.json(pre, report);
}

async function run() {
  if (!exports) return;
  try {
    show(lint(input.value, Number(provider.value)));
  } catch (error) {
    // A trap leaves the instance unusable: report it and start a fresh one.
    show({ error: `Thrift stopped on this input (${error.message}). Please open an issue with the input that caused it.` });
    await restart();
  }
}

let timer;
function soon() {
  clearTimeout(timer);
  timer = setTimeout(run, 250);
}

function press(name) {
  for (const p of presets) p.setAttribute("aria-pressed", String(p.dataset.preset === name));
}

async function load(name) {
  press(name);
  try {
    const response = await fetch(`/playground/presets/${name}.jsonl`);
    if (!response.ok) throw new Error(`HTTP ${response.status}`);
    input.value = await response.text();
    provider.value = "0";
    run();
  } catch (error) {
    show({ error: `Could not load the ${name} example (${error.message}).` });
  }
}

for (const p of presets) p.addEventListener("click", () => load(p.dataset.preset));
input.addEventListener("input", () => {
  press(null);
  soon();
});
provider.addEventListener("change", run);
form.addEventListener("submit", (event) => {
  event.preventDefault();
  run();
});

start().then(run, (error) => show({ error: `Could not start Thrift in this browser: ${error.message}` }));
