// Paridade de jogos: o mesmo cenário de desenho roda na VM (ferro executar,
// com a janela de jogo do executor) e no jogo exportado para Rust com
// Macroquad. Com a cena na tela, a janela de cada um é fotografada (import,
// do ImageMagick) e os pixels são comparados célula por célula, com
// tolerância para o antisserrilhado. Depois, a mesma tecla e o mesmo clique
// (xdotool) conferem a entrada nos dois.
//
// Uso (Linux com X11, ou dentro de xvfb-run):
//   FERRO=target/release/ferro node scripts/paridade-jogos.mjs [pasta de trabalho]
// CARGO_TARGET_DIR vale para a compilação do jogo exportado.
// PARIDADE_ENTRADA=0 só compara os pixels (num desktop Wayland o XTEST não
// chega às janelas do XWayland; rode então sem WAYLAND_DISPLAY).

import assert from "node:assert/strict";
import { execFileSync, spawn } from "node:child_process";
import { copyFileSync, cpSync, mkdirSync, mkdtempSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { setTimeout as delay } from "node:timers/promises";
import { fileURLToPath } from "node:url";

const repo = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const ferro = resolve(process.env.FERRO ?? join(repo, "target/release/ferro"));
const work = resolve(process.argv[2] ?? mkdtempSync(join(tmpdir(), "paridade-jogos-")));
const scenario = join(repo, "crates/ferro-rust/tests/paridade_jogos");
const sprite = join(repo, "crates/ferro-projeto/assets/biblioteca/sprites/nave_azul.png");
const WITH_INPUT = process.env.PARIDADE_ENTRADA !== "0";
const TITLE = "Paridade Ferro";
const WIDTH = 320;
const HEIGHT = 192;

/** As células do cenário (64×64), na ordem de Jogo/cena.fer. */
const CELLS = [
  ["retângulo", 0, 0],
  ["retângulo arredondado", 64, 0],
  ["elipse preenchida", 128, 0],
  ["elipse vazada", 192, 0],
  ["linhas", 256, 0],
  ["polígono", 0, 64],
  ["gradiente", 64, 64],
  ["rotação", 128, 64],
  ["opacidade", 192, 64],
  ["texto", 256, 64],
  ["texto negrito", 0, 128],
  ["imagem", 64, 128],
  ["porção de imagem", 128, 128],
  ["imagem transformada", 192, 128],
  ["imagem com opacidade", 256, 128],
].map(([name, x, y]) => ({ name, x, y, w: 64, h: 64 }));

/** Diferença por canal acima disso conta como cor diferente. */
const CHANNEL_TOLERANCE = 48;
/** Fração de pixels sem par (nem a 1 pixel de distância) que uma célula aceita. */
const CELL_TOLERANCE = 0.02;

/** O programa do cenário (jogo de partida) e o sprite na raiz dele. */
function prepare(dir, withScenario = true) {
  if (withScenario) cpSync(scenario, dir, { recursive: true });
  mkdirSync(join(dir, "recursos/sprites"), { recursive: true });
  copyFileSync(sprite, join(dir, "recursos/sprites/nave_azul.png"));
}

function xdotool(...args) {
  return execFileSync("xdotool", args, { encoding: "utf8" }).trim();
}

/** A janela como PPM (P6), sem a borda: só a área do jogo. */
function photograph(window) {
  const ppm = execFileSync("import", ["-window", window, "-depth", "8", "ppm:-"], { maxBuffer: 64 << 20 });
  const header = ppm.toString("latin1", 0, 64).match(/^P6\s+(\d+)\s+(\d+)\s+255\s/);
  assert.ok(header, "a foto da janela não é um PPM");
  const [width, height] = [Number(header[1]), Number(header[2])];
  assert.ok(width >= WIDTH && height >= HEIGHT, `janela menor que o jogo: ${width}×${height}`);
  const data = ppm.subarray(header[0].length);
  const pixels = Array.from({ length: HEIGHT }, (_, y) => data.subarray(y * width * 3, y * width * 3 + WIDTH * 3));
  return { pixels };
}

/** Roda um lado: fotografa a cena e manda a tecla L e um clique esquerdo. */
async function run(label, command, args, cwd) {
  const child = spawn(command, args, { cwd, stdio: ["ignore", "pipe", "pipe"] });
  let stdout = "";
  let stderr = "";
  child.stdout.setEncoding("utf8");
  child.stderr.setEncoding("utf8");
  child.stderr.on("data", (chunk) => {
    stderr += chunk;
  });
  const exited = new Promise((done) => child.on("exit", (code) => done(code)));
  const ready = new Promise((done) => {
    child.stdout.on("data", (chunk) => {
      stdout += chunk;
      if (stdout.includes("PRONTO\n")) done("pronto");
    });
  });
  const first = await Promise.race([ready, exited, delay(120_000).then(() => "tempo")]);
  if (first !== "pronto") {
    child.kill("SIGKILL");
    throw new Error(`${label}: a cena não chegou à janela (${first}).\n${stdout.slice(-300)}\n${stderr}`);
  }
  const window = xdotool("search", "--sync", "--onlyvisible", "--name", TITLE).split("\n")[0];
  // Alguns quadros para a cena chegar à tela.
  await delay(1500);
  const frame = photograph(window);
  if (!WITH_INPUT) {
    child.kill("SIGKILL");
    await exited;
    return { ...frame, key: NaN, button: NaN };
  }
  // Pelo XTEST (sem --window): eventos reais na janela em foco, que o
  // Macroquad não ignora como faz com os sintéticos.
  // `windowactivate` depende de um gerenciador EWMH, que o Xvfb não inicia.
  // O Macroquad aceita foco direto pelo XTEST usado aqui.
  xdotool("windowfocus", "--sync", window);
  xdotool("mousemove", "--window", window, String(WIDTH / 2), String(HEIGHT / 2));
  await delay(500);
  xdotool("key", "l");
  await delay(500);
  xdotool("click", "1");
  const code = await Promise.race([exited, delay(30_000).then(() => "tempo")]);
  if (code === "tempo") {
    child.kill("SIGKILL");
    throw new Error(`${label}: a entrada não chegou ao jogo.\n${stdout.slice(-300)}\n${stderr}`);
  }
  assert.equal(code, 0, `${label} terminou com ${code}:\n${stderr}`);
  return {
    ...frame,
    key: Number(stdout.match(/^TECLA (-?\d+)$/m)?.[1]),
    button: Number(stdout.match(/^BOTAO (-?\d+)$/m)?.[1]),
  };
}

function close(a, ax, ay, b, bx, by) {
  for (let channel = 0; channel < 3; channel++) {
    if (Math.abs(a.pixels[ay][ax * 3 + channel] - b.pixels[by][bx * 3 + channel]) > CHANNEL_TOLERANCE) return false;
  }
  return true;
}

/** O pixel de `a` aparece em `b` no mesmo lugar ou a 1 pixel dele: tolera o
 * antisserrilhado e o arredondamento das bordas, não uma cor ou posição errada. */
function matches(a, b, x, y, cell) {
  for (let dy = -1; dy <= 1; dy++) {
    for (let dx = -1; dx <= 1; dx++) {
      const bx = x + dx;
      const by = y + dy;
      if (bx < cell.x || by < cell.y || bx >= cell.x + cell.w || by >= cell.y + cell.h) continue;
      if (close(a, x, y, b, bx, by)) return true;
    }
  }
  return false;
}

function compare(vm, rust) {
  const failures = [];
  for (const cell of CELLS) {
    let different = 0;
    for (let y = cell.y; y < cell.y + cell.h; y++) {
      for (let x = cell.x; x < cell.x + cell.w; x++) {
        if (!matches(vm, rust, x, y, cell) || !matches(rust, vm, x, y, cell)) different++;
      }
    }
    const share = different / (cell.w * cell.h);
    const line = `${cell.name.padEnd(24)} ${(share * 100).toFixed(1).padStart(5)}% diferentes`;
    console.log(share > CELL_TOLERANCE ? `✗ ${line}` : `✓ ${line}`);
    if (share > CELL_TOLERANCE) failures.push(cell.name);
  }
  return failures;
}

/** As duas fotos como PPM, para ver a diferença quando falha. */
function save(name, frame) {
  const header = Buffer.from(`P6\n${WIDTH} ${HEIGHT}\n255\n`);
  writeFileSync(join(work, name), Buffer.concat([header, ...frame.pixels]));
}

const vmDir = join(work, "vm");
prepare(vmDir);
console.log("::group::VM (ferro executar)");
const vm = await run("VM", ferro, ["executar", "."], vmDir);
console.log("::endgroup::");

const rustDir = join(work, "rust");
console.log("::group::Rust exportado (Macroquad)");
execFileSync(ferro, ["exportar-cargo", vmDir, rustDir], { stdio: "inherit" });
prepare(rustDir, false);
execFileSync("cargo", ["build", "--release", "--quiet"], { cwd: rustDir, stdio: "inherit" });
const target = process.env.CARGO_TARGET_DIR ? resolve(process.env.CARGO_TARGET_DIR) : join(rustDir, "target");
const rust = await run("Rust", join(target, "release/cena"), [], rustDir);
console.log("::endgroup::");

save("vm.ppm", vm);
save("rust.ppm", rust);
const failures = compare(vm, rust);
if (WITH_INPUT) {
  console.log(`Entrada: VM tecla ${vm.key} botão ${vm.button}; Rust tecla ${rust.key} botão ${rust.button}`);
  assert.equal(vm.key, 76, "a VM não recebeu a tecla L");
  assert.equal(rust.key, vm.key, "o jogo exportado recebeu outra tecla");
  assert.equal(vm.button, 0, "a VM não recebeu o clique esquerdo");
  assert.equal(rust.button, vm.button, "o jogo exportado recebeu outro botão");
}
assert.deepEqual(failures, [], `Desenho diverge entre VM e Rust em: ${failures.join(", ")} (fotos em ${work})`);
console.log(`Paridade de jogos: ${CELLS.length} operações${WITH_INPUT ? " e a entrada" : ""} iguais na VM e no Rust.`);
