// Adaptadores puros para integrar exemplos e exercícios Ferro (.fer)
// à tela inicial e ao avaliador da IDE desktop.

import type {
  CatalogEntry,
  ExerciseCheckResult,
  FerroExampleInfo,
  FerroExerciseEvaluation,
} from "../api/index.ts";

export const FERRO_EXAMPLE_PREFIX = "ferro-example:";
export const FERRO_EXERCISE_OPTION_PREFIX = "ferro:";
export const EXAMPLE_DIFFICULTIES = ["Iniciante", "Intermediário", "Avançado"] as const;

export function mergeExampleCatalogs(
  ...catalogs: readonly (readonly CatalogEntry[])[]
): CatalogEntry[] {
  const merged: CatalogEntry[] = [];
  for (const catalog of catalogs) {
    for (const entry of catalog) {
      if (entry.kind !== "folder") {
        merged.push(entry);
        continue;
      }
      const existing = merged.find(
        (candidate): candidate is Extract<CatalogEntry, { kind: "folder" }> =>
          candidate.kind === "folder" && candidate.name === entry.name,
      );
      if (existing) existing.entries = mergeExampleCatalogs(existing.entries, entry.entries);
      else merged.push({ ...entry, entries: mergeExampleCatalogs(entry.entries) });
    }
  }
  return merged.sort((left, right) => {
    const leftRank =
      left.kind === "folder"
        ? EXAMPLE_DIFFICULTIES.indexOf(left.name as (typeof EXAMPLE_DIFFICULTIES)[number])
        : -1;
    const rightRank =
      right.kind === "folder"
        ? EXAMPLE_DIFFICULTIES.indexOf(right.name as (typeof EXAMPLE_DIFFICULTIES)[number])
        : -1;
    if (leftRank < 0 && rightRank < 0) return 0;
    if (leftRank < 0) return 1;
    if (rightRank < 0) return -1;
    return leftRank - rightRank;
  });
}

/** Constrói a árvore de catálogo Ferro agrupando categorias aninhadas por ` / `. */
export function buildFerroExampleCatalog(examples: readonly FerroExampleInfo[]): CatalogEntry[] {
  if (examples.length === 0) return [];

  const rootEntries: CatalogEntry[] = [];

  function findOrCreateFolder(
    entries: CatalogEntry[],
    name: string,
  ): Extract<CatalogEntry, { kind: "folder" }> {
    const existing = entries.find(
      (entry): entry is Extract<CatalogEntry, { kind: "folder" }> =>
        entry.kind === "folder" && entry.name === name,
    );
    if (existing) return existing;
    const folder: Extract<CatalogEntry, { kind: "folder" }> = {
      kind: "folder",
      name,
      entries: [],
    };
    entries.push(folder);
    return folder;
  }

  for (const example of examples) {
    const segments = example.category
      .split(" / ")
      .map((segment) => segment.trim())
      .filter(Boolean);
    const difficulty = EXAMPLE_DIFFICULTIES.includes(
      segments[0] as (typeof EXAMPLE_DIFFICULTIES)[number],
    )
      ? segments.shift()!
      : "Intermediário";
    let target = rootEntries;
    target = findOrCreateFolder(target, difficulty).entries;
    for (const segment of segments.length > 0 ? segments : ["Ferro"]) {
      target = findOrCreateFolder(target, segment).entries;
    }
    target.push({
      kind: "file",
      name: example.title,
      file: `${FERRO_EXAMPLE_PREFIX}${example.id}`,
      description: example.description,
      preview: null,
    });
  }

  return rootEntries;
}

/** Constrói a pasta de catálogo `Ferro (.fer)` agrupada por categoria. */
export function buildFerroExampleCatalogFolder(
  examples: readonly FerroExampleInfo[],
): CatalogEntry | null {
  const folders = buildFerroExampleCatalog(examples);
  if (folders.length === 0) return null;

  return {
    kind: "folder",
    name: "Ferro (.fer)",
    entries: folders,
  };
}

export function formatFerroExerciseOptionValue(id: string): string {
  return `${FERRO_EXERCISE_OPTION_PREFIX}${id}`;
}

export function parseFerroExerciseOptionValue(value: string): string | null {
  return value.startsWith(FERRO_EXERCISE_OPTION_PREFIX)
    ? value.slice(FERRO_EXERCISE_OPTION_PREFIX.length)
    : null;
}

/** Converte o resultado detalhado do avaliador `.fer` para o contrato do painel de exercícios. */
export function formatFerroExerciseOutcome(
  evaluation: FerroExerciseEvaluation,
): ExerciseCheckResult {
  const failures: string[] = [];

  if (evaluation.status === "compile_error") {
    if (evaluation.diagnostics.length > 0) {
      failures.push(...evaluation.diagnostics);
    } else {
      failures.push("O código .fer possui erros de compilação.");
    }
  } else {
    for (const item of evaluation.cases) {
      if (item.passed) continue;
      if (item.error) {
        failures.push(`Caso "${item.name}": ${item.error}`);
      } else {
        failures.push(
          `Caso "${item.name}": esperado "${item.expected_output}", obtido "${item.actual_output}".`,
        );
      }
    }
  }

  return {
    total: evaluation.total,
    passed: evaluation.passed,
    failures,
    hints: evaluation.hints,
  };
}

/** Prefixo dos projetos desktop de exemplo na lista de exemplos. */
export const DESKTOP_EXAMPLE_PREFIX = "desktop:";

/** Pasta "Projetos desktop": cada exemplo cria um projeto com tela e código. */
export function buildDesktopExampleFolder(
  examples: readonly {
    id: string;
    name: string;
    description: string;
    difficulty?: string;
    kind?: string;
  }[],
): CatalogEntry[] {
  const apps = examples.filter((example) => (example.kind ?? "janelas") !== "jogo");
  return buildProjectExampleFolders(
    apps,
    "Projetos desktop",
    (example) =>
      `${example.description} Ao abrir, cria o projeto com a tela e o código prontos para explorar.`,
    "Iniciante",
  );
}

/** Pasta "Jogos": cada exemplo cria um projeto de jogo 2D (manifesto, código e recursos). */
export function buildGameExampleFolder(
  examples: readonly {
    id: string;
    name: string;
    description: string;
    difficulty?: string;
    kind?: string;
  }[],
): CatalogEntry[] {
  const games = examples.filter((example) => example.kind === "jogo");
  return buildProjectExampleFolders(
    games,
    "Jogos",
    (example) =>
      `${example.description} Ao abrir, cria um projeto de jogo 2D para executar e modificar.`,
    "Intermediário",
  );
}

function buildProjectExampleFolders<
  T extends { id: string; name: string; description: string; difficulty?: string },
>(
  examples: readonly T[],
  category: string,
  describe: (example: T) => string,
  fallbackDifficulty: string,
): CatalogEntry[] {
  return EXAMPLE_DIFFICULTIES.flatMap((difficulty) => {
    const files = examples
      .filter((example) => (example.difficulty ?? fallbackDifficulty) === difficulty)
      .map((example) => ({
        kind: "file" as const,
        name: example.name,
        file: `${DESKTOP_EXAMPLE_PREFIX}${example.id}`,
        description: describe(example),
        preview: null,
      }));
    return files.length
      ? [
          {
            kind: "folder" as const,
            name: difficulty,
            entries: [{ kind: "folder" as const, name: category, entries: files }],
          },
        ]
      : [];
  });
}
