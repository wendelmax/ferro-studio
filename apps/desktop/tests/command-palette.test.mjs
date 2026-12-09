import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import {
  createPaletteContext,
  filterCommands,
  isDebugCommandAvailable,
  isPaletteCommandAvailable,
  nextCommandIndex,
} from "../src/commands/command-palette.ts";

const commands = [
  { command: "Abrir arquivo", label: "Ctrl+O" },
  { command: "Salvar", label: "Ctrl+S" },
  { command: "Ajuda da linguagem", label: "F1" },
];

test("builds palette capabilities from the active tab and current execution state", () => {
  const context = createPaletteContext({
    activeTab: { language: "rust", cargoProject: true },
    cargoAvailable: true,
    rustcAvailable: false,
    runActive: true,
    paused: true,
    ferroRunPending: false,
    canRunAsRust: () => false,
  });

  assert.deepEqual(context, {
    language: "rust",
    cargoProject: true,
    cargoAvailable: true,
    canRunAsRust: false,
    runActive: true,
    paused: true,
    ferroRunPending: false,
    screen: false,
    workspaceKind: null,
  });
});

test("empty palette context does not advertise a language or Cargo project", () => {
  assert.deepEqual(
    createPaletteContext({
      activeTab: undefined,
      cargoAvailable: true,
      rustcAvailable: true,
      runActive: false,
      paused: false,
      ferroRunPending: false,
      canRunAsRust: () => true,
    }),
    {
      language: null,
      cargoProject: false,
      cargoAvailable: true,
      canRunAsRust: false,
      runActive: false,
      paused: false,
      ferroRunPending: false,
      screen: false,
      workspaceKind: null,
    },
  );
});

test("searches command names and shortcuts without case or accent sensitivity", () => {
  assert.deepEqual(filterCommands(commands, "ABRIR"), [commands[0]]);
  assert.deepEqual(filterCommands(commands, "ajuda linguagem"), [commands[2]]);
  assert.deepEqual(filterCommands(commands, "ctrl+s"), [commands[1]]);
  assert.deepEqual(filterCommands(commands, "nao existe"), []);
});

test("moves the selected command cyclically with arrow keys", () => {
  assert.equal(nextCommandIndex(3, -1, "ArrowDown"), 0);
  assert.equal(nextCommandIndex(3, -1, "ArrowUp"), 2);
  assert.equal(nextCommandIndex(3, 2, "ArrowDown"), 0);
  assert.equal(nextCommandIndex(3, 0, "ArrowUp"), 2);
  assert.equal(nextCommandIndex(0, -1, "ArrowDown"), -1);
});

test("offers only debug actions supported by the current runtime state", () => {
  assert.equal(isDebugCommandAvailable("Depurar", "ferro-rust", false, false), true);
  assert.equal(isDebugCommandAvailable("Depurar", "ferro-rust", true, false), false);
  assert.equal(isDebugCommandAvailable("Interromper", "ferro-rust", false, false), false);
  assert.equal(isDebugCommandAvailable("Pausar", "ferro-rust", true, false), true);
  assert.equal(isDebugCommandAvailable("Pausar", "ferro-rust", true, true), false);
  assert.equal(isDebugCommandAvailable("Continuar", "ferro-rust", true, false), false);
  assert.equal(isDebugCommandAvailable("Continuar", "ferro-rust", true, true), true);
  assert.equal(isDebugCommandAvailable("Depurar", "rust", false, false), false);
});

test("shows refactoring only for Ferro source files", () => {
  const ferro = {
    language: "ferro-rust",
    cargoProject: false,
    cargoAvailable: false,
    canRunAsRust: false,
    runActive: false,
    paused: false,
    ferroRunPending: false,
  };
  assert.equal(isPaletteCommandAvailable("Refatorar código", ferro), true);
  assert.equal(isPaletteCommandAvailable("Refatorar código", { ...ferro, language: "markup" }), false);
  assert.equal(isPaletteCommandAvailable("Refatorar código", { ...ferro, language: "rust" }), false);
});

test("FERRO palette debugger commands follow VM state while Rust keeps them unavailable", () => {
  const idleFerro = {
    language: "ferro-rust",
    cargoProject: false,
    cargoAvailable: false,
    canRunAsRust: false,
    runActive: false,
    paused: false,
    ferroRunPending: false,
  };
  assert.equal(isPaletteCommandAvailable("Depurar", idleFerro), true);
  assert.equal(isPaletteCommandAvailable("Interromper", idleFerro), false);
  assert.equal(isPaletteCommandAvailable("Pausar", idleFerro), false);

  const runningFerro = { ...idleFerro, runActive: true };
  assert.equal(isPaletteCommandAvailable("Interromper", runningFerro), true);
  assert.equal(isPaletteCommandAvailable("Pausar", runningFerro), true);
  assert.equal(isPaletteCommandAvailable("Continuar", runningFerro), false);

  const pausedFerro = { ...runningFerro, paused: true };
  for (const command of ["Continuar", "Próxima instrução", "Entrar na função", "Sair da função"]) {
    assert.equal(isPaletteCommandAvailable(command, pausedFerro), true, command);
  }

  const runningRust = { ...pausedFerro, language: "rust" };
  for (const command of [
    "Depurar",
    "Interromper",
    "Pausar",
    "Continuar",
    "Próxima instrução",
    "Entrar na função",
    "Sair da função",
  ]) {
    assert.equal(isPaletteCommandAvailable(command, runningRust), false, command);
  }
});

test("palette dialog exposes an accessible search, listbox, and empty state", async () => {
  const { body, byId } = (await import("./support/dom-env.mjs")).createDomEnvironment();
  const { createCommandPaletteDialog } = await import("../src/commands/palette.ts");
  const dialog = createCommandPaletteDialog(body);
  assert.equal(dialog.id, "command-palette");
  assert.equal(dialog.getAttribute("aria-labelledby"), "command-palette-title");
  assert.equal(byId.get("command-search").getAttribute("role"), "combobox");
  assert.equal(byId.get("command-search").getAttribute("aria-controls"), "command-results");
  assert.equal(byId.get("command-results").getAttribute("role"), "listbox");
  assert.equal(byId.get("command-empty").getAttribute("role"), "status");
});

test("command palette shortcut is advertised", () => {
  const main = readFileSync(new URL("../src/main.ts", import.meta.url), "utf8");
  const commandShell = readFileSync(new URL("../src/commands/ide-command-shell.ts", import.meta.url), "utf8");
  const shortcuts = readFileSync(new URL("../src/commands/ide-shortcuts.ts", import.meta.url), "utf8");
  assert.doesNotMatch(main, /createIdeShortcuts\(/);
  assert.match(commandShell, /createIdeShortcuts\(/);
  assert.match(commandShell, /mountKeyboardShortcutDispatch\(/);
  assert.match(commandShell, /renderShortcutList\(/);
  assert.match(shortcuts, /label: "Ctrl\+Shift\+P",\s+command: "Paleta de comandos"/i);
});

test("palette hides tab commands without a tab and Rust-unsupported commands in Rust files", () => {
  const idle = {
    language: "ferro-rust",
    cargoProject: false,
    cargoAvailable: false,
    canRunAsRust: false,
    runActive: false,
    paused: false,
    ferroRunPending: false,
  };
  assert.equal(isPaletteCommandAvailable("Paleta de comandos", idle), false);
  assert.equal(isPaletteCommandAvailable("Salvar", idle), true);
  assert.equal(isPaletteCommandAvailable("Salvar", { ...idle, language: null }), false);
  assert.equal(isPaletteCommandAvailable("Tela inicial", { ...idle, language: null }), true);
  assert.equal(isPaletteCommandAvailable("Abrir exemplos", { ...idle, language: null }), false);
  assert.equal(isPaletteCommandAvailable("Abrir exemplos", idle), true);
  assert.equal(isPaletteCommandAvailable("Renomear símbolo", { ...idle, language: "rust" }), false);
  assert.equal(isPaletteCommandAvailable("Salvar", { ...idle, language: "rust" }), true);
});

test("Executar como Rust needs rustc for the active Ferro file and no run in progress", () => {
  const ready = {
    language: "ferro-rust",
    cargoProject: false,
    cargoAvailable: false,
    canRunAsRust: true,
    runActive: false,
    paused: false,
    ferroRunPending: false,
  };
  assert.equal(isPaletteCommandAvailable("Executar como Rust", ready), true);
  assert.equal(isPaletteCommandAvailable("Executar como Rust", { ...ready, canRunAsRust: false }), false);
  assert.equal(isPaletteCommandAvailable("Executar como Rust", { ...ready, runActive: true }), false);
  assert.equal(isPaletteCommandAvailable("Executar como Rust", { ...ready, language: null }), false);
});

test("markup tabs hide run, debug and FERRO symbol commands but keep formatting", () => {
  const context = {
    language: "markup",
    cargoProject: false,
    cargoAvailable: false,
    canRunAsRust: false,
    runActive: false,
    paused: false,
    ferroRunPending: false,
  };
  for (const command of ["Executar", "Depurar", "Renomear símbolo", "Parâmetros de execução"]) {
    assert.equal(isPaletteCommandAvailable(command, context), false, command);
  }
  assert.equal(isPaletteCommandAvailable("Formatar código-fonte", context), true);
  assert.equal(isPaletteCommandAvailable("Executar como Rust", context), false);
});

test("a screen offers run in the palette but no debugging or Rust export", () => {
  const context = {
    language: "markup",
    cargoProject: false,
    cargoAvailable: false,
    canRunAsRust: false,
    runActive: false,
    paused: false,
    ferroRunPending: false,
    screen: true,
  };
  assert.equal(isPaletteCommandAvailable("Executar", context), true);
  assert.equal(isPaletteCommandAvailable("Depurar", context), false);
});

test("Rust export commands are absent from the command palette", async () => {
  const { TAB_COMMANDS } = await import("../src/commands/command-palette.ts");
  assert.equal(TAB_COMMANDS.has("Exportar para Rust (Cargo)"), false);
  assert.equal(TAB_COMMANDS.has("Exportar jogo para Rust (Macroquad)"), false);
});
