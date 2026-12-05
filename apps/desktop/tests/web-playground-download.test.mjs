import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import {
  detectPlatform,
  LATEST_RELEASE_API,
  pickInstaller,
  pointToInstaller,
  RELEASES_PAGE,
} from "../../web-playground/desktop-download.mjs";

// Nomes reais dos arquivos do release v0.9.5.
const ASSETS = [
  "ferro-studio-0.9.5-1-aarch64.pkg.tar.zst",
  "ferro-studio-0.9.5-1-x86_64.pkg.tar.zst",
  "Ferro.Studio-0.9.5-1.aarch64.rpm",
  "Ferro.Studio-0.9.5-1.x86_64.rpm",
  "Ferro.Studio_0.9.5_aarch64.AppImage",
  "Ferro.Studio_0.9.5_aarch64.dmg",
  "Ferro.Studio_0.9.5_amd64.AppImage",
  "Ferro.Studio_0.9.5_amd64.deb",
  "Ferro.Studio_0.9.5_arm64-setup.exe",
  "Ferro.Studio_0.9.5_arm64.deb",
  "Ferro.Studio_0.9.5_x64-setup.exe",
  "Ferro.Studio_0.9.5_x64.dmg",
  "Ferro.Studio_0.9.5_x64_pt-BR.msi",
  "Ferro.Studio_aarch64.app.tar.gz",
  "Ferro.Studio_x64.app.tar.gz",
].map((name) => ({ name, browser_download_url: `https://example.test/download/${name}` }));

const WINDOWS_UA = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 Chrome/130 Safari/537.36";
const MAC_UA = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 Version/18 Safari/605.1.15";
const LINUX_UA = "Mozilla/5.0 (X11; Linux x86_64; rv:133.0) Gecko/20100101 Firefox/133.0";

test("detecta sistema e arquitetura pelo navegador", () => {
  assert.equal(detectPlatform({ userAgent: WINDOWS_UA }), "windows-x64");
  assert.equal(detectPlatform({ platform: "Windows", userAgent: WINDOWS_UA, architecture: "arm" }), "windows-arm64");
  // Safari no Mac diz "Intel" mesmo no Apple Silicon: sem a dica, vai o Intel, que roda nos dois.
  assert.equal(detectPlatform({ platform: "MacIntel", userAgent: MAC_UA }), "macos-x64");
  assert.equal(detectPlatform({ platform: "macOS", userAgent: MAC_UA, architecture: "arm" }), "macos-arm64");
  assert.equal(detectPlatform({ platform: "Linux x86_64", userAgent: LINUX_UA }), "linux-x64");
  assert.equal(
    detectPlatform({ userAgent: "Mozilla/5.0 (X11; Linux aarch64; rv:133.0) Firefox/133.0" }),
    "linux-arm64",
  );
  // Celulares e Chromebooks não têm instalador: o link fica na página de releases.
  assert.equal(detectPlatform({ userAgent: "Mozilla/5.0 (Linux; Android 14; Pixel 8) Chrome/130 Mobile" }), null);
  assert.equal(detectPlatform({ userAgent: "Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X)" }), null);
  assert.equal(detectPlatform({ userAgent: "Mozilla/5.0 (X11; CrOS x86_64 15000.0.0) Chrome/130" }), null);
});

test("escolhe o instalador certo entre os arquivos do release", () => {
  const expected = {
    "windows-x64": "Ferro.Studio_0.9.5_x64-setup.exe",
    "windows-arm64": "Ferro.Studio_0.9.5_arm64-setup.exe",
    "macos-x64": "Ferro.Studio_0.9.5_x64.dmg",
    "macos-arm64": "Ferro.Studio_0.9.5_aarch64.dmg",
    "linux-x64": "Ferro.Studio_0.9.5_amd64.AppImage",
    "linux-arm64": "Ferro.Studio_0.9.5_aarch64.AppImage",
  };
  for (const [platform, name] of Object.entries(expected)) {
    assert.equal(pickInstaller(ASSETS, platform)?.name, name, platform);
  }
  assert.equal(pickInstaller(ASSETS, null), null);
  assert.equal(pickInstaller([], "windows-x64"), null);
});

function fakeLink() {
  const attributes = new Map([
    ["href", RELEASES_PAGE],
    ["target", "_blank"],
  ]);
  return {
    textContent: "Baixar IDE Desktop",
    attributes,
    setAttribute: (name, value) => attributes.set(name, value),
    removeAttribute: (name) => attributes.delete(name),
  };
}

function memoryStorage() {
  const data = new Map();
  return { getItem: (key) => data.get(key) ?? null, setItem: (key, value) => data.set(key, String(value)) };
}

test("o botão aponta para o instalador do sistema e guarda o release na sessão", async () => {
  const calls = [];
  const fetchFn = async (url) => {
    calls.push(url);
    return { ok: true, json: async () => ({ assets: ASSETS }) };
  };
  const storage = memoryStorage();
  const nav = { userAgent: WINDOWS_UA };
  const links = [fakeLink(), fakeLink(), null];
  const installer = await pointToInstaller(links, { nav, fetchFn, storage, now: 1000 });
  assert.equal(installer.name, "Ferro.Studio_0.9.5_x64-setup.exe");
  for (const link of links.slice(0, 2)) {
    assert.equal(link.attributes.get("href"), "https://example.test/download/Ferro.Studio_0.9.5_x64-setup.exe");
    assert.equal(link.attributes.has("target"), false, "baixar não abre aba nova");
    assert.equal(link.textContent, "Baixar para Windows");
    assert.match(link.attributes.get("title"), /x64-setup\.exe.*Outros sistemas/);
  }
  assert.deepEqual(calls, [LATEST_RELEASE_API]);

  // Na mesma sessão, a API não é chamada de novo.
  await pointToInstaller([fakeLink()], { nav, fetchFn, storage, now: 2000 });
  assert.equal(calls.length, 1);
});

test("sem rede, limite da API ou sistema conhecido, o link fica na página de releases", async () => {
  const cases = [
    { nav: { userAgent: WINDOWS_UA }, fetchFn: async () => ({ ok: false, status: 403 }) },
    {
      nav: { userAgent: WINDOWS_UA },
      fetchFn: async () => {
        throw new Error("offline");
      },
    },
    {
      nav: { userAgent: "Mozilla/5.0 (Linux; Android 14) Mobile" },
      fetchFn: async () => ({ ok: true, json: async () => ({ assets: ASSETS }) }),
    },
    { nav: { userAgent: WINDOWS_UA }, fetchFn: async () => ({ ok: true, json: async () => ({ assets: [] }) }) },
  ];
  for (const options of cases) {
    const link = fakeLink();
    assert.equal(await pointToInstaller([link], { ...options, storage: memoryStorage(), now: 0 }), null);
    assert.equal(link.attributes.get("href"), RELEASES_PAGE);
    assert.equal(link.textContent, "Baixar IDE Desktop");
  }
});

test("o playground liga os três botões de baixar e o build publica o módulo", () => {
  const app = readFileSync(new URL("../../web-playground/app.mjs", import.meta.url), "utf8");
  assert.match(app, /pointToInstaller\(\[\s*byId\("pg-desktop-cta"\),\s*byId\("pg-lesson-desktop-cta"\)/);
  assert.match(app, /data-action="download-ide"/);
  const build = readFileSync(new URL("../../../scripts/build-web-playground.sh", import.meta.url), "utf8");
  assert.match(build, /apps\/web-playground\/desktop-download\.mjs/);
});
