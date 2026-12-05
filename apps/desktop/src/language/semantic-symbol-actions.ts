import type { SourceLanguage } from "../files/document-language.ts";

export type SemanticSymbolLanguage = Extract<SourceLanguage, "ferro-rust">;

export function semanticSymbolLanguage(language: SourceLanguage): SemanticSymbolLanguage | null {
  return language === "ferro-rust" ? language : null;
}
