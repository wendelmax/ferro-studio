import assert from "node:assert/strict";
import test from "node:test";
import { createExerciseProgress } from "../src/learning/exercise-progress.ts";
import {
  createLearningStore,
  decodeLearningFile,
  EXERCISE_PROGRESS_KEY,
} from "../src/learning/progress-store.ts";

function memoryBackend(initial = null) {
  const saved = [];
  return {
    saved,
    load: async () => initial,
    save: async (contents) => {
      saved.push(contents);
    },
  };
}

function memoryStorage(entries = {}) {
  const data = new Map(Object.entries(entries));
  return { getItem: (key) => data.get(key) ?? null, setItem: (key, value) => data.set(key, value) };
}

const revision = "a".repeat(64);
const attempt = {
  revision,
  status: "passed",
  total: 3,
  passed: 3,
  gradedAt: "2026-11-29T10:00:00.000Z",
};

test("lê o arquivo de aprendizado e lembra onde o aluno parou", async () => {
  const backend = memoryBackend(
    JSON.stringify({
      version: 1,
      exercises: { "ferro:ferro-01-dobro": { latest: attempt, completedRevision: revision } },
      trail: { current: "ferro-02-maior-de-dois" },
    }),
  );
  const store = createLearningStore(backend);
  await store.hydrate();
  assert.equal(store.currentLesson(), "ferro-02-maior-de-dois");
  const progress = createExerciseProgress(store.storage);
  assert.equal(progress.hasPassed("ferro:ferro-01-dobro"), true);
  assert.equal(backend.saved.length, 0, "ler não regrava o arquivo");

  store.setCurrentLesson("ferro-11-par-ou-impar");
  await store.flush();
  const file = decodeLearningFile(backend.saved.at(-1));
  assert.equal(file.trail.current, "ferro-11-par-ou-impar");
  assert.ok(file.exercises["ferro:ferro-01-dobro"], "o progresso das lições continua no arquivo");
});

test("uma lição concluída é gravada no arquivo", async () => {
  const backend = memoryBackend();
  const store = createLearningStore(backend);
  await store.hydrate();
  const progress = createExerciseProgress(store.storage, {
    subtle: { digest: async () => new Uint8Array(32).fill(0xab).buffer },
  });
  const outcome = await progress.record("ferro:ferro-01-dobro", "fonte", {
    total: 2,
    passed: 2,
    failures: [],
  });
  assert.equal(outcome.recorded, true);
  await store.flush();
  const file = decodeLearningFile(backend.saved.at(-1));
  assert.ok(file.exercises["ferro:ferro-01-dobro"].completedRevision);
});

test("sem arquivo, o progresso antigo do localStorage é migrado", async () => {
  const legacy = memoryStorage({
    [EXERCISE_PROGRESS_KEY]: JSON.stringify({
      version: 1,
      exercises: { "ferro:x": { latest: attempt, completedRevision: revision } },
    }),
  });
  const backend = memoryBackend(null);
  const store = createLearningStore(backend, legacy);
  await store.hydrate();
  assert.equal(createExerciseProgress(store.storage).hasPassed("ferro:x"), true);
  assert.equal(backend.saved.length, 1, "a migração já cria o arquivo");
});

test("um arquivo corrompido não derruba a IDE e uma falha ao salvar é avisada", async () => {
  const store = createLearningStore({
    load: async () => "{ corrompido",
    save: async () => {
      throw new Error("disco cheio");
    },
  });
  const errors = [];
  store.setErrorHandler((message) => errors.push(message));
  await store.hydrate();
  assert.equal(store.currentLesson(), null);
  store.setCurrentLesson("a");
  await store.flush();
  assert.match(errors[0], /disco cheio/);
});
