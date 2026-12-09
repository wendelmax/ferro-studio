import type { CargoProjectTestResult } from "../api/types.ts";
import type { ContextualHelpLevel } from "../help/contextual-guidance.ts";
import type {
  CargoTestPanelState,
  CargoTestRun,
  ExerciseTestPanelState,
  ExerciseTestRequest,
  ExerciseTestRun,
} from "../learning/exercise-test-panel.ts";
import type { ExerciseDocument, ExerciseGrade } from "../learning/exercises.ts";
import {
  discoverTestTargets,
  isCurrentTestTarget,
  type TestTarget,
  type TestTargetRun,
  testTargetFailed,
} from "../learning/test-explorer.ts";
import type { Tab } from "../state/tab.ts";

export interface TestsPanelView {
  clearResults: () => void;
  setTitle: (title: string) => void;
  setStatus: (status: string) => void;
  setRunHidden: (hidden: boolean) => void;
  setRunDisabled: (disabled: boolean) => void;
  setRunText: (text: string) => void;
  appendResult: (text: string) => void;
  setResultsHidden: (hidden: boolean) => void;
  setTargets?: (
    targets: TestTarget[],
    runFor: (target: TestTarget) => TestTargetRun | undefined,
    actions: { run: (id: string) => void; cancel: (id: string) => void },
  ) => void;
  setEmptyGuidance?: (level: ContextualHelpLevel, visible: boolean, browseUsed: boolean) => void;
}

export interface TestsPanelDependencies {
  tabs: () => Tab[];
  activeTab: () => Tab | undefined;
  activeId: () => number;
  currentDocument: () => object;
  documentForTab: (tab: Tab) => object;
  cargoAvailable: () => boolean | null;
  runId: () => number | null;
  runPending: () => boolean;
  tabName: (tab: Tab) => string;
  evaluateExercise: (exercise: ExerciseDocument, source: string, isCurrent: () => boolean) => Promise<ExerciseGrade>;
  cargoTestPanelState: (currentDocument: object, run: CargoTestRun | undefined) => CargoTestPanelState;
  cargoTestStatus: (state: CargoTestPanelState) => string;
  exerciseTestPanelState: (
    exercise: ExerciseDocument["exercise"] | undefined,
    currentDocument: object,
    run: ExerciseTestRun | undefined,
  ) => ExerciseTestPanelState;
  exerciseTestStatus: (state: ExerciseTestPanelState, language?: "ferro-rust") => string;
  isCurrentExerciseTestRequest: (
    request: ExerciseTestRequest,
    current: ExerciseTestRequest,
    tabExists: boolean,
  ) => boolean;
  runCargoTests?: () => Promise<void>;
  registerCargoTest?: () => Promise<number>;
  runCargoProjectTest?: (id: number, target: Extract<TestTarget, { kind: "cargo" }>) => Promise<CargoProjectTestResult>;
  stopCargoTest?: (id: number) => Promise<boolean>;
  confirmCargoTest?: (target: Extract<TestTarget, { kind: "cargo" }>) => Promise<boolean>;
  contextualHelpLevel?: () => ContextualHelpLevel;
  exerciseBrowseUsed?: () => boolean;
  view: TestsPanelView;
}

/** Controla a exibição e a execução dos testes de exercícios e projetos Cargo. */
export function createTestsPanelController(dependencies: TestsPanelDependencies) {
  const activeCargoRuns = new Map<string, number>();
  const reservedTargets = new Set<string>();
  const workspaceCargoGenerations = new Map<string, number>();
  let runAllActive = false;

  function cargoTabs(workspaceId: string): Tab[] {
    return dependencies.tabs().filter((tab) => tab.workspaceId === workspaceId && tab.cargoProject === true);
  }

  function setCargoRun(workspaceId: string, run: CargoTestRun): void {
    for (const tab of cargoTabs(workspaceId)) tab.cargoTestRun = { ...run, source: tab.state.doc };
  }

  function currentTarget(target: TestTarget): TestTarget | undefined {
    const current = discoverTestTargets(dependencies.tabs()).find((candidate) => candidate.id === target.id);
    return current && isCurrentTestTarget(target, current, true) ? current : undefined;
  }

  function render() {
    const tab = dependencies.activeTab();
    const view = dependencies.view;
    view.clearResults();
    const targets = discoverTestTargets(dependencies.tabs());
    view.setTargets?.(
      targets,
      (target) => {
        const targetTab = dependencies
          .tabs()
          .find((candidate) =>
            target.kind === "exercise"
              ? candidate.id === target.tabId
              : candidate.workspaceId === target.workspaceId && candidate.cargoProject === true,
          );
        return target.kind === "exercise" ? targetTab?.exerciseTestRun : targetTab?.cargoTestRun;
      },
      {
        run: (id) => void runTarget(id),
        cancel: (id) => void cancelTarget(id),
      },
    );

    if (!tab?.exercise && tab?.language === "rust" && tab.cargoProject === true) {
      view.setEmptyGuidance?.("off", false, false);
      const state = dependencies.cargoTestPanelState(dependencies.currentDocument(), tab.cargoTestRun);
      view.setTitle(`Testes Cargo — ${dependencies.tabName(tab)}`);
      view.setStatus(dependencies.cargoTestStatus(state));
      view.setRunHidden(false);
      view.setRunDisabled(
        state.kind === "running" ||
          dependencies.cargoAvailable() !== true ||
          dependencies.runId() !== null ||
          dependencies.runPending(),
      );
      view.setRunText(state.kind === "running" ? "Executando…" : "Executar testes");
      if (state.kind === "completed") {
        for (const failure of state.result.failures) view.appendResult(failure);
      }
      view.setResultsHidden(
        state.kind !== "completed" || (state.kind === "completed" && state.result.failures.length === 0),
      );
      return;
    }

    const state = dependencies.exerciseTestPanelState(
      tab?.exercise?.exercise,
      dependencies.currentDocument(),
      tab?.exerciseTestRun,
    );
    view.setEmptyGuidance?.(
      dependencies.contextualHelpLevel?.() ?? "complete",
      state.kind === "empty",
      dependencies.exerciseBrowseUsed?.() ?? false,
    );
    const language = tab?.exercise ? "ferro-rust" : undefined;
    view.setTitle(tab?.exercise ? `Testes — ${dependencies.tabName(tab)}` : "Testes do projeto");
    view.setStatus(dependencies.exerciseTestStatus(state, language));
    view.setRunHidden(state.kind === "empty" || state.kind === "no-cases");
    view.setRunDisabled(state.kind === "running");
    view.setRunText(state.kind === "running" ? "Executando…" : "Executar casos");
    let resultCount = 0;
    if (state.kind === "completed") {
      for (const failure of state.result.failures) {
        view.appendResult(failure);
        resultCount += 1;
      }
      for (const hint of state.result.hints ?? []) {
        view.appendResult(`Dica: ${hint}`);
        resultCount += 1;
      }
    }
    view.setResultsHidden(state.kind !== "completed" || resultCount === 0);
  }

  async function runExerciseTests(targetTab?: Tab): Promise<void> {
    const tab = targetTab ?? dependencies.activeTab();
    if (!tab?.exercise && tab?.language === "rust" && tab.cargoProject === true) {
      const target = discoverTestTargets(dependencies.tabs()).find(
        (candidate) => candidate.kind === "cargo" && candidate.workspaceId === tab.workspaceId,
      );
      if (target) await runTarget(target.id);
      else await dependencies.runCargoTests?.();
      return;
    }
    if (!tab?.exercise || tab.exercise.exercise.cases <= 0) return;
    const document =
      tab.id === dependencies.activeId() ? dependencies.currentDocument() : dependencies.documentForTab(tab);
    const request: ExerciseTestRequest = {
      tabId: tab.id,
      document,
      generation: (tab.exerciseTestGeneration ?? 0) + 1,
    };
    tab.exerciseTestGeneration = request.generation;
    tab.exerciseTestRun = { source: document, status: "running" };
    render();
    const isCurrent = () => {
      const currentDocument =
        tab.id === dependencies.activeId() ? dependencies.currentDocument() : dependencies.documentForTab(tab);
      return dependencies.isCurrentExerciseTestRequest(
        request,
        {
          tabId: tab.id,
          document: currentDocument,
          generation: tab.exerciseTestGeneration ?? 0,
        },
        dependencies.tabs().includes(tab),
      );
    };
    try {
      const grade = await dependencies.evaluateExercise(tab.exercise, document.toString(), isCurrent);
      if (!isCurrent()) return;
      if (!grade.current) {
        tab.exerciseTestRun = {
          source: document,
          status: "error",
          message: "Esta avaliação foi substituída por outra. Execute os casos novamente.",
        };
        return;
      }
      tab.exerciseTestRun = {
        source: document,
        status: "completed",
        result: {
          total: grade.evaluation.total,
          passed: grade.evaluation.passed,
          failures: grade.evaluation.failures,
          hints: grade.evaluation.hints,
          completed: grade.progress.completed,
        },
      };
    } catch (message) {
      if (isCurrent()) {
        tab.exerciseTestRun = {
          source: document,
          status: "error",
          message: typeof message === "string" ? message : "Não foi possível executar os casos do exercício.",
        };
      }
    } finally {
      render();
    }
  }

  async function runTarget(id: string): Promise<void> {
    const target = discoverTestTargets(dependencies.tabs()).find((candidate) => candidate.id === id);
    if (!target) return;
    if (target.kind === "exercise") {
      const tab = dependencies.tabs().find((candidate) => candidate.id === target.tabId);
      if (!tab?.exercise || tab.exercise.exercise.cases <= 0) return;
      if (tab.exerciseTestRun?.status === "running") return;
      await runExerciseTests(tab);
      return;
    }
    if (
      !dependencies.registerCargoTest ||
      !dependencies.runCargoProjectTest ||
      activeCargoRuns.has(id) ||
      reservedTargets.has(id)
    )
      return;
    if (dependencies.cargoAvailable() !== true) return;
    reservedTargets.add(id);
    try {
      if (!(await dependencies.confirmCargoTest?.(target))) return;
      if (!currentTarget(target)) return;

      let idRun: number;
      try {
        idRun = await dependencies.registerCargoTest();
      } catch (error) {
        setCargoRun(target.workspaceId, {
          source: {},
          status: "error",
          message: `Não foi possível iniciar cargo test: ${String(error)}`,
        });
        render();
        return;
      }
      if (!currentTarget(target)) {
        await dependencies.stopCargoTest?.(idRun);
        return;
      }

      activeCargoRuns.set(id, idRun);
      const generation = (workspaceCargoGenerations.get(target.workspaceId) ?? 0) + 1;
      workspaceCargoGenerations.set(target.workspaceId, generation);
      for (const tab of cargoTabs(target.workspaceId)) tab.cargoTestGeneration = generation;
      setCargoRun(target.workspaceId, { source: {}, status: "running" });
      render();
      try {
        const result = await dependencies.runCargoProjectTest(idRun, target);
        if (!currentTarget({ ...target, generation })) return;
        setCargoRun(target.workspaceId, {
          source: {},
          status: "completed",
          result: {
            status: result.status,
            passed: result.passed,
            failed: result.failed,
            ignored: result.ignored,
            failures: result.failures,
            stdout: result.stdout,
            stderr: result.stderr,
            reason: result.reason,
          },
        });
      } catch (error) {
        if (currentTarget({ ...target, generation })) {
          setCargoRun(target.workspaceId, { source: {}, status: "error", message: String(error) });
        }
      } finally {
        activeCargoRuns.delete(id);
        render();
      }
    } catch (error) {
      setCargoRun(target.workspaceId, {
        source: {},
        status: "error",
        message: `Não foi possível confirmar a execução Cargo: ${String(error)}`,
      });
      render();
    } finally {
      reservedTargets.delete(id);
    }
  }

  async function cancelTarget(id: string): Promise<void> {
    const runId = activeCargoRuns.get(id);
    if (runId === undefined) return;
    await dependencies.stopCargoTest?.(runId);
  }

  async function runAll(): Promise<void> {
    if (runAllActive) return;
    runAllActive = true;
    try {
      for (const target of discoverTestTargets(dependencies.tabs())) {
        if (!currentTarget(target) || activeCargoRuns.has(target.id) || reservedTargets.has(target.id)) continue;
        const targetTab =
          target.kind === "exercise"
            ? dependencies.tabs().find((tab) => tab.id === target.tabId)
            : dependencies.tabs().find((tab) => tab.workspaceId === target.workspaceId && tab.cargoProject);
        if ((target.kind === "exercise" ? targetTab?.exerciseTestRun : targetTab?.cargoTestRun)?.status === "running")
          continue;
        await runTarget(target.id);
      }
    } finally {
      runAllActive = false;
    }
  }

  async function rerunFailed(): Promise<void> {
    for (const target of discoverTestTargets(dependencies.tabs())) {
      const tab = dependencies
        .tabs()
        .find((candidate) =>
          target.kind === "exercise"
            ? candidate.id === target.tabId
            : candidate.workspaceId === target.workspaceId && candidate.cargoProject,
        );
      const run = target.kind === "exercise" ? tab?.exerciseTestRun : tab?.cargoTestRun;
      if (testTargetFailed(target, run)) await runTarget(target.id);
    }
  }

  return { render, runExerciseTests, runTarget, runAll, rerunFailed, cancelTarget };
}
