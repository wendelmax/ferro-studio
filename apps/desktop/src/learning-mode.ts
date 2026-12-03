/** Visão do painel Aprender determinada pelo tipo de arquivo aberto. */
export type LearningMode = "beginner" | "ferro" | "bridge" | "rust";

export function learningModeFor(language: string | undefined): LearningMode {
  return language === "rust" ? "rust" : "ferro";
}
