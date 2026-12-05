import { linter } from "@codemirror/lint";
import { Compartment } from "@codemirror/state";
import type { Inspection, SymbolInfo } from "../api/index.ts";
import type { Tab } from "../state/tab.ts";
import { createCenterSourceController } from "./center-source.ts";
import { createBreakpointGutter, toCodeMirror } from "./decorations.ts";
import { createFerroLintSourceCheck } from "./ferro-linter.ts";

export interface EditorSetupDependencies {
  storage: () => Pick<Storage, "getItem" | "setItem"> | null;
  hasActiveTab: () => boolean;
  centerSelection: () => void;
  setCenterPressed: (pressed: boolean) => void;
  focusEditor: () => void;
  syncBreakpoints: (state: import("@codemirror/state").EditorState) => void;
  bugIcon: () => HTMLElement;
  activeTab: () => Tab | undefined;
  /** Inspeção de código-fonte; a aba diz se é o code-behind de uma tela. */
  inspectFerroRust: (source: string, tab: Tab | undefined) => Promise<Inspection>;
  /** Inspeção de .design e .projeto; o tipo vem da extensão do caminho. */
  inspectMarkup: (source: string, path: string, tab: Tab | undefined) => Promise<Inspection>;
  renderMessages: () => void;
  showOutline: (symbols: SymbolInfo[]) => void;
  updateLibraryButtons: (symbols: SymbolInfo[]) => void;
}

/** Monta o estado e as ferramentas compartilhadas pelos editores da IDE. */
export function createEditorSetup(dependencies: EditorSetupDependencies) {
  const theme = new Compartment();
  const preferences = new Compartment();
  const sourceLanguage = new Compartment();
  const ferroTools = new Compartment();

  const centerSource = createCenterSourceController({
    storage: dependencies.storage,
    hasActiveTab: dependencies.hasActiveTab,
    centerSelection: dependencies.centerSelection,
    setPressed: dependencies.setCenterPressed,
    focusEditor: dependencies.focusEditor,
  });

  const breakpointGutter = createBreakpointGutter(
    dependencies.syncBreakpoints,
    dependencies.bugIcon,
  );

  const ferroLinter = linter(
    createFerroLintSourceCheck({
      activeTab: dependencies.activeTab,
      inspectFerroRust: dependencies.inspectFerroRust,
      renderMessages: dependencies.renderMessages,
      showOutline: dependencies.showOutline,
      updateLibraryButtons: dependencies.updateLibraryButtons,
      toCodeMirror,
    }),
    { delay: 350 },
  );

  const markupLinter = linter(
    createFerroLintSourceCheck({
      activeTab: dependencies.activeTab,
      language: "markup",
      inspectFerroRust: (source, tab) =>
        dependencies.inspectMarkup(source, tab?.workspacePath ?? tab?.path ?? "tela.design", tab),
      renderMessages: dependencies.renderMessages,
      showOutline: dependencies.showOutline,
      updateLibraryButtons: dependencies.updateLibraryButtons,
      toCodeMirror,
    }),
    { delay: 350 },
  );

  return {
    theme,
    preferences,
    sourceLanguage,
    ferroTools,
    centerSource,
    breakpointGutter,
    ferroLinter,
    markupLinter,
  };
}
