import assert from "node:assert/strict";
import { test } from "node:test";
import {
  buildFerroExerciseDefinition,
  serializeFerroExercise,
  slugifyLessonId,
  validateLessonAuthorDraft,
} from "../src/learning/lesson-author.ts";

test("slugifyLessonId normalizes accents and produces a valid ferro-* identifier", () => {
  assert.equal(slugifyLessonId("Média de Três Notas!"), "ferro-media-de-tres-notas");
  assert.equal(slugifyLessonId("   "), "");
});

test("validateLessonAuthorDraft reports missing required fields", () => {
  const errors = validateLessonAuthorDraft({
    id: "",
    title: "",
    statement: "",
    starterCode: "",
    hints: [],
    cases: [],
  });
  assert.equal(errors.length, 5);

  const ok = validateLessonAuthorDraft({
    id: "",
    title: "Dobro",
    statement: "Leia um número e escreva o dobro.",
    starterCode: "funcao inicio() {}",
    hints: ["Multiplique por 2."],
    cases: [{ name: "básico", input: "3\n", expectedOutput: "6" }],
  });
  assert.deepEqual(ok, []);
});

test("buildFerroExerciseDefinition and serializeFerroExercise match .licao schema with optional hidden cases", () => {
  const def = buildFerroExerciseDefinition({
    id: "",
    title: "Soma Segura",
    statement: "Some dois inteiros.",
    starterCode: "funcao inicio() {}\n",
    hints: ["  Leia os dois valores.  ", "", "Some a + b."],
    cases: [
      { name: "visível", input: "1\n2\n", expectedOutput: "3", hidden: false },
      { name: "", input: "10\n20\n", expectedOutput: "30", hidden: true },
    ],
  });

  assert.equal(def.schema_version, 1);
  assert.equal(def.id, "ferro-soma-segura");
  assert.deepEqual(def.hints, ["Leia os dois valores.", "Some a + b."]);
  assert.equal(def.cases[0].hidden, undefined);
  assert.equal(def.cases[1].name, "Caso 2");
  assert.equal(def.cases[1].hidden, true);

  const parsed = JSON.parse(serializeFerroExercise(def));
  assert.deepEqual(parsed, def);
});
