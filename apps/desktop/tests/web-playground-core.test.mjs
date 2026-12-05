import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import {
  MAX_SHARED_CODE_BYTES,
  PLAYGROUND_EXAMPLES,
  createPlaygroundRuntime,
  decodeSharedCode,
  encodeSharedCode,
  loadPlaygroundRuntime,
} from "../../web-playground/playground-core.mjs";
import { LESSON_SOLUTIONS } from "../../web-playground/lessons.mjs";

function createFakeElement(tag) {
  const listeners = new Map();
  const attributes = new Map();
  const el = {
    tagName: tag.toUpperCase(),
    children: [],
    dataset: {},
    style: {},
    hidden: false,
    disabled: false,
    value: "",
    textContent: "",
    scrollTop: 0,
    scrollLeft: 0,
    selectionStart: 0,
    selectionEnd: 0,
    attributes,
    setAttribute(name, value) {
      attributes.set(name, String(value));
      if (name.startsWith("data-")) {
        const key = name.slice(5).replace(/-([a-z])/g, (_, ch) => ch.toUpperCase());
        el.dataset[key] = String(value);
      }
    },
    getAttribute(name) {
      return attributes.get(name) ?? null;
    },
    removeAttribute(name) {
      attributes.delete(name);
    },
    append(...nodes) {
      for (const node of nodes) {
        if (node?.isFragment) el.children.push(...node.children);
        else el.children.push(node);
      }
    },
    replaceChildren(...nodes) {
      el.children = [];
      el.append(...nodes);
    },
    addEventListener(type, fn) {
      if (!listeners.has(type)) listeners.set(type, []);
      listeners.get(type).push(fn);
    },
    fire(type, event = {}) {
      for (const fn of listeners.get(type) ?? []) {
        fn({ preventDefault() {}, stopPropagation() {}, target: el, ...event });
      }
    },
    contains(target) {
      if (target === el) return true;
      return el.children.some((child) => typeof child === "object" && child?.contains?.(target));
    },
  };
  return el;
}

function createAppHarness(query, { initialHash = "", wasm = false } = {}) {
  const elements = new Map();
  const storage = new Map();
  const copied = [];
  const runCalls = [];

  const getElement = (id) => {
    if (!elements.has(id)) elements.set(id, createFakeElement("div"));
    return elements.get(id);
  };

  const memory = new WebAssembly.Memory({ initial: 1 });
  const encoder = new TextEncoder();
  const decoder = new TextDecoder();
  let nextPtr = 1024;
  let resultPtr = 2048;
  let resultLen = 0;

  const writeResult = (payload) => {
    const bytes = encoder.encode(JSON.stringify(payload));
    resultPtr = 2048;
    resultLen = bytes.length;
    new Uint8Array(memory.buffer, resultPtr, resultLen).set(bytes);
    return resultLen;
  };

  const exports = {
    memory,
    ferro_alloc(len) {
      const ptr = nextPtr;
      nextPtr += len;
      return ptr;
    },
    ferro_dealloc() {},
    ferro_result_ptr: () => resultPtr,
    ferro_result_len: () => resultLen,
    ferro_validate: () => writeResult({ ok: true, diagnostics: [] }),
    ferro_format: () => writeResult({ ok: true, changed: false, formatted: "" }),
    ferro_run(srcPtr, srcLen, inPtr, inLen) {
      const source = decoder.decode(new Uint8Array(memory.buffer, srcPtr, srcLen));
      const stdin = decoder.decode(new Uint8Array(memory.buffer, inPtr, inLen));
      runCalls.push({ source, stdin });
      const stdout = source.includes("Ada") ? "Olá, Ada!\n" : "ok\n";
      return writeResult({ ok: true, stdout, diagnostics: [] });
    },
  };

  const previous = {
    document: Object.getOwnPropertyDescriptor(globalThis, "document"),
    localStorage: Object.getOwnPropertyDescriptor(globalThis, "localStorage"),
    navigator: Object.getOwnPropertyDescriptor(globalThis, "navigator"),
    window: Object.getOwnPropertyDescriptor(globalThis, "window"),
    location: Object.getOwnPropertyDescriptor(globalThis, "location"),
    fetch: Object.getOwnPropertyDescriptor(globalThis, "fetch"),
    instantiate: Object.getOwnPropertyDescriptor(WebAssembly, "instantiate"),
  };

  const locationFake = {
    href: `https://ferro-studio.example/playground/${initialHash}`,
    hash: initialHash,
  };

  globalThis.document = {
    documentElement: createFakeElement("html"),
    body: createFakeElement("body"),
    activeElement: null,
    getElementById: getElement,
    addEventListener() {},
    createElement: (tag) => createFakeElement(tag),
    createTextNode: (text) => ({ tagName: "#TEXT", textContent: text }),
    createDocumentFragment: () => {
      const fragment = createFakeElement("#fragment");
      fragment.isFragment = true;
      return fragment;
    },
  };
  globalThis.localStorage = {
    getItem: (key) => storage.get(key) ?? null,
    setItem: (key, value) => storage.set(key, String(value)),
  };
  Object.defineProperty(globalThis, "navigator", {
    value: {
      clipboard: {
        writeText: async (text) => {
          copied.push(text);
        },
      },
    },
    configurable: true,
  });
  Object.defineProperty(globalThis, "location", {
    value: locationFake,
    configurable: true,
  });
  globalThis.window = { location: locationFake };
  globalThis.fetch = wasm
    ? async () => ({
        ok: true,
        clone() {
          throw new Error("stream indisponível no teste");
        },
        async arrayBuffer() {
          return new ArrayBuffer(8);
        },
      })
    : async () => ({ ok: false, status: 404 });
  Object.defineProperty(WebAssembly, "instantiate", {
    value: async () => ({ instance: { exports } }),
    configurable: true,
    writable: true,
  });

  return {
    get: getElement,
    storage,
    location: locationFake,
    copied,
    runCalls,
    findByDataset(root, key, value) {
      const visit = (node) => {
        if (!node || typeof node !== "object") return null;
        if (node.dataset?.[key] === value) return node;
        for (const child of node.children ?? []) {
          const hit = visit(child);
          if (hit) return hit;
        }
        return null;
      };
      return visit(root);
    },
    async load() {
      await import(`../../web-playground/app.mjs?${query}`);
      await new Promise((resolve) => setTimeout(resolve, 0));
    },
    restore() {
      for (const [key, descriptor] of Object.entries(previous)) {
        const target = key === "instantiate" ? WebAssembly : globalThis;
        if (descriptor) Object.defineProperty(target, key, descriptor);
        else delete target[key];
      }
    },
  };
}

test("encodeSharedCode e decodeSharedCode preservam UTF-8, acentos e emojis em base64url", () => {
  const source = 'funcao inicio() {\n    escreval("Olá, Ferro! Ação, coração, 🚀");\n}\n';
  const encoded = encodeSharedCode(source);

  assert.match(encoded, /^[A-Za-z0-9\-_]+$/);
  assert.doesNotMatch(encoded, /[+/=]/);
  assert.equal(decodeSharedCode(encoded), source);
  assert.equal(decodeSharedCode(`#code=${encoded}`), source);
  assert.equal(decodeSharedCode(`#tema=escuro&code=${encoded}&v=1`), source);
});

test("decodeSharedCode rejeita hashes inválidos, base64url corrompido e UTF-8 inválido", () => {
  for (const invalid of [null, undefined, 42, "", "   ", "#", "#outro=123", "#code=", "#code=abc!@#", "abc!@#"]) {
    assert.equal(decodeSharedCode(invalid), null);
  }
  // 0xff 0xfe em base64url: __4
  assert.equal(decodeSharedCode("#code=__4"), null);
});

test("encodeSharedCode e decodeSharedCode aplicam o limite de tamanho UTF-8", () => {
  assert.throws(() => encodeSharedCode(123), TypeError);

  const overAscii = "a".repeat(MAX_SHARED_CODE_BYTES + 1);
  assert.throws(() => encodeSharedCode(overAscii), /muito grande/i);

  // Caractere multibyte ("é" = 2 bytes em UTF-8): menos caracteres que o limite, mas acima em bytes.
  const overUtf8 = "é".repeat(Math.floor(MAX_SHARED_CODE_BYTES / 2) + 1);
  assert.ok(overUtf8.length < MAX_SHARED_CODE_BYTES);
  assert.throws(() => encodeSharedCode(overUtf8), /muito grande/i);

  const oversizedBinary = "a".repeat(MAX_SHARED_CODE_BYTES + 1);
  const oversizedToken = Buffer.from(oversizedBinary, "utf8").toString("base64url");
  assert.equal(decodeSharedCode(`#code=${oversizedToken}`), null);
});

test("createPlaygroundRuntime valida exports obrigatórios e sanitiza orçamento de execução", () => {
  assert.throws(() => createPlaygroundRuntime({}), /memory/i);

  const memory = new WebAssembly.Memory({ initial: 1 });
  const incomplete = { memory, ferro_alloc: () => 0 };
  assert.throws(() => createPlaygroundRuntime(incomplete), /ferro_dealloc/);

  const encoder = new TextEncoder();
  const decoder = new TextDecoder();
  let nextPtr = 1024;
  const resultPtr = 2048;
  let resultLen = 0;
  let lastBudget = null;

  const writeResult = (payload) => {
    const bytes = encoder.encode(JSON.stringify(payload));
    resultLen = bytes.length;
    new Uint8Array(memory.buffer, resultPtr, resultLen).set(bytes);
    return resultLen;
  };

  const runtime = createPlaygroundRuntime({
    memory,
    ferro_alloc(len) {
      const ptr = nextPtr;
      nextPtr += len;
      return ptr;
    },
    ferro_dealloc() {},
    ferro_result_ptr: () => resultPtr,
    ferro_result_len: () => resultLen,
    ferro_validate: () => writeResult({ ok: true, diagnostics: [] }),
    ferro_format: () => writeResult({ ok: true, changed: false, formatted: "" }),
    ferro_run(srcPtr, srcLen, inPtr, inLen, maxSteps, maxStringBytes, maxOutputBytes) {
      lastBudget = { maxSteps, maxStringBytes, maxOutputBytes };
      const source = decoder.decode(new Uint8Array(memory.buffer, srcPtr, srcLen));
      const input = decoder.decode(new Uint8Array(memory.buffer, inPtr, inLen));
      return writeResult({ ok: true, stdout: `${source}:${input}`, diagnostics: [] });
    },
  });

  assert.equal(runtime.screens, null);
  assert.equal(runtime.exportRust("funcao inicio() {}").ok, false);
  const runResult = runtime.run("abc", "xyz", {
    maxSteps: 1200.9,
    maxStringBytes: -5,
    maxOutputBytes: Number.NaN,
  });
  assert.equal(runResult.stdout, "abc:xyz");
  assert.deepEqual(lastBudget, { maxSteps: 1200, maxStringBytes: 0, maxOutputBytes: 0 });
});

test("loadPlaygroundRuntime trata erro HTTP e usa fallback arrayBuffer quando streaming falha", async () => {
  await assert.rejects(() => loadPlaygroundRuntime(Promise.resolve({ ok: false, status: 503 })), /HTTP 503/);

  const memory = new WebAssembly.Memory({ initial: 1 });
  const prevInstantiate = WebAssembly.instantiate;
  const prevStreaming = WebAssembly.instantiateStreaming;
  WebAssembly.instantiateStreaming = async () => {
    throw new Error("MIME inválido");
  };
  WebAssembly.instantiate = async () => ({
    instance: {
      exports: {
        memory,
        ferro_alloc: () => 0,
        ferro_dealloc: () => {},
        ferro_result_ptr: () => 0,
        ferro_result_len: () => 0,
        ferro_validate: () => 0,
        ferro_format: () => 0,
        ferro_run: () => 0,
      },
    },
  });

  try {
    const runtime = await loadPlaygroundRuntime(
      Promise.resolve({
        ok: true,
        clone() {
          return this;
        },
        async arrayBuffer() {
          return new ArrayBuffer(8);
        },
      }),
    );
    assert.equal(typeof runtime.run, "function");
  } finally {
    WebAssembly.instantiate = prevInstantiate;
    WebAssembly.instantiateStreaming = prevStreaming;
  }
});

test("botão Compartilhar atualiza location.hash, copia URL e exibe feedback na barra de status", async () => {
  const h = createAppHarness("share-button-contract");
  try {
    await h.load();
    const sharedSource = 'funcao inicio() {\n    escreval("Olá, mundo!");\n}\n';
    h.get("pg-editor").value = sharedSource;
    h.get("pg-share").fire("click");
    await new Promise((resolve) => setTimeout(resolve, 0));

    const expectedHash = `#code=${encodeSharedCode(sharedSource)}`;
    assert.equal(h.location.hash, expectedHash);
    assert.equal(h.copied.length, 1);
    assert.equal(h.copied[0], `https://ferro-studio.example/playground/${expectedHash}`);
    assert.equal(h.get("pg-status").dataset.tone, "ok");
    assert.match(h.get("pg-status-text").textContent, /copiado/i);
  } finally {
    h.restore();
  }
});

test("carregar a página com #code=... restaura o código compartilhado e executa na VM", async () => {
  const sharedSource = 'funcao inicio() {\n    escreval("Compartilhado com acentuação: éã!");\n}\n';
  const h = createAppHarness("restore-hash-contract", {
    initialHash: `#code=${encodeSharedCode(sharedSource)}`,
    wasm: true,
  });
  try {
    await h.load();
    assert.equal(h.get("pg-active-file").textContent, "compartilhado.fer");
    assert.equal(h.get("pg-editor").value, sharedSource);
    assert.equal(
      h.runCalls.some((call) => call.source === sharedSource),
      true,
    );
  } finally {
    h.restore();
  }
});

test("hash #code inválido na carga informa erro e abre o exemplo padrão", async () => {
  const h = createAppHarness("invalid-hash-contract", {
    initialHash: "#code=!!!invalido!!!",
    wasm: false,
  });
  try {
    await h.load();
    assert.equal(h.get("pg-active-file").textContent, PLAYGROUND_EXAMPLES[0].file);
    assert.equal(h.get("pg-editor").value, PLAYGROUND_EXAMPLES[0].source);
  } finally {
    h.restore();
  }
});

test("CTA da IDE Desktop está presente na barra superior, na barra de ações e na celebração das lições", async () => {
  const html = readFileSync(new URL("../../web-playground/index.html", import.meta.url), "utf8");
  assert.match(
    html,
    /<a[^>]*id="pg-desktop-cta"[^>]*href="https:\/\/github\.com\/wendelmax\/ferro-studio\/releases\/latest"[^>]*>Baixar IDE Desktop<\/a>/,
  );
  assert.match(html, /<button id="pg-share"[^>]*>[\s\S]*Compartilhar<\/button>/);
  assert.match(
    html,
    /<a[^>]*id="pg-lesson-desktop-cta"[^>]*href="https:\/\/github\.com\/wendelmax\/ferro-studio\/releases\/latest"[^>]*>Baixar IDE Desktop<\/a>/,
  );

  const h = createAppHarness("lesson-celebration-cta", { wasm: true });
  try {
    await h.load();
    h.findByDataset(h.get("pg-lesson-list"), "lessonId", "variaveis").fire("click");
    h.get("pg-editor").value = LESSON_SOLUTIONS.variaveis;
    h.get("pg-lesson-check").fire("click");

    assert.equal(h.get("pg-lesson-celebration").hidden, false);
    const celebrationText = h.get("pg-lesson-celebration-text").textContent;
    for (const feature of ["Depurador", "Designer Visual", "Jogos 2D", "Gerar Executável"]) {
      assert.match(celebrationText, new RegExp(feature));
    }
  } finally {
    h.restore();
  }
});

test("painel de Referência restaura estado aberto persistido em localStorage", async () => {
  const h = createAppHarness("reference-persisted-open");
  try {
    h.storage.set("pg-reference-open", "true");
    await h.load();
    assert.equal(h.get("pg-reference-drawer").hidden, false);
    assert.equal(h.get("pg-reference-toggle").getAttribute("aria-expanded"), "true");
    assert.equal(globalThis.document.documentElement.dataset.referenceOpen, "true");
  } finally {
    h.restore();
  }
});

test("shared screen links carry design and code together", async () => {
  const { encodeSharedScreen, decodeSharedScreen, decodeSharedCode } = await import(
    "../../web-playground/playground-core.mjs"
  );
  const token = encodeSharedScreen({ name: "Conta", design: '<Janela Nome="Conta" />', code: "registro Estado {}" });
  assert.deepEqual(decodeSharedScreen(`#tela=${token}`), {
    name: "Conta",
    design: '<Janela Nome="Conta" />',
    code: "registro Estado {}",
  });
  assert.equal(decodeSharedCode(`#tela=${token}`), null, "#tela= não é lido como código solto");
  assert.equal(decodeSharedScreen("#tela=@@@"), null);
  const badName = encodeSharedScreen({ name: "../x", design: "", code: "" });
  assert.equal(decodeSharedScreen(`#tela=${badName}`), null);
});
