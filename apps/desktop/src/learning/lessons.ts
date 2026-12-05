// A trilha vista como uma sequência de lições, como nas trilhas de aprendizado
// do IntelliJ: cada exercício é uma lição com desafio, e ao concluir segue-se
// para a próxima.

import type { LearningTrailStage } from "./trail.ts";

export interface Lesson {
  id: string;
  title: string;
  stage: LearningTrailStage;
  /** Posição na trilha toda, a partir de 0. */
  index: number;
  /** Posição dentro da etapa, a partir de 0. */
  stageIndex: number;
}

export function flatLessons(stages: readonly LearningTrailStage[]): Lesson[] {
  const lessons: Lesson[] = [];
  for (const stage of stages) {
    stage.exercises.forEach((exercise, stageIndex) => {
      lessons.push({
        id: exercise.id,
        title: exercise.title,
        stage,
        index: lessons.length,
        stageIndex,
      });
    });
  }
  return lessons;
}

export function findLesson(
  lessons: readonly Lesson[],
  id: string | null | undefined,
): Lesson | undefined {
  return id ? lessons.find((lesson) => lesson.id === id) : undefined;
}

export function nextLesson(lessons: readonly Lesson[], id: string): Lesson | undefined {
  const lesson = findLesson(lessons, id);
  return lesson ? lessons[lesson.index + 1] : undefined;
}

/**
 * Onde continuar: a lição em que o aluno parou, se ainda não foi concluída;
 * senão a primeira pendente depois dela e, por fim, a primeira pendente da trilha.
 */
export function continueLesson(
  lessons: readonly Lesson[],
  current: string | null | undefined,
  passed: (id: string) => boolean,
): Lesson | undefined {
  const saved = findLesson(lessons, current);
  if (saved && !passed(saved.id)) return saved;
  const start = saved ? saved.index + 1 : 0;
  return (
    lessons.slice(start).find((lesson) => !passed(lesson.id)) ??
    lessons.find((lesson) => !passed(lesson.id))
  );
}

export function lessonLabel(lesson: Lesson, total: number): string {
  return `Lição ${lesson.index + 1} de ${total} · ${lesson.stage.title}`;
}
