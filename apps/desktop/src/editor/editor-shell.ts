import { EditorView } from "@codemirror/view";
import type { LearningMode } from "../learning/learning-mode.ts";
import type { LearningPanelHost } from "../learning/panel.ts";
import { mountLearningPanel } from "../learning/panel.ts";
import { createHelpLoader } from "../shell/help-loader.ts";
import { setStatus } from "../shell/status.ts";
import type { Tab } from "../state/tab.ts";
import type { EditorExtensionDependencies } from "./extensions.ts";
import { createEditorExtensionFactory } from "./extensions.ts";
import type { EditorNavigationBindingsDependencies } from "./navigation-bindings.ts";
import { createEditorNavigationBindings } from "./navigation-bindings.ts";
import type { EditorSetupDependencies } from "./setup.ts";
import { createEditorSetup } from "./setup.ts";
import { editorColors, editorTheme } from "./theme.ts";
import type { EditorThemeControllerDependencies } from "./theme-controller.ts";
import { createEditorThemeController } from "./theme-controller.ts";
import type { EditorUpdateDependencies } from "./update-controller.ts";
import { createEditorUpdateController } from "./update-controller.ts";

export interface EditorShellDependencies {
  parent: HTMLElement;
  setup: Omit<EditorSetupDependencies, "focusEditor">;
  activeTab: () => Tab | undefined;
  learningMode: () => LearningMode;
  help: Parameters<typeof createHelpLoader>[0];
  learningPanel: Omit<LearningPanelHost, "activeTab" | "learningMode">;
  update: Omit<
    EditorUpdateDependencies,
    "activeTab" | "currentEditorState" | "learningMode" | "centerActive"
  >;
  navigation: Omit<EditorNavigationBindingsDependencies, "activeLanguage" | "selectionHead">;
  extensions: Omit<
    EditorExtensionDependencies,
    | "sourceLanguage"
    | "ferroTools"
    | "theme"
    | "preferences"
    | "editorColors"
    | "editorTheme"
    | "onEditorClick"
    | "onGoToDeclaration"
    | "onUpdate"
  >;
  theme: Pick<EditorThemeControllerDependencies, "applyPageTheme" | "onSystemThemeChange">;
}

/** Compõe o editor-fonte, a prévia, a ajuda e os controladores do editor. */
export function createEditorShell(dependencies: EditorShellDependencies) {
  const view = new EditorView({ parent: dependencies.parent });
  const editorSetup = createEditorSetup({
    ...dependencies.setup,
    focusEditor: () => view.focus(),
  });
  const help = createHelpLoader(dependencies.help);
  const learningPanel = mountLearningPanel({
    ...dependencies.learningPanel,
    activeTab: dependencies.activeTab,
    learningMode: dependencies.learningMode,
  });
  const editorUpdateHandler = createEditorUpdateController({
    ...dependencies.update,
    activeTab: dependencies.activeTab,
    currentEditorState: () => view.state,
    learningMode: dependencies.learningMode,
    centerActive: () => editorSetup.centerSource.isActive(),
  });
  const editorNavigation = createEditorNavigationBindings({
    ...dependencies.navigation,
    activeLanguage: () => dependencies.activeTab()?.language,
    selectionHead: () => view.state.selection.main.head,
  });
  const extensions = createEditorExtensionFactory({
    ...dependencies.extensions,
    sourceLanguage: editorSetup.sourceLanguage,
    ferroTools: editorSetup.ferroTools,
    theme: editorSetup.theme,
    preferences: editorSetup.preferences,
    editorColors,
    editorTheme,
    onEditorClick: editorNavigation.onEditorClick,
    onGoToDeclaration: editorNavigation.onGoToDeclaration,
    reportStatus: (message) => setStatus(message),
    onUpdate: editorUpdateHandler,
  });
  const editorThemeController = createEditorThemeController({
    sourceEditor: view,
    sourceTheme: editorSetup.theme,
    editorTheme,
    refreshHelpTheme: () => help.refreshTheme(),
    ...dependencies.theme,
  });

  return {
    ...editorSetup,
    view,
    help,
    openHelp: help.open,
    learningPanel,
    extensions,
    applyTheme: editorThemeController.applyTheme,
  };
}
