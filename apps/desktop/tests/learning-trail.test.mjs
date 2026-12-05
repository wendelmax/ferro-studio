import assert from "node:assert/strict";
import { readdir, readFile } from "node:fs/promises";
import { test } from "node:test";

const moduleUrl = new URL("../src/learning/trail.ts", import.meta.url);

test("learning trail catalog is versioned and maps examples to FERRO exercises", async () => {
  const { LEARNING_TRAIL_VERSION, LEARNING_TRAIL } = await import(moduleUrl.href);
  const exampleDirectory = new URL(
    "../../../crates/ferro-service/assets/exemplos-ferro/",
    import.meta.url,
  );
  const exerciseDirectory = new URL(
    "../../../crates/ferro-service/assets/exercicios/",
    import.meta.url,
  );
  const examples = new Set([
    ...(await readdir(exampleDirectory)),
    ...(await readdir(new URL("graficos/", exampleDirectory))),
  ]);
  const exerciseFiles = new Set(await readdir(exerciseDirectory));

  assert.equal(LEARNING_TRAIL_VERSION, 2);
  assert.ok(LEARNING_TRAIL.length > 0);
  for (const stage of LEARNING_TRAIL) {
    const hasGuidedProjects = (stage.projectExamples?.length ?? 0) > 0;
    assert.ok(
      stage.examplePaths.length > 0 || hasGuidedProjects,
      `${stage.id} must include a FERRO example or project`,
    );
    if (!hasGuidedProjects) {
      assert.ok(stage.exercises.length > 0, `${stage.id} must include a FERRO exercise`);
    }
    for (const path of stage.examplePaths)
      assert.ok(examples.has(path), `Missing FERRO example ${path}`);
    for (const exercise of stage.exercises) {
      const filename = `${exercise.id.slice("ferro-".length)}.licao`;
      assert.ok(exerciseFiles.has(filename), `Missing FERRO exercise ${filename}`);
      const definition = JSON.parse(await readFile(new URL(filename, exerciseDirectory), "utf8"));
      assert.equal(definition.id, exercise.id);
      assert.equal(definition.title, exercise.title);
    }
  }
});

test("guided desktop and 2d game stages close the trail without granting fake exercise progress", async () => {
  const { LEARNING_TRAIL, learningTrailProgress } = await import(moduleUrl.href);
  const desktopStage = LEARNING_TRAIL.find(({ id }) => id === "telas-desktop");
  const gameStage = LEARNING_TRAIL.find(({ id }) => id === "jogos-2d");

  assert.ok(desktopStage);
  assert.ok(gameStage);
  assert.equal(desktopStage.exercises.length, 0);
  assert.equal(gameStage.exercises.length, 0);
  assert.ok((desktopStage.projectExamples?.length ?? 0) >= 3);
  assert.ok((gameStage.projectExamples?.length ?? 0) >= 4);

  const progress = learningTrailProgress(LEARNING_TRAIL, () => false);
  const desktopProgress = progress.stages.find(({ stage }) => stage.id === "telas-desktop");
  const gameProgress = progress.stages.find(({ stage }) => stage.id === "jogos-2d");
  assert.equal(desktopProgress?.completed, false);
  assert.equal(gameProgress?.completed, false);
});

test("the composite-data stage keeps its exercise IDs without claiming ownership", async () => {
  const { LEARNING_TRAIL } = await import(moduleUrl.href);
  const stage = LEARNING_TRAIL.find(({ id }) => id === "ownership");

  assert.ok(stage);
  assert.equal(stage.title, "Valores e dados compostos");
  assert.deepEqual(
    stage.exercises.map(({ id }) => id),
    [
      "ferro-16-copiar-cadeia",
      "ferro-13-registro-ponto",
      "ferro-14-enum-semaforo",
      "ferro-19-registro-enum-pedido",
      "ferro-10-somar-lista-json",
    ],
  );
});

test("soma-ate-n appears after loops are introduced in estruturas", async () => {
  const { LEARNING_TRAIL } = await import(moduleUrl.href);
  const loopsIndex = LEARNING_TRAIL.findIndex(({ id }) => id === "estruturas");
  const somaIndex = LEARNING_TRAIL.findIndex(({ exercises }) =>
    exercises.some(({ id }) => id === "ferro-03-soma-ate-n"),
  );

  assert.notEqual(loopsIndex, -1);
  assert.equal(somaIndex, loopsIndex);
  assert.ok(LEARNING_TRAIL[loopsIndex].examplePaths.includes("03-lacos.fer"));
});

test("an empty exercise catalog has an explicit empty state", async () => {
  const { learningTrailProgress } = await import(moduleUrl.href);
  const progress = learningTrailProgress([], () => false);

  assert.equal(progress.status, "empty");
  assert.equal(progress.totalStages, 0);
  assert.equal(progress.suggestedExercise, null);
  assert.match(progress.message, /ainda não tem exercícios/);
});

test("learning trail progress stays empty until every exercise passes and suggests a concrete exercise", async () => {
  const { LEARNING_TRAIL, learningTrailProgress } = await import(moduleUrl.href);
  const progress = learningTrailProgress(LEARNING_TRAIL, () => false);

  assert.equal(progress.status, "not-started");
  assert.equal(progress.completedStages, 0);
  assert.equal(progress.totalStages, LEARNING_TRAIL.length);
  assert.equal(progress.suggestedExercise.id, LEARNING_TRAIL[0].exercises[0].id);
  assert.match(progress.message, /Comece|Resolva/);
});

test("a stage completes only when all its exercises pass and next action names the next exercise", async () => {
  const { LEARNING_TRAIL, learningTrailProgress } = await import(moduleUrl.href);
  const firstStage = LEARNING_TRAIL[0];
  const passed = new Set(firstStage.exercises.slice(0, -1).map(({ id }) => `ferro:${id}`));
  const partial = learningTrailProgress(LEARNING_TRAIL, (identity) => passed.has(identity));

  assert.equal(partial.completedStages, 0);
  assert.equal(partial.suggestedExercise.id, firstStage.exercises.at(-1).id);

  for (const { id } of firstStage.exercises) passed.add(`ferro:${id}`);
  const next = learningTrailProgress(LEARNING_TRAIL, (identity) => passed.has(identity));
  assert.equal(next.completedStages, 1);
  assert.equal(next.status, "in-progress");
  assert.equal(next.suggestedExercise.id, LEARNING_TRAIL[1].exercises[0].id);
  assert.match(next.message, new RegExp(LEARNING_TRAIL[1].exercises[0].title));
});

test("learning trail reports a clear completed state after all catalog exercises pass", async () => {
  const { LEARNING_TRAIL, learningTrailProgress } = await import(moduleUrl.href);
  const all = new Set(
    LEARNING_TRAIL.flatMap(({ exercises }) => exercises.map(({ id }) => `ferro:${id}`)),
  );
  const progress = learningTrailProgress(LEARNING_TRAIL, (identity) => all.has(identity));

  const exerciseStages = LEARNING_TRAIL.filter(({ exercises }) => exercises.length > 0);
  assert.equal(progress.status, "completed");
  assert.equal(progress.completedStages, exerciseStages.length);
  assert.equal(progress.suggestedExercise, null);
  assert.match(progress.message, /concluída/i);
});
