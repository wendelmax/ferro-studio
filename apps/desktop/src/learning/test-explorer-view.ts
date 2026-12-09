import type { TestTarget, TestTargetRun } from "./test-explorer.ts";

export interface TestTargetActions {
  run: (id: string) => void;
  cancel: (id: string) => void;
}

function statusText(kind: TestTarget["kind"], run: TestTargetRun | undefined, cargoAvailable: boolean | null): string {
  if (run?.status === "running") return "Executando…";
  if (run?.status === "error") return run.message;
  if (run?.status === "completed") {
    if ("total" in run.result) {
      return `${run.result.passed} de ${run.result.total} casos aprovados`;
    }
    const { status, passed, failed, ignored, reason } = run.result;
    if (status === "passed") return `${passed} teste(s) aprovado(s)${ignored ? `, ${ignored} ignorado(s)` : ""}`;
    if (status === "failed")
      return `${passed} aprovado(s), ${failed} falhou(aram)${ignored ? `, ${ignored} ignorado(s)` : ""}`;
    if (status === "build_error") return "Falha ao compilar antes de executar os testes Cargo.";
    if (status === "cancelled") return "Execução Cargo cancelada.";
    return `Execução Cargo interrompida (${reason === "time" ? "tempo limite" : "limite de saída"}).`;
  }
  if (kind === "cargo" && cargoAvailable === false)
    return "Cargo não está disponível. Instale Rust e Cargo para executar.";
  if (kind === "cargo" && cargoAvailable === null) return "Verificando disponibilidade do Cargo…";
  return "Pronto para executar.";
}

/** Renderiza alvos e estados sem trocar os botões semânticos e navegáveis por teclado. */
export function renderTestTargetList(
  list: HTMLUListElement,
  targets: TestTarget[],
  runFor: (target: TestTarget) => TestTargetRun | undefined,
  cargoAvailable: boolean | null,
  actions: TestTargetActions,
): void {
  list.replaceChildren();
  list.hidden = targets.length === 0;
  for (const target of targets) {
    const runState = runFor(target);
    const item = document.createElement("li");
    item.className = "tests-target";
    const label = document.createElement("span");
    label.textContent = `${target.kind === "exercise" ? "Exercício" : "Cargo"}: ${target.name}`;
    const status = document.createElement("span");
    status.setAttribute("role", runState?.status === "error" ? "alert" : "status");
    status.textContent = statusText(target.kind, runState, cargoAvailable);
    const running = runState?.status === "running";
    const runButton = document.createElement("button");
    runButton.type = "button";
    runButton.textContent = running ? "Executando…" : "Executar";
    runButton.disabled = running || (target.kind === "cargo" && cargoAvailable !== true);
    runButton.setAttribute("aria-label", `Executar testes: ${target.name}`);
    runButton.onclick = () => actions.run(target.id);
    item.append(label, status, runButton);

    if (target.kind === "cargo" && running) {
      const cancelButton = document.createElement("button");
      cancelButton.type = "button";
      cancelButton.textContent = "Cancelar";
      cancelButton.setAttribute("aria-label", `Cancelar testes: ${target.name}`);
      cancelButton.onclick = () => actions.cancel(target.id);
      item.append(cancelButton);
    }

    if (runState?.status === "completed" && target.kind === "cargo" && "status" in runState.result) {
      const details = document.createElement("details");
      const summary = document.createElement("summary");
      summary.textContent =
        runState.result.status === "failed" || runState.result.status === "build_error"
          ? "Detalhes da falha"
          : "Saída do cargo test";
      details.append(summary);
      if (runState.result.failures.length > 0) {
        const failures = document.createElement("ul");
        failures.setAttribute("aria-label", "Falhas do cargo test");
        for (const failure of runState.result.failures) {
          const failureItem = document.createElement("li");
          failureItem.textContent = failure;
          failures.append(failureItem);
        }
        details.append(failures);
      }
      const output = document.createElement("pre");
      output.textContent = [runState.result.stdout, runState.result.stderr].filter(Boolean).join("\n");
      details.append(output);
      item.append(details);
    }
    list.append(item);
  }
}
