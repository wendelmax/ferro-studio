import type { SourceLanguage } from "../files/document-language.ts";

/** Ferro executa na VM; arquivos Rust independentes não são suportados. */
export function canRunSource(language: SourceLanguage, rustcAvailable: boolean | null): boolean {
  void rustcAvailable;
  return language === "ferro-rust";
}

/** Execução nativa do Rust gerado a partir de Ferro, opcional. */
export function canRunAsRust(language: SourceLanguage, rustcAvailable: boolean | null): boolean {
  return language === "ferro-rust" && rustcAvailable === true;
}

export function canDebugSource(language: SourceLanguage): boolean {
  return language === "ferro-rust";
}

export function canFormatSource(
  language: SourceLanguage,
  rustfmtAvailable: boolean | null,
): boolean {
  void rustfmtAvailable;
  return language === "ferro-rust" || language === "markup";
}
