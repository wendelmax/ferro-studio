/**
 * Visão do painel Aprender e da prévia Rust. Não é mais uma escolha do usuário:
 * vem do arquivo aberto e de a prévia Rust estar aberta (botão Rust).
 * - `bridge`: `.fer` com a prévia Rust aberta (Ferro ao lado do Rust gerado);
 * - `rust`: arquivo `.rs`;
 * - `beginner`: `.fer` sem a prévia.
 */
export type LearningMode = "beginner" | "bridge" | "rust";

/** A visão para o arquivo de `language`, com a prévia Rust aberta ou não. */
export function learningModeFor(rustPreviewOpen: boolean, language: string | undefined): LearningMode {
  if (language === "rust") return "rust";
  return rustPreviewOpen ? "bridge" : "beginner";
}

const PREVIEW_KEY = "ferro.previaRust";
/** Chave antiga do seletor de modos: quem usava a Ponte abre com a prévia. */
const LEGACY_MODE_KEY = "ferro.learningMode";

type StorageReader = Pick<Storage, "getItem">;
type StorageWriter = Pick<Storage, "setItem">;

/** Se a prévia Rust estava aberta da última vez. */
export function loadRustPreviewOpen(storage?: StorageReader): boolean {
  try {
    const source = storage ?? globalThis.localStorage;
    const saved = source.getItem(PREVIEW_KEY);
    if (saved !== null) return saved === "aberta";
    return source.getItem(LEGACY_MODE_KEY) === "bridge";
  } catch {
    return false;
  }
}

export function saveRustPreviewOpen(open: boolean, storage?: StorageWriter): boolean {
  try {
    (storage ?? globalThis.localStorage).setItem(PREVIEW_KEY, open ? "aberta" : "fechada");
    return true;
  } catch {
    return false;
  }
}
