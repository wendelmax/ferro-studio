// Botão "Baixar IDE Desktop": descobre o sistema e a arquitetura do visitante
// e aponta o link direto para o instalador certo do último release. Se algo
// falhar (sem rede, limite da API, celular), o link continua na página de
// releases, como antes.

export const RELEASES_PAGE = "https://github.com/wendelmax/ferro-studio/releases/latest";
export const LATEST_RELEASE_API = "https://api.github.com/repos/wendelmax/ferro-studio/releases/latest";
const CACHE_KEY = "pg-desktop-download";
const CACHE_TTL_MS = 60 * 60 * 1000;

/**
 * Instalador de cada plataforma, pelo fim do nome do arquivo (o nome traz a
 * versão, então o link fixo `releases/latest/download/…` não serve). No Linux
 * vai o AppImage, que roda em qualquer distribuição.
 */
const INSTALLERS = {
  "windows-x64": { pattern: /_x64-setup\.exe$/, label: "Windows" },
  "windows-arm64": { pattern: /_arm64-setup\.exe$/, label: "Windows (ARM)" },
  "macos-x64": { pattern: /_x64\.dmg$/, label: "macOS (Intel)" },
  "macos-arm64": { pattern: /_aarch64\.dmg$/, label: "macOS (Apple Silicon)" },
  "linux-x64": { pattern: /_amd64\.AppImage$/, label: "Linux" },
  "linux-arm64": { pattern: /_aarch64\.AppImage$/, label: "Linux (ARM)" },
};

function osFrom(platform, userAgent) {
  const text = `${platform} ${userAgent}`;
  if (/android|iphone|ipad|ipod|cros|chrome os/i.test(text)) return null;
  if (/win/i.test(platform) || /windows/i.test(userAgent)) return "windows";
  if (/mac/i.test(platform) || /mac os x|macintosh/i.test(userAgent)) return "macos";
  if (/linux/i.test(text)) return "linux";
  return null;
}

/**
 * Sistema e arquitetura do navegador. `architecture` vem das client hints
 * (`"arm"` ou `"x86"`), quando o navegador as dá; sem elas, ARM só é
 * reconhecido no Linux pelo user agent. No Mac sem a dica, fica o Intel, que
 * também roda no Apple Silicon pelo Rosetta; o contrário não roda.
 */
export function detectPlatform({ platform = "", userAgent = "", architecture = "" } = {}) {
  const os = osFrom(platform, userAgent);
  if (!os) return null;
  let arm = architecture === "arm";
  if (!architecture && os === "linux") arm = /aarch64|arm64|armv8/i.test(userAgent);
  return `${os}-${arm ? "arm64" : "x64"}`;
}

/** O instalador da plataforma entre os arquivos do release, ou `null`. */
export function pickInstaller(assets, platformKey) {
  const installer = INSTALLERS[platformKey];
  if (!installer || !Array.isArray(assets)) return null;
  const asset = assets.find((item) => installer.pattern.test(item?.name ?? ""));
  if (!asset?.browser_download_url) return null;
  return { url: asset.browser_download_url, name: asset.name, label: installer.label };
}

async function browserPlatform(nav) {
  const hints = nav?.userAgentData;
  let architecture = "";
  if (typeof hints?.getHighEntropyValues === "function") {
    try {
      architecture = (await hints.getHighEntropyValues(["architecture"])).architecture ?? "";
    } catch {
      architecture = "";
    }
  }
  return detectPlatform({
    platform: hints?.platform ?? nav?.platform ?? "",
    userAgent: nav?.userAgent ?? "",
    architecture,
  });
}

async function latestAssets(fetchFn, storage, now) {
  try {
    const cached = JSON.parse(storage?.getItem(CACHE_KEY) ?? "null");
    if (cached && now - cached.at < CACHE_TTL_MS && Array.isArray(cached.assets)) return cached.assets;
  } catch {
    // Cache corrompido: busca de novo.
  }
  const response = await fetchFn(LATEST_RELEASE_API, { headers: { Accept: "application/vnd.github+json" } });
  if (!response.ok) return null;
  const release = await response.json();
  const assets = (release.assets ?? []).map(({ name, browser_download_url }) => ({ name, browser_download_url }));
  try {
    storage?.setItem(CACHE_KEY, JSON.stringify({ at: now, assets }));
  } catch {
    // Sem sessionStorage: só não guarda.
  }
  return assets;
}

/**
 * Aponta os links para o instalador do visitante. `links` são os `<a>` do
 * botão; o texto muda para "Baixar para <sistema>" e o `title` mostra o
 * arquivo. Devolve o instalador escolhido, ou `null` se os links ficaram como
 * estavam.
 */
export async function pointToInstaller(
  links,
  {
    nav = globalThis.navigator,
    fetchFn = globalThis.fetch,
    storage = globalThis.sessionStorage,
    now = Date.now(),
  } = {},
) {
  try {
    const platform = await browserPlatform(nav);
    if (!platform || typeof fetchFn !== "function") return null;
    const installer = pickInstaller(await latestAssets(fetchFn, storage, now), platform);
    if (!installer) return null;
    for (const link of links) {
      if (!link) continue;
      link.setAttribute("href", installer.url);
      link.removeAttribute?.("target");
      link.setAttribute("title", `${installer.name}. Outros sistemas: ${RELEASES_PAGE}`);
      link.textContent = `Baixar para ${installer.label}`;
    }
    return installer;
  } catch {
    return null;
  }
}
