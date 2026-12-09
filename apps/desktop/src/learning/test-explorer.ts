import type { Tab } from "../state/tab.ts";
import type { CargoTestRun, ExerciseTestRun } from "./exercise-test-panel.ts";

export type ExerciseTestTarget = {
  id: string;
  kind: "exercise";
  tabId: number;
  document: object;
  generation: number;
  name: string;
};

export type CargoTestTarget = {
  id: string;
  kind: "cargo";
  workspaceId: string;
  workspacePath: string;
  generation: number;
  name: string;
};

export type TestTarget = ExerciseTestTarget | CargoTestTarget;
export type TestTargetRun = ExerciseTestRun | CargoTestRun;

export function testTargetFailed(_target: TestTarget, run: TestTargetRun | undefined): boolean {
  if (!run) return false;
  if (run.status === "error") return true;
  if (run.status !== "completed") return false;
  if ("status" in run.result) return run.result.status !== "passed";
  return run.result.failures.length > 0;
}

export function discoverTestTargets(tabs: Tab[]): TestTarget[] {
  const targets: TestTarget[] = [];
  const cargoWorkspaces = new Set<string>();

  for (const tab of tabs) {
    if (tab.exercise && tab.exercise.exercise.cases > 0) {
      targets.push({
        id: `exercise:${tab.id}`,
        kind: "exercise",
        tabId: tab.id,
        document: tab.state.doc,
        generation: tab.exerciseTestGeneration ?? 0,
        name: tab.exercise.name,
      });
      continue;
    }

    if (
      tab.language === "rust" &&
      tab.cargoProject === true &&
      tab.workspaceId &&
      tab.workspacePath &&
      !cargoWorkspaces.has(tab.workspaceId)
    ) {
      cargoWorkspaces.add(tab.workspaceId);
      targets.push({
        id: `cargo:${tab.workspaceId}`,
        kind: "cargo",
        workspaceId: tab.workspaceId,
        workspacePath: tab.workspacePath,
        generation: tab.cargoTestGeneration ?? 0,
        name: tab.cargoTarget?.packageName ?? `Cargo — ${tab.workspacePath}`,
      });
    }
  }

  return targets;
}

export function isCurrentTestTarget(target: TestTarget, current: TestTarget | undefined, exists: boolean): boolean {
  if (!exists || !current || target.id !== current.id || target.kind !== current.kind) return false;
  if (target.generation !== current.generation) return false;
  return target.kind !== "exercise" || (current.kind === "exercise" && target.document === current.document);
}
