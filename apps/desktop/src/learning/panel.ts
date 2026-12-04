// Painel Aprender: conceitos Ferro escolhidos pelo aluno, com tópico fixado
// por aba e atalho para o exercício de prática.

import { $ } from "../dom";
import { createExerciseProgress } from "../exercise-progress";
import { conceptsForMode, resolveConceptForMode } from "../learning-content";
import type { LearningMode } from "../learning-mode";
import { learningPinForMode, setLearningPin, toggleLearningPin } from "../learning-pins";
import { LEARNING_TRAIL, learningTrailProgress } from "./trail";
import type { Tab } from "../state/tab";
import { mountOwnershipLab, type OwnershipLabHost } from "./ownership-view";

export interface LearningPanelHost {
  activeTab(): Tab | undefined;
  learningMode(): LearningMode;
  /** Abre exercício Ferro pelo identificador do catálogo .fer. */
  openFerroExercise(id: string): Promise<void>;
  /** Abre um exemplo .fer do catálogo pelo nome de arquivo (ex.: `01-ola-variaveis.fer`). */
  openFerroExample?(fileName: string): Promise<void>;
  /** Mostra a trilha de lições na página inicial. */
  openTrail?(): void;
  /** Abre o Laboratório de Ownership em modo expandido no painel. */
  openOwnershipLab?(): void;
  ownership?: OwnershipLabHost;
}

export function mountLearningPanel(host: LearningPanelHost) {
  const ownership = mountOwnershipLab(host.ownership);
  const exerciseProgress = createExerciseProgress();
  let selectedLearningConceptId = "variables";
  let learningPracticeBusy = false;

  function renderLearningPanel() {
    const learningMode = host.learningMode();
    const concepts = conceptsForMode(learningMode);
    const tab = host.activeTab();
    const pinnedConceptId = learningPinForMode(tab?.learningPins, learningMode, concepts.map(({ id }) => id));
    const concept = resolveConceptForMode(learningMode, pinnedConceptId ?? selectedLearningConceptId);

    const trail = learningTrailProgress(LEARNING_TRAIL, exerciseProgress.hasPassed);
    $("learning-trail-count").textContent = trail.status === "empty"
      ? "Sem lições"
      : `${trail.completedStages} de ${trail.totalStages} etapas concluídas`;

    const picker = $<HTMLSelectElement>("learning-concept");
    picker.replaceChildren(...concepts.map((item) => {
      const option = document.createElement("option");
      option.value = item.id;
      option.textContent = item.title;
      return option;
    }));
    picker.value = concept.id;
    const pinButton = $<HTMLButtonElement>("learning-pin");
    const topicPinned = pinnedConceptId === concept.id;
    pinButton.disabled = !tab;
    pinButton.dataset.conceptId = concept.id;
    pinButton.setAttribute("aria-pressed", String(topicPinned));
    pinButton.textContent = topicPinned ? "Desafixar tópico" : "Fixar tópico";
    const practiceButton = $<HTMLButtonElement>("learning-practice-open");
    practiceButton.hidden = concept.practiceFerroExerciseId === undefined;
    practiceButton.disabled = !tab || learningPracticeBusy;
    practiceButton.dataset.exerciseId = concept.practiceFerroExerciseId ?? "";
    $("learning-mode-description").textContent = "Aprenda a linguagem Ferro, pratique com exercícios .fer e acompanhe os exemplos no editor.";
    $("learning-title").textContent = concept.title;
    $("learning-provenance").textContent = topicPinned
      ? "Tópico fixado — escolha manual nesta aba"
      : "Conceito selecionado manualmente";
    $("learning-definition").textContent = concept.definition;
    $("learning-what-changed").textContent = concept.whatChanged;
    $("learning-why-it-matters").textContent = concept.whyItMatters;
    $("learning-practice").textContent = concept.practice;
    $("learning-ferro-example").hidden = false;
    $("learning-ferro-caption").textContent = concept.ferroExample.caption;
    $("learning-ferro-code").textContent = concept.ferroExample.code;

    const ownershipLab = $<HTMLElement>("ownership-lab");
    const showOwnershipLab = learningMode !== "beginner" && concept.id === "ownership";
    ownershipLab.hidden = !showOwnershipLab;
    if (showOwnershipLab) ownership.render();
  }

  $<HTMLSelectElement>("learning-concept").onchange = (event) => {
    const learningMode = host.learningMode();
    selectedLearningConceptId = (event.currentTarget as HTMLSelectElement).value;
    const tab = host.activeTab();
    const availableConceptIds = conceptsForMode(learningMode).map(({ id }) => id);
    if (tab && learningPinForMode(tab.learningPins, learningMode, availableConceptIds)) {
      tab.learningPins = setLearningPin(tab.learningPins, learningMode, selectedLearningConceptId);
    }
    renderLearningPanel();
  };
  $<HTMLButtonElement>("learning-pin").onclick = (event) => {
    const tab = host.activeTab();
    if (!tab) return;
    const learningMode = host.learningMode();
    const button = event.currentTarget as HTMLButtonElement;
    tab.learningPins = toggleLearningPin(tab.learningPins, learningMode, button.dataset.conceptId ?? selectedLearningConceptId);
    renderLearningPanel();
  };
  $<HTMLButtonElement>("learning-practice-open").onclick = async (event) => {
    if (learningPracticeBusy) return;
    const button = event.currentTarget as HTMLButtonElement;
    const exerciseId = button.dataset.exerciseId;
    if (!exerciseId || !host.activeTab()) return;

    learningPracticeBusy = true;
    button.disabled = true;
    const status = $<HTMLElement>("learning-practice-status");
      status.textContent = "Abrindo exercício…";
    try {
      await host.openFerroExercise(exerciseId);
      status.textContent = "Exercício aberto no editor. A abertura não registra progresso.";
    } catch {
      status.textContent = "Não foi possível abrir o exercício. Tente novamente ou use a lista de exercícios.";
    } finally {
      learningPracticeBusy = false;
      renderLearningPanel();
    }
  };

  // A trilha mora na página inicial (Aprender); o painel só leva até ela.
  $<HTMLButtonElement>("learning-trail-next").onclick = () => host.openTrail?.();

  exerciseProgress.subscribe(renderLearningPanel);

  return {
    render: renderLearningPanel,
    /** Seleciona explicitamente um conceito (ex.: ao abrir o Laboratório de Ownership pela Ajuda). */
    selectConcept(id: string) {
      selectedLearningConceptId = id;
      renderLearningPanel();
    },
  };
}
