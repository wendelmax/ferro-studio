import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { ideSource } from "./support/ide-source.mjs";

test("IDE does not expose Rust, Cargo or Macroquad export actions", () => {
  const html = readFileSync(new URL("../index.html", import.meta.url), "utf8");
  const main = ideSource();
  const explorer = readFileSync(new URL("../src/workspace/explorer.ts", import.meta.url), "utf8");
  const build = readFileSync(new URL("../src/run/build-action.ts", import.meta.url), "utf8");
  const palette = readFileSync(
    new URL("../src/commands/command-palette.ts", import.meta.url),
    "utf8",
  );

  assert.doesNotMatch(html, /exportar para Rust/i);
  assert.doesNotMatch(
    main,
    /exportWorkspacePrograma|exportActive|Exportar jogo para Rust \(Macroquad\)/,
  );
  assert.doesNotMatch(explorer, /Exportar programa como workspace Cargo/);
  assert.doesNotMatch(build, /Exportar para Rust \(Cargo\)/);
  assert.doesNotMatch(
    palette,
    /Exportar para Rust \(Cargo\)|Exportar jogo para Rust \(Macroquad\)/,
  );
});
