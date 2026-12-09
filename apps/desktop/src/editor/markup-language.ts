// Edição da marcação dos projetos desktop FERRO: realce do pseudo-XAML e
// sugestões do esquema para os arquivos .design.

import {
  type Completion,
  type CompletionContext,
  type CompletionResult,
  snippetCompletion,
} from "@codemirror/autocomplete";
import { LanguageSupport, StreamLanguage, type StringStream } from "@codemirror/language";
import type { DesignElementInfo, DesignSchema } from "../api.ts";

interface MarkupState {
  inTag: boolean;
  expectTagName: boolean;
  inComment: boolean;
  quote: string | null;
}

function readComment(stream: StringStream, state: MarkupState): string {
  if (stream.skipTo("-->")) {
    stream.match("-->");
    state.inComment = false;
  } else {
    stream.skipToEnd();
  }
  return "comment";
}

/** Valor de atributo: texto comum, entidades e vínculos `{dados.campo}`. */
function readValue(stream: StringStream, state: MarkupState): string {
  const quote = state.quote as string;
  if (stream.peek() === quote) {
    stream.next();
    state.quote = null;
    return "attributeValue";
  }
  if (stream.match(/^\\[{}]/)) return "attributeValue";
  if (stream.peek() === "{") {
    stream.next();
    while (!stream.eol() && stream.peek() !== "}" && stream.peek() !== quote) stream.next();
    if (stream.peek() === "}") stream.next();
    return "string.special";
  }
  if (stream.match(/^&[a-z]+;/)) return "character";
  while (!stream.eol()) {
    const next = stream.peek();
    if (next === quote || next === "{" || next === "&" || next === "\\") break;
    stream.next();
  }
  if (stream.current() === "") stream.next();
  return "attributeValue";
}

export const markupStreamParser = {
  name: "ferro-markup",
  startState: (): MarkupState => ({ inTag: false, expectTagName: false, inComment: false, quote: null }),
  copyState: (state: MarkupState): MarkupState => ({ ...state }),
  token(stream: StringStream, state: MarkupState): string | null {
    if (state.inComment) return readComment(stream, state);
    if (state.quote) return readValue(stream, state);
    if (!state.inTag) {
      if (stream.match("<!--")) {
        state.inComment = true;
        return readComment(stream, state);
      }
      if (stream.match(/^<\/?/)) {
        state.inTag = true;
        state.expectTagName = true;
        return "angleBracket";
      }
      if (stream.match(/^&[a-z]+;/)) return "character";
      stream.eatWhile(/[^<&]/);
      if (stream.current() === "") stream.next();
      return null;
    }
    if (stream.eatSpace()) return null;
    if (stream.match(/^\/?>/)) {
      state.inTag = false;
      return "angleBracket";
    }
    if (stream.match(/^[\p{L}_][\p{L}\p{N}_.:-]*/u)) {
      if (state.expectTagName) {
        state.expectTagName = false;
        return "tagName";
      }
      return "attributeName";
    }
    if (stream.eat("=")) return "operator";
    const quote = stream.next();
    if (quote === '"' || quote === "'") {
      state.quote = quote;
      return "attributeValue";
    }
    return "invalid";
  },
  languageData: {
    commentTokens: { block: { open: "<!--", close: "-->" } },
    closeBrackets: { brackets: ['"', "'"] },
  },
};

const markupLanguage = StreamLanguage.define(markupStreamParser);

function snippetValue(element: DesignElementInfo, name: string): string {
  const attribute = element.attributes.find((candidate) => candidate.name === name);
  if (!attribute) return "";
  switch (attribute.type) {
    case "name":
      return element.name === "Janela"
        ? "MinhaJanela"
        : `${element.name[0].toLocaleLowerCase()}${element.name.slice(1)}`;
    case "integer":
      return String(attribute.min ?? 0);
    case "bool":
      return "verdadeiro";
    case "choice":
      return attribute.choices[0] ?? "";
    default:
      return "";
  }
}

function elementSnippet(element: DesignElementInfo): string {
  const suggested = element.attributes.filter((attribute) => attribute.required || attribute.name === "Nome");
  const attributes = suggested.map((attribute, index) => {
    const value = snippetValue(element, attribute.name);
    return `${attribute.name}="\${${index + 1}:${value}}"`;
  });
  const body = attributes.length ? ` ${attributes.join(" ")}` : "";
  return `${element.name}${body} />`;
}

function typeLabel(element: DesignElementInfo): string {
  return element.label || element.name;
}

function tagCompletions(schema: DesignSchema, query: string, includeWindow: boolean): Completion[] {
  const elements = [...(includeWindow ? [schema.window] : []), ...schema.elements];
  return elements
    .filter((element) => element.name.toLocaleLowerCase().startsWith(query.toLocaleLowerCase()))
    .map((element) => {
      const required = element.attributes.filter((attribute) => attribute.required);
      const requiredNames = required.map((attribute) => attribute.name);
      const hasCodeName = element.attributes.some((attribute) => attribute.name === "Nome" && !attribute.required);
      const info = required.length
        ? `Atributos obrigatórios: ${requiredNames.join(", ")}. ${required
            .map((attribute) => `${attribute.name}: ${attribute.description}`)
            .join(" ")}`
        : element.description;
      const details = [
        typeLabel(element),
        requiredNames.length ? `obrigatório: ${requiredNames.join(", ")}` : null,
        hasCodeName ? "Nome para code-behind" : null,
      ]
        .filter((detail): detail is string => detail !== null)
        .join(" · ");
      return snippetCompletion(elementSnippet(element), {
        label: element.name,
        type: element.category === "container" ? "class" : "type",
        detail: details,
        info: `${info}${hasCodeName ? " Informe Nome para acessar este componente pelo código da tela." : ""}`,
      });
    });
}

function attributeCompletions(
  element: DesignElementInfo,
  source: string,
  tagStart: number,
  query: string,
): Completion[] {
  const tagSource = source.slice(tagStart, source.length);
  const present = new Set(
    [...tagSource.matchAll(/(?:^|\s)([\p{L}_][\p{L}\p{N}_-]*)\s*=/gu)].map((match) => match[1]),
  );
  return element.attributes
    .filter(
      (attribute) =>
        !present.has(attribute.name) && attribute.name.toLocaleLowerCase().startsWith(query.toLocaleLowerCase()),
    )
    .map((attribute) => {
      const detail = attribute.required
        ? "Obrigatório"
        : attribute.name === "Nome"
          ? "Acesso no code-behind"
          : "Opcional";
      const info =
        attribute.name === "Nome"
          ? `${attribute.description} Necessário para acessar o componente pelo código da tela.`
          : attribute.description;
      return snippetCompletion(`${attribute.name}="\${1:}"`, {
        label: attribute.name,
        type: "property",
        detail: `${detail} · ${attribute.type}`,
        info,
        boost: attribute.required ? 20 : attribute.name === "Nome" ? 15 : 0,
      });
    });
}

/** Sugestões estruturais e de atributos para a marcação `.design`. */
export function completeMarkup(context: CompletionContext, schema: DesignSchema): CompletionResult | null {
  const source = context.state.doc.toString();
  const before = source.slice(0, context.pos);
  if (before.lastIndexOf("<!--") > before.lastIndexOf("-->")) return null;
  const tagStart = before.lastIndexOf("<");
  if (tagStart < 0 || before.lastIndexOf(">") > tagStart) return null;
  const tagSource = before.slice(tagStart);
  const includeWindow = !/<Janela(?:\s|>)/u.test(before.slice(0, tagStart));
  if (/^<\s*[!/]/u.test(tagSource)) return null;

  const openTag = /^<\s*([\p{L}_][\p{L}\p{N}_.:-]*)([\s\S]*)$/u.exec(tagSource);
  if (!openTag) {
    const tagPrefix = /^<\s*([\p{L}_][\p{L}\p{N}_.:-]*)?$/u.exec(tagSource);
    if (!tagPrefix) return null;
    const query = tagPrefix[1] ?? "";
    return {
      from: context.pos - query.length,
      options: tagCompletions(schema, query, includeWindow),
      validFor: /^[\p{L}\p{N}_.:-]*$/u,
    };
  }

  const tagName = openTag[1];
  const attributesSource = openTag[2];
  if (attributesSource.trim() === "") {
    return {
      from: context.pos - tagName.length,
      options: tagCompletions(schema, tagName, includeWindow),
      validFor: /^[\p{L}\p{N}_.:-]*$/u,
    };
  }
  const quotes = attributesSource.match(/["']/g) ?? [];
  if (quotes.length % 2 !== 0) return null;
  const element = [schema.window, ...schema.elements].find((candidate) => candidate.name === tagName);
  if (!element) return null;
  const attributePrefix = /(?:^|\s)([\p{L}_][\p{L}\p{N}_-]*)?$/u.exec(attributesSource);
  if (!attributePrefix) return null;
  const query = attributePrefix[1] ?? "";
  return {
    from: context.pos - query.length,
    options: attributeCompletions(element, before, tagStart, query),
    validFor: /^[\p{L}\p{N}_-]*$/u,
  };
}

/** Linguagem CodeMirror dos arquivos .design e .projeto. */
export function markup(
  completions?: (context: CompletionContext) => CompletionResult | Promise<CompletionResult | null> | null,
): LanguageSupport {
  return new LanguageSupport(
    markupLanguage,
    completions ? [markupLanguage.data.of({ autocomplete: completions })] : [],
  );
}
