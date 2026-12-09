import type { CargoProjectTestResult } from "../api/types.ts";
import { $ } from "../dom.ts";
import type { SourceLanguage } from "../files/document-language.ts";
import type { ContextualHelpLevel } from "../help/contextual-guidance.ts";
import { createTestsPanelController } from "../run/tests-panel.ts";
import type { WorkspaceExerciseRef } from "../state/exercise-tab.ts";
import { createExerciseTabOpener } from "../state/exercise-tab.ts";
import type { Tab } from "../state/tab.ts";
import {
  cargoTestPanelState,
  cargoTestStatus,
  exerciseTestPanelState,
  exerciseTestStatus,
  isCurrentExerciseTestRequest,
} from "./exercise-test-panel.ts";
import type { ExerciseDocument } from "./exercises.ts";
import { mountExercises } from "./exercises.ts";
import { type TestTarget, testTargetFailed } from "./test-explorer.ts";
import { renderTestTargetList } from "./test-explorer-view.ts";

export interface ExerciseWorkbenchDependencies {
  tabs: () => Tab[];
  replaceTabs: (tabs: Tab[]) => void;
  activeTab: () => Tab | undefined;
  activeId: () => number;
  isDirty: (tab: Tab) => boolean;
  template: string;
  newTab: (
    text: string,
    path: string | null,
    exampleName?: string,
    examplePath?: string,
    exercise?: ExerciseDocument,
    explicitLanguage?: SourceLanguage,
  ) => Tab;
  activate: (id: number) => void;
  selectWorkspace: (id: string, path: string) => void;
  currentDocument: () => { toString(): string };
  documentForTab: (tab: Tab) => { toString(): string };
  cargoAvailable: () => boolean | null;
  runId: () => number | null;
  runPending: () => boolean;
  tabName: (tab: Tab) => string;
  runCargoTests?: () => Promise<void>;
  registerCargoTest?: () => Promise<number>;
  runCargoProjectTest?: (id: number, target: Extract<TestTarget, { kind: "cargo" }>) => Promise<CargoProjectTestResult>;
  stopCargoTest?: (id: number) => Promise<boolean>;
  confirmCargoTest?: (target: Extract<TestTarget, { kind: "cargo" }>) => Promise<boolean>;
  contextualHelpLevel?: () => ContextualHelpLevel;
  exerciseBrowseUsed?: () => boolean;
  markExerciseBrowseUsed?: () => void;
  onAuthorLesson?: () => void;
}

/** Compõe abertura, avaliação e painel de testes dos exercícios da IDE. */
export function createExerciseWorkbenchShell(dependencies: ExerciseWorkbenchDependencies) {
  const exerciseTabOpener = createExerciseTabOpener({
    tabs: dependencies.tabs,
    replaceTabs: dependencies.replaceTabs,
    activeTab: dependencies.activeTab,
    isDirty: dependencies.isDirty,
    template: dependencies.template,
    newTab: dependencies.newTab,
    activate: dependencies.activate,
    selectWorkspace: dependencies.selectWorkspace,
  });
  const exercises = mountExercises((exercise) => exerciseTabOpener.open(exercise), dependencies.onAuthorLesson);
  const testsPanel = createTestsPanelController({
    tabs: dependencies.tabs,
    activeTab: dependencies.activeTab,
    activeId: dependencies.activeId,
    currentDocument: dependencies.currentDocument,
    documentForTab: dependencies.documentForTab,
    cargoAvailable: dependencies.cargoAvailable,
    runId: dependencies.runId,
    runPending: dependencies.runPending,
    tabName: dependencies.tabName,
    evaluateExercise: (exercise, source, isCurrent) => exercises.evaluate(exercise, source, isCurrent),
    cargoTestPanelState,
    cargoTestStatus,
    exerciseTestPanelState,
    exerciseTestStatus,
    isCurrentExerciseTestRequest,
    runCargoTests: dependencies.runCargoTests,
    registerCargoTest: dependencies.registerCargoTest,
    runCargoProjectTest: dependencies.runCargoProjectTest,
    stopCargoTest: dependencies.stopCargoTest,
    confirmCargoTest: dependencies.confirmCargoTest,
    contextualHelpLevel: dependencies.contextualHelpLevel,
    exerciseBrowseUsed: dependencies.exerciseBrowseUsed,
    view: {
      clearResults: () => $<HTMLUListElement>("tests-results").replaceChildren(),
      setTitle: (title) => {
        $("tests-title").textContent = title;
      },
      setStatus: (status) => {
        const element = $("tests-status");
        if (element.textContent !== status) element.textContent = status;
      },
      setRunHidden: (hidden) => {
        $<HTMLButtonElement>("tests-run").hidden = hidden;
      },
      setRunDisabled: (disabled) => {
        $<HTMLButtonElement>("tests-run").disabled = disabled;
      },
      setRunText: (text) => {
        $<HTMLButtonElement>("tests-run").textContent = text;
      },
      appendResult: (text) => {
        const item = document.createElement("li");
        item.textContent = text;
        $<HTMLUListElement>("tests-results").append(item);
      },
      setResultsHidden: (hidden) => {
        $<HTMLUListElement>("tests-results").hidden = hidden;
      },
      setTargets: (targets, runFor, actions) => {
        const list = $<HTMLUListElement>("tests-targets");
        renderTestTargetList(list, targets, runFor, dependencies.cargoAvailable(), actions);
        $<HTMLButtonElement>("tests-run-all").disabled = targets.length === 0;
        $<HTMLButtonElement>("tests-rerun-failed").disabled = !targets.some((target) =>
          testTargetFailed(target, runFor(target)),
        );
      },
      setEmptyGuidance: (level, visible, browseUsed) => {
        const guidance = $<HTMLElement>("tests-empty-guidance");
        const copy = $("tests-empty-guidance-copy");
        const browse = $<HTMLButtonElement>("tests-guidance-browse");
        const show = visible && level !== "off";
        guidance.hidden = !show;
        copy.textContent =
          level === "complete"
            ? "Abra um exercício .licao ou um projeto Cargo para ver os testes reconhecidos."
            : "Abra um exercício .licao ou um projeto Cargo para ver testes.";
        browse.hidden = level !== "complete" || browseUsed;
      },
    },
  });

  testsPanel.render();
  $("home-exercises").onclick = exercises.browse;
  $("tests-guidance-browse").onclick = () => {
    dependencies.markExerciseBrowseUsed?.();
    testsPanel.render();
    exercises.browse();
  };
  $("tests-run").onclick = () => {
    void testsPanel.runExerciseTests();
  };
  $("tests-run-all").onclick = () => void testsPanel.runAll();
  $("tests-rerun-failed").onclick = () => void testsPanel.rerunFailed();

  function gradeActiveExercise() {
    const tab = dependencies.activeTab();
    const exercise = tab?.exercise;
    if (!tab || !exercise) return;
    const documentState = dependencies.currentDocument();
    const isCurrent = () =>
      dependencies.tabs().includes(tab) &&
      (tab.id === dependencies.activeId() ? dependencies.currentDocument() : tab.state.doc) === documentState;
    void exercises.grade(exercise, documentState.toString(), isCurrent);
  }

  return {
    openExercise: (exercise: ExerciseDocument, workspaceExercise?: WorkspaceExerciseRef) =>
      exerciseTabOpener.open(exercise, workspaceExercise),
    openFerroById: (exerciseId: string) => exercises.openFerroById(exerciseId),
    renderTests: () => testsPanel.render(),
    runTests: () => testsPanel.runExerciseTests(),
    gradeActiveExercise,
  };
}
