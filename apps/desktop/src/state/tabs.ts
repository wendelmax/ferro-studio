import { EditorState, type Extension } from "@codemirror/state";
import type { SourceLanguage } from "../files/document-language.ts";
import { detectSourceLanguage } from "../files/document-language.ts";
import type { ExerciseDocument } from "../learning/exercises.ts";
import type { Tab } from "./tab.ts";

export const FERRO_TEMPLATE =
  "funcao inicio() {\n    seja mutavel idade = 16;\n    idade += 1;\n    escreva(idade);\n}\n";

export interface NewTabOptions {
  text?: string;
  path?: string | null;
  exampleName?: string;
  examplePath?: string;
  exercise?: ExerciseDocument;
  explicitLanguage?: SourceLanguage;
  workspaceFile?: import("./tab.ts").WorkspaceFileRef;
}

export function createTabFactory(dependencies: {
  extensions: (language: SourceLanguage) => Extension[];
  addTab: (tab: Tab) => void;
  activate: (id: number) => void;
}) {
  let nextId = 1;

  function create(options: NewTabOptions = {}): Tab {
    const {
      text = FERRO_TEMPLATE,
      path = null,
      exampleName,
      examplePath,
      exercise,
      explicitLanguage,
      workspaceFile,
    } = options;
    if (
      explicitLanguage === "rust" ||
      path?.toLowerCase().endsWith(".rs") ||
      exampleName?.toLowerCase().endsWith(".rs")
    ) {
      throw new Error("Arquivos .rs não são suportados. Abra um arquivo .fer ou uma lição .licao.");
    }
    const language =
      explicitLanguage ?? detectSourceLanguage(path ?? exampleName ?? "programa.fer");
    const tab: Tab = {
      id: nextId++,
      path,
      language,
      exampleName,
      examplePath,
      exercise,
      workspaceId: workspaceFile?.id,
      projectKey: workspaceFile?.projectKey,
      workspacePath: workspaceFile?.path,
      workspacePreferenceKey: workspaceFile?.preferenceKey,
      state: EditorState.create({ doc: text, extensions: dependencies.extensions(language) }),
      saved: text,
      diagnostics: [],
      symbols: [],
    };
    dependencies.addTab(tab);
    dependencies.activate(tab.id);
    return tab;
  }

  return { create };
}

export function tabName(tab: Pick<Tab, "path" | "exampleName">): string {
  if (!tab.path) return tab.exampleName ?? "Sem título";
  return tab.path.split(/[\\/]/).pop() ?? tab.path;
}

export function isTabDirty(
  tab: Pick<Tab, "id" | "saved" | "state">,
  activeId: number,
  activeText: string,
): boolean {
  const text = tab.id === activeId ? activeText : tab.state.doc.toString();
  return text !== tab.saved;
}
