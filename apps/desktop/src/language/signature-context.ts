export interface CallContext {
  /** Unqualified or dot/namespace-qualified callable name. */
  name: string;
  /** UTF-16 start of `name` in the document. */
  from: number;
  /** UTF-16 position of the opening parenthesis. */
  open: number;
  /** Zero-based argument currently being entered. */
  argument: number;
}

type Scope = { delimiter: "(" | "[" | "{"; call: CallContext | null };

const NOT_CALL = new Set(["se", "senao", "enquanto", "para", "funcao", "escolha", "caso"]);

function callBefore(source: string, open: number): CallContext | null {
  const before = source.slice(0, open);
  const match = /([\p{L}_][\p{L}\p{N}_]*(?:(?:\.|::)[\p{L}_][\p{L}\p{N}_]*)*)\s*$/u.exec(before);
  if (!match || NOT_CALL.has(match[1])) return null;
  return { name: match[1], from: match.index, open, argument: 0 };
}

/** Finds the innermost call containing `position`, skipping strings and comments. */
export function callContextAt(source: string, position: number): CallContext | null {
  const limit = Math.max(0, Math.min(position, source.length));
  const scopes: Scope[] = [];
  let quote: "'" | '"' | null = null;
  let escaped = false;
  let lineComment = false;
  let blockComment = false;

  for (let i = 0; i < limit; i++) {
    const ch = source[i];
    const next = source[i + 1];
    if (lineComment) {
      if (ch === "\n" || ch === "\r") lineComment = false;
      else continue;
    }
    if (blockComment) {
      if (ch === "*" && next === "/") {
        blockComment = false;
        i++;
      }
      continue;
    }
    if (quote) {
      if (escaped) escaped = false;
      else if (ch === "\\") escaped = true;
      else if (ch === quote) quote = null;
      continue;
    }
    if (ch === "/" && next === "/") {
      lineComment = true;
      i++;
    } else if (ch === "/" && next === "*") {
      blockComment = true;
      i++;
    } else if (ch === '"' || ch === "'") {
      quote = ch;
    } else if (ch === "(") {
      scopes.push({ delimiter: ch, call: callBefore(source, i) });
    } else if (ch === "[" || ch === "{") {
      scopes.push({ delimiter: ch, call: null });
    } else if (ch === ")" || ch === "]" || ch === "}") {
      const expected = ch === ")" ? "(" : ch === "]" ? "[" : "{";
      if (scopes[scopes.length - 1]?.delimiter === expected) scopes.pop();
    } else if (ch === ",") {
      const top = scopes[scopes.length - 1];
      if (top?.call) top.call.argument++;
    }
  }

  if (quote || lineComment || blockComment) return null;
  for (let i = scopes.length - 1; i >= 0; i--) {
    const call = scopes[i].call;
    if (call) return { ...call };
  }
  return null;
}
