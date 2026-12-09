import type { DebugInfo } from "../api/index.ts";

const MAX_INLINE_VARIABLES = 6;
const MAX_INLINE_VALUE_LENGTH = 50;

function compactValue(value: string): string {
  const compact = value.replace(/\s+/gu, " ");
  if (compact.length <= MAX_INLINE_VALUE_LENGTH) return compact;
  return `${compact.slice(0, MAX_INLINE_VALUE_LENGTH - 1)}…`;
}

/** Formata um resumo curto do snapshot local para exibição junto à linha pausada. */
export function formatInlineDebugValues(variables: DebugInfo["variables"]): string {
  const locals = variables.filter((variable) => variable.scope === "local");
  if (locals.length === 0) return "";
  const visible = locals
    .slice(0, MAX_INLINE_VARIABLES)
    .map((variable) => `${variable.name} = ${compactValue(variable.value)}`);
  const remaining = locals.length - visible.length;
  if (remaining > 0) visible.push(`+${remaining} variável(is)`);
  return visible.join(" · ");
}
