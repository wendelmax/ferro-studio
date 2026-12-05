import ideTips from "../assets/tips/index.json";
import syntaxTips from "../assets/tips/syntax.json";
import type { IdeTip, SyntaxTip, TipCategory, TipItem } from "./tips-catalog.ts";

const snippetModules = import.meta.glob<string>("../assets/tips/snippets/*.fer", {
  eager: true,
  query: "?raw",
  import: "default",
});

const snippetSources = new Map<string, string>();
for (const [path, source] of Object.entries(snippetModules)) {
  snippetSources.set(path.slice(path.lastIndexOf("/") + 1), source);
}

/** Código-fonte de cada snippet, indexado pelo nome do arquivo em `snippet`. */
export const TIP_SNIPPETS: ReadonlyMap<string, string> = snippetSources;

const ideItems: TipItem[] = (ideTips as Omit<IdeTip, "category">[]).map((tip) => ({
  ...tip,
  category: "ide",
}));

const syntaxItems: TipItem[] = (syntaxTips as Omit<SyntaxTip, "category">[]).map((tip) => ({
  ...tip,
  category: "syntax",
}));

export const TIP_ITEMS: readonly TipItem[] = [...ideItems, ...syntaxItems];

export const TIP_IDS_BY_CATEGORY: Record<TipCategory, readonly string[]> = {
  syntax: syntaxItems.map((tip) => tip.id),
  ide: ideItems.map((tip) => tip.id),
};

if (import.meta.env.DEV) {
  const missing = syntaxItems
    .filter((tip): tip is SyntaxTip => tip.category === "syntax")
    .filter((tip) => !snippetSources.has(tip.snippet));
  if (missing.length > 0) {
    throw new Error(
      `Snippets ausentes para as dicas: ${missing.map((tip) => tip.snippet).join(", ")}`,
    );
  }
}
