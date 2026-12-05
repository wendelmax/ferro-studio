import assert from "node:assert/strict";
import test from "node:test";
import { createIncomingFileOpener } from "../src/files/system-files.ts";

function fixture(overrides = {}) {
  const events = [];
  const dependencies = {
    readExercise: async (path) => ({ path }),
    openExercise: (exercise) => events.push(["exercise", exercise.path]),
    openFile: async (path) => events.push(["file", path]),
    setStatus: (message, kind) => events.push(["status", message, kind]),
    ...overrides,
  };
  return { openIncomingFiles: createIncomingFileOpener(dependencies), dependencies, events };
}

test("opens Ferro and lesson files, and rejects standalone Rust files", async () => {
  const { openIncomingFiles, events } = fixture();

  await openIncomingFiles(["a.licao", "b.POR", "c.fer", "d.zzz", "e.rs", "f.pex"], true);

  assert.deepEqual(events, [
    ["exercise", "a.licao"],
    ["file", "c.fer"],
    [
      "status",
      "Arquivos .rs não são suportados. Abra um arquivo .fer ou uma lição .licao.",
      "error",
    ],
  ]);
});

test("warns when requested and no incoming path has a supported extension", async () => {
  const { openIncomingFiles, events } = fixture();

  await openIncomingFiles(["readme.txt"], true);
  await openIncomingFiles(["legado.por"], true);
  await openIncomingFiles([], true);
  await openIncomingFiles(["programa.fer"], true);

  assert.deepEqual(events, [
    ["status", "Escolha um arquivo .fer ou .licao.", "error"],
    [
      "status",
      "Arquivos legados .por e .pex não são suportados no Ferro Studio. Escolha um arquivo .fer ou .licao.",
      "error",
    ],
    ["file", "programa.fer"],
  ]);
});

test("reports a failed path and continues opening remaining files", async () => {
  const { openIncomingFiles, events } = fixture({
    openFile: async (path) => {
      if (path === "falha.fer") throw "falha ao abrir";
      events.push(["file", path]);
    },
  });

  await openIncomingFiles(["falha.fer", "ok.fer"]);

  assert.deepEqual(events, [
    ["status", "falha ao abrir", "error"],
    ["file", "ok.fer"],
  ]);
});
