import assert from "node:assert/strict";
import test from "node:test";
import {
  continueLesson,
  findLesson,
  flatLessons,
  lessonLabel,
  nextLesson,
} from "../src/learning/lessons.ts";
import { LEARNING_TRAIL } from "../src/learning/trail.ts";

const stages = [
  {
    id: "a",
    title: "Etapa A",
    description: "",
    examplePaths: [],
    exercises: [
      { id: "a1", title: "A1" },
      { id: "a2", title: "A2" },
    ],
  },
  {
    id: "b",
    title: "Etapa B",
    description: "",
    examplePaths: [],
    exercises: [{ id: "b1", title: "B1" }],
  },
];

test("a trilha vira uma sequência de lições com posição na etapa", () => {
  const lessons = flatLessons(stages);
  assert.deepEqual(
    lessons.map(({ id, index, stageIndex }) => [id, index, stageIndex]),
    [
      ["a1", 0, 0],
      ["a2", 1, 1],
      ["b1", 2, 0],
    ],
  );
  assert.equal(lessonLabel(lessons[2], lessons.length), "Lição 3 de 3 · Etapa B");
  assert.equal(nextLesson(lessons, "a2")?.id, "b1", "a próxima lição passa para a etapa seguinte");
  assert.equal(nextLesson(lessons, "b1"), undefined);
  assert.equal(findLesson(lessons, "x"), undefined);
});

test("continuar retoma a lição salva ou a primeira pendente depois dela", () => {
  const lessons = flatLessons(stages);
  const passed = (done) => (id) => done.includes(id);
  assert.equal(continueLesson(lessons, null, passed([]))?.id, "a1");
  assert.equal(
    continueLesson(lessons, "a2", passed([]))?.id,
    "a2",
    "parou na a2 sem concluir: volta a ela",
  );
  assert.equal(
    continueLesson(lessons, "a2", passed(["a2"]))?.id,
    "b1",
    "concluiu a a2: segue em frente",
  );
  assert.equal(
    continueLesson(lessons, "b1", passed(["b1"]))?.id,
    "a1",
    "no fim, volta às pendentes do começo",
  );
  assert.equal(
    continueLesson(lessons, "a1", passed(["a1", "a2", "b1"])),
    undefined,
    "trilha concluída",
  );
});

test("toda lição da trilha da IDE tem identificador único", () => {
  const ids = flatLessons(LEARNING_TRAIL).map(({ id }) => id);
  assert.equal(new Set(ids).size, ids.length);
});
