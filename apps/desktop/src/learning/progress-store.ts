// Progresso de aprendizado num arquivo só (`aprendizado.json` na pasta de
// configuração da IDE): lições concluídas e a lição em que o aluno parou.
// A IDE lê o arquivo ao iniciar e o regrava a cada mudança, para sempre
// continuar de onde parou. Fora do app (navegador, testes) o mesmo conteúdo
// fica no localStorage.

import type { StorageLike } from "./exercise-progress.ts";

/** Chave antiga do progresso no localStorage, migrada para o arquivo. */
export const EXERCISE_PROGRESS_KEY = "ferro.exercise-progress.v1";
const BROWSER_KEY = "ferro.learning.v1";

export interface LearningFile {
  version: 1;
  /** Mesmo formato de `ExerciseProgressState.exercises`. */
  exercises: Record<string, unknown>;
  trail: { current?: string; updatedAt?: string };
}

export interface LearningBackend {
  load(): Promise<string | null>;
  save(contents: string): Promise<void>;
}

const emptyFile = (): LearningFile => ({ version: 1, exercises: {}, trail: {} });

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

export function decodeLearningFile(raw: string | null | undefined): LearningFile | null {
  if (!raw) return null;
  try {
    const parsed: unknown = JSON.parse(raw);
    if (!isRecord(parsed) || parsed.version !== 1) return null;
    const trail = isRecord(parsed.trail) ? parsed.trail : {};
    return {
      version: 1,
      exercises: isRecord(parsed.exercises) ? parsed.exercises : {},
      trail: {
        ...(typeof trail.current === "string" ? { current: trail.current } : {}),
        ...(typeof trail.updatedAt === "string" ? { updatedAt: trail.updatedAt } : {}),
      },
    };
  } catch {
    return null;
  }
}

/** Guarda no localStorage: para quando a IDE roda fora do app. */
export function browserLearningBackend(storage: StorageLike | null): LearningBackend {
  return {
    load: async () => storage?.getItem(BROWSER_KEY) ?? null,
    save: async (contents) => {
      storage?.setItem(BROWSER_KEY, contents);
    },
  };
}

export function createLearningStore(backend: LearningBackend, legacy: StorageLike | null = null) {
  let file = emptyFile();
  let saving: Promise<void> = Promise.resolve();
  const listeners = new Set<() => void>();
  let onError: (message: string) => void = () => {};

  function notify() {
    for (const listener of listeners) {
      try {
        listener();
      } catch {
        // Quem observa não pode impedir o progresso de ser salvo.
      }
    }
  }

  function persist() {
    const contents = `${JSON.stringify(file, null, 2)}\n`;
    saving = saving
      .then(() => backend.save(contents))
      .catch((error) =>
        onError(`Não foi possível salvar o progresso de aprendizado: ${String(error)}`),
      );
    return saving;
  }

  /** Lê o arquivo; sem ele, traz o progresso antigo do localStorage. */
  async function hydrate() {
    let raw: string | null = null;
    try {
      raw = await backend.load();
    } catch {
      raw = null;
    }
    const loaded = decodeLearningFile(raw);
    if (loaded) {
      file = loaded;
    } else {
      let legacyRaw: string | null = null;
      try {
        legacyRaw = legacy?.getItem(EXERCISE_PROGRESS_KEY) ?? null;
      } catch {
        legacyRaw = null;
      }
      const legacyState = legacyRaw ? decodeLearningFile(legacyRaw) : null;
      if (legacyState && Object.keys(legacyState.exercises).length > 0) {
        file = { ...emptyFile(), exercises: legacyState.exercises };
        await persist();
      }
    }
    notify();
  }

  /** Adaptador para `createExerciseProgress`, que lê e grava pela chave antiga. */
  const storage: StorageLike = {
    getItem(key) {
      if (key !== EXERCISE_PROGRESS_KEY) return null;
      return JSON.stringify({ version: 1, exercises: file.exercises });
    },
    setItem(key, value) {
      if (key !== EXERCISE_PROGRESS_KEY) return;
      const parsed = decodeLearningFile(value);
      if (!parsed) throw new Error("Progresso de exercícios inválido.");
      file = { ...file, exercises: parsed.exercises };
      void persist();
    },
  };

  return {
    hydrate,
    storage,
    currentLesson: () => file.trail.current ?? null,
    setCurrentLesson(id: string) {
      if (file.trail.current === id) return;
      file = { ...file, trail: { current: id, updatedAt: new Date().toISOString() } };
      void persist();
      notify();
    },
    subscribe(listener: () => void) {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
    setErrorHandler(handler: (message: string) => void) {
      onError = handler;
    },
    /** Para testes: espera as gravações pendentes. */
    flush: () => saving,
  };
}

export type LearningStore = ReturnType<typeof createLearningStore>;

let shared: LearningStore | null = null;

/** A IDE escolhe onde o progresso fica (arquivo no app, localStorage fora dele). */
export function configureLearningStore(store: LearningStore) {
  shared = store;
}

export function sharedLearningStore(): LearningStore | null {
  return shared;
}
