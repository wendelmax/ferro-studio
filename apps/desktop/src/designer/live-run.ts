/**
 * Executar no canvas (#558, Etapa 2): a tela roda ao vivo dentro do próprio
 * desenho, com os módulos de `apps/shared/designer` (os mesmos do playground)
 * e a sessão de telas do núcleo (`screen_live_*`, a mesma `ScreenRun` do
 * executor e do playground).
 *
 * - Depois de cada edição na marcação ou no código, a tela se refaz sozinha
 *   (com atraso, para não rodar a cada tecla).
 * - Se algo não compila, a última execução boa fica esmaecida e sem
 *   interação, com o erro por cima.
 * - Reiniciar volta ao estado inicial; parar encerra a sessão e os
 *   temporizadores.
 *
 * O fluxo segue o do playground (`runScreen`, `handleScreenStep`,
 * `dispatchScreen`, `renderScreens` e `showPreviewState` em
 * `apps/web-playground/app.mjs`), mas a sessão responde por IPC: as operações
 * entram numa fila, e o resultado de uma execução já substituída é descartado.
 */

import { buildCanvasModel, type DefaultSizes, type DesignNode } from "../../../shared/designer/canvas-model.ts";
import { captureFocus, type LiveEvent, renderLive, restoreFocus } from "../../../shared/designer/live-dom.ts";
import { applySnapshot, type ScreenSnapshot } from "../../../shared/designer/live-tree.ts";
import { createTimers, type TimerClock, timerSpecs } from "../../../shared/designer/timers.ts";
import type { LiveScreenResult, LiveScreenStep } from "../api/designer.ts";
import type { PreviewSize } from "./window-viewport.ts";

/** Atraso entre a última edição e a nova execução, como na prévia do playground. */
export const LIVE_RUN_DELAY_MS = 450;

export type LiveSources = {
  design: string;
  code: string;
  workspaceId: string | null;
  designPath: string | null;
  name: string;
};

export interface LiveScreenApi {
  start: (
    design: string,
    code: string,
    workspaceId: string | null,
    designPath: string | null,
  ) => Promise<LiveScreenResult>;
  dispatch: (id: number, event: LiveEvent) => Promise<LiveScreenResult>;
  open: (parent: number, design: string, code: string) => Promise<LiveScreenResult>;
  close: (id: number, accept: boolean) => Promise<LiveScreenResult>;
  stop: () => Promise<void>;
}

/** Uma janela da pilha: a de cima recebe os eventos. */
export type LiveEntry = {
  session: number;
  tree: DesignNode;
  snapshot: ScreenSnapshot | null;
  timers: ReturnType<typeof createTimers>;
};

export type LiveState = "updating" | "running" | "error" | "closed" | "stopped";

/** O que desenha a execução; sem DOM nos testes. */
export interface LiveView {
  paint: (
    stack: readonly LiveEntry[],
    actions: { dispatch: (entry: LiveEntry, event: LiveEvent) => void; close: (entry: LiveEntry) => void },
  ) => void;
  /** Com erro, a última execução boa fica esmaecida e sem interação, com o erro por cima. */
  showError: (message: string | null) => void;
  state: (state: LiveState) => void;
  clear: () => void;
}

export interface LiveRunDependencies {
  api: LiveScreenApi;
  /** O `.design` e o code-behind da tela ativa (com o que não foi salvo). */
  sources: () => Promise<LiveSources | null>;
  /** Outra tela do projeto, para `Telas.abrir`. */
  screenSources: (name: string) => Promise<{ design: string; code: string } | null>;
  view: LiveView;
  clock: TimerClock;
  setTimeout: (callback: () => void, delay: number) => unknown;
  clearTimeout: (handle: unknown) => void;
  /** Saída de `escreva` e erros da tela, para o console. */
  output: (text: string, error?: boolean) => void;
  setStatus: (message: string, kind?: "error" | "ok") => void;
}

function message(error: unknown): string {
  return String(error).replace(/^Error: /, "");
}

export function createLiveRun(dependencies: LiveRunDependencies) {
  const { api, view } = dependencies;
  let stack: LiveEntry[] = [];
  let generation = 0;
  let timer: unknown = null;
  let active = false;
  let queue: Promise<void> = Promise.resolve();

  /** Uma operação por vez: a sessão responde por IPC, e os eventos não podem se cruzar. */
  function enqueue(operation: () => Promise<void>): Promise<void> {
    const next = queue.then(operation, operation);
    queue = next.catch(() => undefined);
    return next;
  }

  function cancelSchedule() {
    if (timer !== null) dependencies.clearTimeout(timer);
    timer = null;
  }

  function stopTimers() {
    for (const entry of stack) entry.timers.stopAll();
  }

  function screenError(text: string) {
    dependencies.output(`${text}\n`, true);
    dependencies.setStatus(text, "error");
  }

  async function call(request: () => Promise<LiveScreenResult>): Promise<LiveScreenResult> {
    try {
      return await request();
    } catch (error) {
      return { ok: false, error: message(error) };
    }
  }

  function push(opened: LiveScreenResult): LiveEntry | null {
    if (typeof opened.session !== "number" || !opened.tree) return null;
    const entry: LiveEntry = {
      session: opened.session,
      tree: opened.tree,
      snapshot: null,
      timers: createTimers(dependencies.clock, (name) => dispatch(entry, { control: name, event: "AoDisparar" })),
    };
    stack.push(entry);
    return entry;
  }

  /** Guarda o estado novo e atende os pedidos de `Telas` do passo. */
  async function handleStep(entry: LiveEntry, step: LiveScreenStep | undefined, current: number): Promise<void> {
    if (!step) return;
    entry.snapshot = step.snapshot;
    if (step.output) dependencies.output(step.output);
    if (step.open) {
      const name = step.open.screen;
      const sources = await dependencies.screenSources(name);
      if (current !== generation) return;
      if (!sources) {
        screenError(`\`Telas.abrir("${name}")\`: a tela ${name} não foi encontrada na pasta do projeto.`);
        return;
      }
      const opened = await call(() => api.open(entry.session, sources.design, sources.code));
      if (current !== generation) return;
      if (!opened.ok) {
        screenError(opened.error ?? `Não foi possível abrir a tela ${name}.`);
        return;
      }
      const child = push(opened);
      if (child) await handleStep(child, opened.step, current);
    } else if (step.close !== undefined) {
      await closeEntry(entry, step.close, current);
    }
  }

  async function closeEntry(entry: LiveEntry, accept: boolean, current: number): Promise<void> {
    entry.timers.stopAll();
    const closed = await call(() => api.close(entry.session, accept));
    if (current !== generation) return;
    stack = stack.filter((item) => item !== entry);
    if (closed.session === null || closed.session === undefined) return;
    const below = stack.find((item) => item.session === closed.session);
    if (!below) return;
    if (closed.ok) await handleStep(below, closed.step, current);
    else screenError(closed.error ?? "A tela de baixo não recebeu a resposta.");
  }

  function paint() {
    view.paint(stack, {
      dispatch: (entry, event) => void dispatch(entry, event),
      close: (entry) => {
        const current = generation;
        void enqueue(async () => {
          if (current !== generation || !stack.includes(entry)) return;
          await closeEntry(entry, false, current);
          if (current === generation) paint();
        });
      },
    });
    for (const entry of stack) if (entry.snapshot) entry.timers.sync(timerSpecs(entry.tree, entry.snapshot));
    if (stack.length === 0) view.state("closed");
  }

  function dispatch(entry: LiveEntry, event: LiveEvent): Promise<void> {
    const current = generation;
    return enqueue(async () => {
      if (current !== generation || !stack.includes(entry)) return;
      const result = await call(() => api.dispatch(entry.session, event));
      if (current !== generation) return;
      if (result.ok) await handleStep(entry, result.step, current);
      else screenError(result.error ?? "O evento da tela falhou.");
      if (current === generation) paint();
    });
  }

  /** Roda a tela do começo. Se não compila, a última execução boa fica esmaecida com o erro por cima. */
  function start(): Promise<void> {
    cancelSchedule();
    active = true;
    const current = ++generation;
    stopTimers();
    view.state("updating");
    return enqueue(async () => {
      if (current !== generation) return;
      const sources = await dependencies.sources();
      if (current !== generation || !sources) return;
      const started = await call(() =>
        api.start(sources.design, sources.code, sources.workspaceId, sources.designPath),
      );
      if (current !== generation) return;
      if (!started.ok) {
        const text = started.error ?? "A tela não pôde ser executada.";
        view.showError(text);
        view.state("error");
        dependencies.setStatus(`A tela ${sources.name} não compila: ${text}`, "error");
        return;
      }
      stack = [];
      view.showError(null);
      view.state("running");
      const entry = push(started);
      if (entry) await handleStep(entry, started.step, current);
      if (current !== generation) return;
      paint();
    });
  }

  return {
    start,
    /** Refaz a tela pouco depois da última edição. */
    schedule() {
      if (!active) return;
      cancelSchedule();
      view.state("updating");
      timer = dependencies.setTimeout(() => {
        timer = null;
        void start();
      }, LIVE_RUN_DELAY_MS);
    },
    /** Volta para Editar: encerra a sessão, os temporizadores e limpa o palco. */
    stop() {
      if (!active) return;
      active = false;
      cancelSchedule();
      generation++;
      stopTimers();
      stack = [];
      view.showError(null);
      view.clear();
      view.state("stopped");
      // Pela fila: um `start` logo depois não pode ter a sessão nova apagada por este pedido.
      void enqueue(() => api.stop().catch(() => undefined));
    },
    isRunning: () => active,
    /** Janelas abertas agora, para testes. */
    stack: () => stack,
    /** Espera as operações na fila (testes). */
    idle: () => queue,
  };
}

const STATE_TEXT: Record<LiveState, string> = {
  updating: "atualizando…",
  running: "ao vivo",
  error: "com erro",
  closed: "fechada",
  stopped: "",
};

/** Desenha a pilha de janelas no palco do canvas (DOM). */
export function createLiveView(elements: {
  stage: HTMLElement;
  error: HTMLElement;
  state: HTMLElement;
  sizes: () => DefaultSizes;
  images: () => ReadonlyMap<string, string>;
  previewSize: () => PreviewSize | undefined;
}): LiveView {
  const { stage, error, state } = elements;
  return {
    paint(stack, actions) {
      const focus = captureFocus(stage);
      stage.replaceChildren();
      if (stack.length === 0) {
        const empty = document.createElement("p");
        empty.className = "design-live-empty";
        empty.textContent = "A tela foi fechada. Use Reiniciar para abrir de novo.";
        stage.append(empty);
      }
      stack.forEach((entry, index) => {
        const top = index === stack.length - 1;
        const frame = document.createElement("div");
        frame.className = "design-live-window";
        frame.dataset.top = String(top);
        frame.style.setProperty("--design-live-offset", `${index * 24}px`);
        if (!top) frame.inert = true;
        const title = document.createElement("div");
        title.className = "design-live-title";
        const caption = document.createElement("span");
        caption.textContent = String(entry.snapshot?.janela?.titulo ?? "") || "Tela";
        const close = document.createElement("button");
        close.type = "button";
        close.className = "design-live-close";
        close.textContent = "×";
        close.setAttribute("aria-label", `Fechar ${caption.textContent}`);
        close.addEventListener("click", () => actions.close(entry));
        title.append(caption, close);
        const body = document.createElement("div");
        body.className = "design-live-body";
        const live = entry.snapshot ? applySnapshot(entry.tree, entry.snapshot) : entry.tree;
        body.append(
          renderLive(
            buildCanvasModel(live, elements.sizes(), false, null, elements.images(), elements.previewSize()),
            (event) => actions.dispatch(entry, event),
          ),
        );
        frame.append(title, body);
        stage.append(frame);
      });
      restoreFocus(stage, focus);
    },
    showError(text) {
      error.hidden = !text;
      error.textContent = text ?? "";
      stage.dataset.stale = String(Boolean(text));
      stage.inert = Boolean(text);
    },
    state(next) {
      state.textContent = STATE_TEXT[next];
      state.dataset.tone = next === "error" ? "error" : next === "running" ? "ok" : "info";
    },
    clear() {
      stage.replaceChildren();
    },
  };
}
