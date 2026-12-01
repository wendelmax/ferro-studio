// Página inicial (como a janela de início do Visual Studio): "Começar" com
// recentes e ações para criar ou abrir, "Aprender" com a trilha de lições e
// "Exemplos" com o catálogo. A barra de lição acompanha o editor enquanto uma
// lição da trilha está aberta, com Verificar, Dica e Próxima lição.

import { $ } from "../dom";
import { createExerciseProgress } from "../exercise-progress";
import type { Tab } from "../state/tab";
import { continueLesson, findLesson, flatLessons, lessonLabel, nextLesson, type Lesson } from "./lessons";
import { nextHomeView, type HomeView } from "./home-view-state";
import type { LearningStore } from "./progress-store";
import { LEARNING_TRAIL } from "./trail";

export type { HomeView } from "./home-view-state";

export interface StartPageDependencies {
  store: LearningStore;
  activateHome: () => void;
  openLesson: (id: string) => Promise<unknown>;
  openExample: (fileName: string) => Promise<void>;
  openConcepts: () => void;
  openOwnershipLab: () => void;
  setStatus: (message: string, kind?: "error" | "ok") => void;
}

export function mountStartPage(dependencies: StartPageDependencies) {
  const lessons = flatLessons(LEARNING_TRAIL);
  const progress = createExerciseProgress();
  const passed = (id: string) => progress.hasPassed(`ferro:${id}`);
  const expandedStages = new Set<string>();
  let opening = false;

  function showView(view: HomeView, focus = false) {
    for (const button of document.querySelectorAll<HTMLButtonElement>("[data-home-view]")) {
      const selected = button.dataset.homeView === view;
      button.setAttribute("aria-selected", String(selected));
      button.tabIndex = selected ? 0 : -1;
      if (selected && focus) button.focus();
    }
    $("home-start").hidden = view !== "start";
    $("home-learn").hidden = view !== "learn";
    $("home-examples").hidden = view !== "examples";
  }

  async function openLesson(lesson: Lesson) {
    if (opening) return;
    opening = true;
    try {
      dependencies.store.setCurrentLesson(lesson.id);
      await dependencies.openLesson(lesson.id);
    } catch {
      dependencies.setStatus(`Não foi possível abrir a lição “${lesson.title}”.`, "error");
    } finally {
      opening = false;
    }
  }

  function lessonButton(lesson: Lesson, current: Lesson | undefined) {
    const done = passed(lesson.id);
    const item = document.createElement("li");
    const button = document.createElement("button");
    button.type = "button";
    button.className = "learn-lesson";
    button.dataset.lessonId = lesson.id;
    if (done) button.classList.add("is-complete");
    if (lesson === current) {
      button.classList.add("is-current");
      button.setAttribute("aria-current", "step");
    }
    const marker = document.createElement("span");
    marker.className = "learn-lesson-marker";
    marker.setAttribute("aria-hidden", "true");
    marker.textContent = done ? "✓" : String(lesson.index + 1);
    const title = document.createElement("span");
    title.className = "learn-lesson-title";
    title.textContent = lesson.title;
    const state = document.createElement("small");
    state.textContent = done ? "Concluída" : lesson === current ? "Continuar" : "";
    button.append(marker, title, state);
    button.title = done ? `Refazer a lição “${lesson.title}”` : `Abrir a lição “${lesson.title}”`;
    button.onclick = () => void openLesson(lesson);
    item.append(button);
    return item;
  }

  function renderTrail(current: Lesson | undefined) {
    const list = $<HTMLOListElement>("learn-trail");
    list.replaceChildren(...LEARNING_TRAIL.map((stage, stageNumber) => {
      const stageLessons = lessons.filter((lesson) => lesson.stage === stage);
      const completed = stageLessons.filter((lesson) => passed(lesson.id)).length;
      const isCurrent = current?.stage === stage;
      const item = document.createElement("li");
      item.className = "learn-stage";
      if (stageLessons.length > 0 && completed === stageLessons.length) item.classList.add("is-complete");
      if (isCurrent) item.classList.add("is-current");
      const details = document.createElement("details");
      details.open = expandedStages.has(stage.id) || (isCurrent && !expandedStages.has(`-${stage.id}`));
      details.ontoggle = () => {
        expandedStages.delete(stage.id);
        expandedStages.delete(`-${stage.id}`);
        expandedStages.add(details.open ? stage.id : `-${stage.id}`);
      };
      const summary = document.createElement("summary");
      const number = document.createElement("span");
      number.className = "learn-stage-number";
      number.textContent = completed === stageLessons.length && stageLessons.length > 0 ? "✓" : String(stageNumber + 1);
      const copy = document.createElement("span");
      copy.className = "learn-stage-copy";
      const title = document.createElement("strong");
      title.textContent = stage.title;
      const description = document.createElement("small");
      description.textContent = stage.description;
      copy.append(title, description);
      const count = document.createElement("span");
      count.className = "learn-stage-count";
      count.textContent = `${completed}/${stageLessons.length}`;
      summary.append(number, copy, count);
      const lessonList = document.createElement("ol");
      lessonList.className = "learn-lessons";
      lessonList.append(...stageLessons.map((lesson) => lessonButton(lesson, current)));
      const extras = document.createElement("div");
      extras.className = "learn-stage-extras";
      const label = document.createElement("small");
      label.textContent = "Exemplos:";
      extras.append(label);
      for (const fileName of stage.examplePaths) {
        const example = document.createElement("button");
        example.type = "button";
        example.className = "learn-chip";
        example.textContent = fileName.replace(/^\d+-/, "").replace(/\.fer$/, "").replaceAll("-", " ");
        example.title = `Abrir o exemplo ${fileName}`;
        example.onclick = () => {
          void dependencies.openExample(fileName).catch(() =>
            dependencies.setStatus(`Não foi possível abrir o exemplo ${fileName}.`, "error"));
        };
        extras.append(example);
      }
      if (stage.id === "ownership") {
        const lab = document.createElement("button");
        lab.type = "button";
        lab.className = "learn-chip learn-chip-lab";
        lab.textContent = "Laboratório de Ownership";
        lab.onclick = () => dependencies.openOwnershipLab();
        extras.append(lab);
      }
      details.append(summary, lessonList, extras);
      item.append(details);
      return item;
    }));
  }

  function render() {
    const current = continueLesson(lessons, dependencies.store.currentLesson(), passed);
    const done = lessons.filter((lesson) => passed(lesson.id)).length;
    const total = lessons.length;
    const started = done > 0 || dependencies.store.currentLesson() !== null;
    const percent = total ? Math.round((done / total) * 100) : 0;

    $("learn-progress-bar").style.width = `${percent}%`;
    $("learn-progress-bar").parentElement?.setAttribute("aria-valuenow", String(percent));
    $("learn-progress-label").textContent = `${done} de ${total} lições concluídas`;
    const continueButton = $<HTMLButtonElement>("learn-continue");
    if (current) {
      $("learn-continue-kicker").textContent = started ? "Continue de onde parou" : "Sua trilha";
      $("learn-continue-title").textContent = current.title;
      $("learn-continue-detail").textContent = lessonLabel(current, total);
      continueButton.textContent = started ? "Continuar" : "Começar";
      continueButton.disabled = false;
    } else {
      $("learn-continue-kicker").textContent = "Parabéns";
      $("learn-continue-title").textContent = total ? "Trilha concluída!" : "A trilha ainda não tem lições";
      $("learn-continue-detail").textContent = total
        ? "Você resolveu todas as lições. Refaça qualquer uma ou explore os exemplos."
        : "";
      continueButton.textContent = "Concluída";
      continueButton.disabled = true;
    }
    continueButton.dataset.lessonId = current?.id ?? "";

    $("home-continue-title").textContent = current && started ? "Continuar aprendendo" : "Aprender a programar";
    $("home-continue-detail").textContent = current && started
      ? `${current.title} · ${done} de ${total} lições`
      : current ? "Trilha com lições, desafios e exemplos." : "Trilha concluída. Explore os exemplos.";

    renderTrail(current);
  }

  for (const button of document.querySelectorAll<HTMLButtonElement>("[data-home-view]")) {
    button.onclick = () => {
      const view = button.dataset.homeView;
      if (view === "start" || view === "learn" || view === "examples") showView(view);
    };
    button.onkeydown = (event) => {
      if (event.key !== "ArrowLeft" && event.key !== "ArrowRight") return;
      event.preventDefault();
      const view = button.dataset.homeView;
      if (view === "start" || view === "learn" || view === "examples") {
        showView(nextHomeView(view, event.key === "ArrowRight" ? "right" : "left"), true);
      }
    };
  }
  $<HTMLButtonElement>("learn-continue").onclick = () => {
    const lesson = findLesson(lessons, $<HTMLButtonElement>("learn-continue").dataset.lessonId);
    if (lesson) void openLesson(lesson);
  };
  $<HTMLButtonElement>("home-continue-learning").onclick = () => showView("learn", true);
  $<HTMLButtonElement>("learn-concepts").onclick = dependencies.openConcepts;

  progress.subscribe(render);
  dependencies.store.subscribe(render);
  showView("start");
  render();

  return {
    render,
    lessons,
    passed,
    openLesson,
    /** Mostra a página inicial numa das vistas. */
    show(view: HomeView) {
      dependencies.activateHome();
      showView(view);
    },
  };
}

export interface LessonBarDependencies {
  activeTab: () => Tab | undefined;
  lessons: readonly Lesson[];
  passed: (id: string) => boolean;
  store: LearningStore;
  openLesson: (lesson: Lesson) => Promise<void>;
  runChecks: () => void;
  showTrail: () => void;
  setStatus: (message: string, kind?: "error" | "ok") => void;
}

/** Barra acima do editor enquanto a aba ativa é uma lição da trilha. */
export function mountLessonBar(dependencies: LessonBarDependencies) {
  const bar = $("lesson-bar");
  const progress = createExerciseProgress();
  let shownLesson: string | null = null;
  let wasPassed = false;
  let hintIndex = 0;

  const activeLesson = () => findLesson(dependencies.lessons, dependencies.activeTab()?.exercise?.ferro?.id);

  function render() {
    const lesson = activeLesson();
    bar.hidden = !lesson;
    if (!lesson) {
      shownLesson = null;
      return;
    }
    const done = dependencies.passed(lesson.id);
    if (shownLesson !== lesson.id) {
      shownLesson = lesson.id;
      wasPassed = done;
      hintIndex = 0;
      $("lesson-bar-status").textContent = done
        ? "✓ Lição concluída. Siga para a próxima quando quiser."
        : "Desafio: resolva o enunciado no comentário e clique em Verificar.";
      dependencies.store.setCurrentLesson(lesson.id);
    } else if (done && !wasPassed) {
      wasPassed = true;
      $("lesson-bar-status").textContent = "✓ Lição concluída! Todos os casos passaram.";
      dependencies.setStatus(`Lição “${lesson.title}” concluída.`, "ok");
    }
    const next = nextLesson(dependencies.lessons, lesson.id);
    bar.classList.toggle("is-complete", done);
    $("lesson-bar-position").textContent = lessonLabel(lesson, dependencies.lessons.length);
    $("lesson-bar-title").textContent = lesson.title;
    const hints = dependencies.activeTab()?.exercise?.ferro?.hints ?? [];
    $<HTMLButtonElement>("lesson-bar-hint").disabled = hints.length === 0;
    const nextButton = $<HTMLButtonElement>("lesson-bar-next");
    nextButton.classList.toggle("primary", done);
    $<HTMLButtonElement>("lesson-bar-check").classList.toggle("primary", !done);
    if (next) {
      nextButton.textContent = "Próxima lição ›";
      nextButton.title = `Abrir a próxima lição: ${next.title}`;
    } else {
      nextButton.textContent = done ? "Ver a trilha" : "Última lição";
      nextButton.title = done ? "Você chegou ao fim da trilha" : "Esta é a última lição da trilha";
    }
    nextButton.disabled = !next && !done;
  }

  $<HTMLButtonElement>("lesson-bar-check").onclick = () => dependencies.runChecks();
  $<HTMLButtonElement>("lesson-bar-trail").onclick = () => dependencies.showTrail();
  $<HTMLButtonElement>("lesson-bar-hint").onclick = () => {
    const hints = dependencies.activeTab()?.exercise?.ferro?.hints ?? [];
    if (!hints.length) return;
    const hint = hints[hintIndex % hints.length];
    $("lesson-bar-status").textContent = hints.length > 1
      ? `Dica ${(hintIndex % hints.length) + 1} de ${hints.length}: ${hint}`
      : `Dica: ${hint}`;
    hintIndex += 1;
  };
  $<HTMLButtonElement>("lesson-bar-next").onclick = () => {
    const lesson = activeLesson();
    if (!lesson) return;
    const next = nextLesson(dependencies.lessons, lesson.id);
    if (next) void dependencies.openLesson(next);
    else dependencies.showTrail();
  };

  progress.subscribe(render);
  return { render };
}
