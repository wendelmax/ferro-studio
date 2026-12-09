// Estado e decorações do editor ligados à execução: linha do erro de
// execução, pontos de parada e linha onde o depurador está parado.

import type { Diagnostic } from "@codemirror/lint";
import { type EditorState, RangeSet, StateEffect, StateField } from "@codemirror/state";
import { Decoration, type DecorationSet, EditorView, GutterMarker, gutter, WidgetType } from "@codemirror/view";
import type { DiagnosticInfo } from "../api/index.ts";
import { type QuickFixContext, quickFixActions } from "./quick-fix.ts";

/** Destaque da linha onde ocorreu o erro de execução. */
export const setRuntimeError = StateEffect.define<{ from: number; to: number } | null>();
export const runtimeError = StateField.define<DecorationSet>({
  create: () => Decoration.none,
  update(value, tr) {
    for (const effect of tr.effects) {
      if (effect.is(setRuntimeError)) {
        if (!effect.value) return Decoration.none;
        const line = tr.state.doc.lineAt(Math.min(effect.value.from, tr.state.doc.length));
        return Decoration.set([Decoration.line({ class: "cm-runtime-error" }).range(line.from)]);
      }
    }
    return tr.docChanged ? Decoration.none : value.map(tr.changes);
  },
  provide: (field) => EditorView.decorations.from(field),
});

/** Offsets dos pontos de parada; acompanham as edições do documento. */
export const toggleBreakpoint = StateEffect.define<number>();
export const breakpoints = StateField.define<Set<number>>({
  create: () => new Set<number>(),
  update(value, tr) {
    let next = value;
    for (const effect of tr.effects) {
      if (effect.is(toggleBreakpoint)) {
        next = new Set(next);
        if (next.has(effect.value)) next.delete(effect.value);
        else next.add(effect.value);
      }
    }
    if (!tr.docChanged) return next;
    const mapped = new Set<number>();
    for (const pos of next) mapped.add(tr.changes.mapPos(pos, -1));
    return mapped;
  },
});

/** Condições associadas a offsets de linha; acompanham edições do documento. */
export const setConditionalBreakpoint = StateEffect.define<{ position: number; condition: string | null }>();
export const conditionalBreakpoints = StateField.define<Map<number, string>>({
  create: () => new Map(),
  update(value, tr) {
    let next = value;
    for (const effect of tr.effects) {
      if (!effect.is(setConditionalBreakpoint)) continue;
      next = new Map(next);
      if (effect.value.condition === null || effect.value.condition.trim() === "") {
        next.delete(effect.value.position);
      } else {
        next.set(effect.value.position, effect.value.condition.trim());
      }
    }
    if (!tr.docChanged) return next;
    return new Map([...next].map(([pos, condition]) => [tr.changes.mapPos(pos, -1), condition]));
  },
});

export function conditionalBreakpointConfigs(state: EditorState): { line: number; condition: string }[] {
  return [...(state.field(conditionalBreakpoints, false) ?? new Map())]
    .map(([pos, condition]) => ({ line: state.doc.lineAt(Math.min(pos, state.doc.length)).number, condition }))
    .sort((a, b) => a.line - b.line);
}

/** Posição dos pontos de parada temporários, consumidos na primeira pausa na linha. */
export const toggleTemporaryBreakpoint = StateEffect.define<number>();
export const clearTemporaryBreakpointLine = StateEffect.define<number>();
export const clearTemporaryBreakpoints = StateEffect.define<null>();
export const temporaryBreakpoints = StateField.define<Set<number>>({
  create: () => new Set<number>(),
  update(value, tr) {
    let next = value;
    if (tr.docChanged) {
      next = new Set([...next].map((pos) => tr.changes.mapPos(pos, -1)));
    }
    for (const effect of tr.effects) {
      if (effect.is(toggleTemporaryBreakpoint)) {
        next = new Set(next);
        if (next.has(effect.value)) next.delete(effect.value);
        else next.add(effect.value);
      } else if (effect.is(clearTemporaryBreakpointLine)) {
        next = new Set(
          [...next].filter((pos) => tr.state.doc.lineAt(Math.min(pos, tr.state.doc.length)).number !== effect.value),
        );
      } else if (effect.is(clearTemporaryBreakpoints)) {
        next = new Set();
      }
    }
    return next;
  },
});

/** Linhas (a partir de 1) com ponto de parada, em ordem. */
export function breakpointLines(state: EditorState): number[] {
  return [...new Set([...state.field(breakpoints), ...state.field(temporaryBreakpoints)])]
    .map((pos) => state.doc.lineAt(Math.min(pos, state.doc.length)).number)
    .sort((a, b) => a - b);
}

/** Linhas com pontos de parada persistentes, sem os temporários. */
export function permanentBreakpointLines(state: EditorState): number[] {
  return [...state.field(breakpoints)]
    .map((pos) => state.doc.lineAt(Math.min(pos, state.doc.length)).number)
    .sort((a, b) => a - b);
}

/** Linhas de pontos de parada que devem ser removidos na primeira pausa. */
export function temporaryBreakpointLines(state: EditorState): number[] {
  const positions = state.field(temporaryBreakpoints, false);
  if (!positions) return [];
  return [...positions].map((pos) => state.doc.lineAt(Math.min(pos, state.doc.length)).number).sort((a, b) => a - b);
}

/** Remove o ponto temporário atingido e devolve o novo estado, se havia um. */
export function consumeTemporaryBreakpoint(state: EditorState, line: number): EditorState | null {
  if (!temporaryBreakpointLines(state).includes(line)) return null;
  return state.update({ effects: clearTemporaryBreakpointLine.of(line) }).state;
}

/**
 * Margem clicável dos pontos de parada. `onToggle` recebe o novo estado;
 * `markerIcon` cria o ícone de cada marcador.
 */
export function createBreakpointGutter(onToggle: (state: EditorState) => void, markerIcon: () => HTMLElement) {
  const breakpointMarker = new (class extends GutterMarker {
    toDOM() {
      const dot = markerIcon();
      dot.classList.add("cm-breakpoint");
      dot.title = "Ponto de parada — clique para remover; Shift+clique alterna ponto temporário";
      return dot;
    }
  })();
  const temporaryBreakpointMarker = new (class extends GutterMarker {
    toDOM() {
      const dot = markerIcon();
      dot.classList.add("cm-breakpoint", "cm-breakpoint-temporary");
      dot.title = "Ponto temporário — Shift+clique para remover";
      return dot;
    }
  })();
  const conditionalBreakpointMarker = new (class extends GutterMarker {
    toDOM() {
      const dot = markerIcon();
      dot.classList.add("cm-breakpoint", "cm-breakpoint-conditional");
      dot.title = "Ponto condicional — Alt+clique para editar a condição";
      return dot;
    }
  })();
  return gutter({
    class: "cm-breakpoint-gutter",
    markers: (view) => {
      const markers = new Map<number, GutterMarker>();
      for (const pos of view.state.field(breakpoints)) {
        const line = view.state.doc.lineAt(Math.min(pos, view.state.doc.length)).from;
        markers.set(line, breakpointMarker);
      }
      for (const pos of view.state.field(temporaryBreakpoints)) {
        const line = view.state.doc.lineAt(Math.min(pos, view.state.doc.length)).from;
        markers.set(line, temporaryBreakpointMarker);
      }
      for (const pos of view.state.field(conditionalBreakpoints).keys()) {
        const line = view.state.doc.lineAt(Math.min(pos, view.state.doc.length)).from;
        markers.set(line, conditionalBreakpointMarker);
      }
      return RangeSet.of(
        [...markers].sort(([left], [right]) => left - right).map(([pos, marker]) => marker.range(pos)),
      );
    },
    initialSpacer: () => breakpointMarker,
    domEventHandlers: {
      mousedown(view, line, event) {
        if ((event as MouseEvent).button !== 0) return false;
        const mouse = event as MouseEvent;
        if (mouse.altKey) {
          const existing = view.state.field(conditionalBreakpoints).get(line.from) ?? "";
          const condition = window.prompt("Condição do breakpoint (vazio remove)", existing);
          if (condition === null) return true;
          const effects: StateEffect<unknown>[] = [
            setConditionalBreakpoint.of({
              position: line.from,
              condition: condition.trim() === "" ? null : condition,
            }),
          ];
          if (condition.trim() !== "" && view.state.field(breakpoints).has(line.from)) {
            effects.push(toggleBreakpoint.of(line.from));
          }
          if (condition.trim() !== "" && view.state.field(temporaryBreakpoints).has(line.from)) {
            effects.push(toggleTemporaryBreakpoint.of(line.from));
          }
          view.dispatch({
            effects,
          });
          onToggle(view.state);
          return true;
        }
        const effects = [];
        if (view.state.field(conditionalBreakpoints).has(line.from)) {
          effects.push(setConditionalBreakpoint.of({ position: line.from, condition: null }));
        }
        view.dispatch({
          effects: [
            ...effects,
            mouse.shiftKey ? toggleTemporaryBreakpoint.of(line.from) : toggleBreakpoint.of(line.from),
          ],
        });
        onToggle(view.state);
        return true;
      },
    },
  });
}

class InlineDebugValuesWidget extends WidgetType {
  readonly text: string;

  constructor(text: string) {
    super();
    this.text = text;
  }

  eq(other: InlineDebugValuesWidget) {
    return other.text === this.text;
  }

  toDOM() {
    const values = document.createElement("span");
    values.className = "cm-debug-inline-values";
    values.textContent = this.text;
    values.setAttribute("aria-label", `Valores locais: ${this.text}`);
    return values;
  }

  ignoreEvent() {
    return true;
  }
}

/** Snapshot compacto das variáveis locais junto à linha pausada. */
export const setInlineDebugValues = StateEffect.define<{ line: number; text: string } | null>();
export const inlineDebugValues = StateField.define<DecorationSet>({
  create: () => Decoration.none,
  update(value, tr) {
    for (const effect of tr.effects) {
      if (!effect.is(setInlineDebugValues)) continue;
      if (!effect.value || effect.value.text.trim() === "") return Decoration.none;
      const line = tr.state.doc.line(Math.max(1, Math.min(effect.value.line, tr.state.doc.lines)));
      return Decoration.set([
        Decoration.widget({
          widget: new InlineDebugValuesWidget(effect.value.text),
          side: 1,
          block: true,
        }).range(line.to),
      ]);
    }
    return tr.docChanged ? Decoration.none : value.map(tr.changes);
  },
  provide: (field) => EditorView.decorations.from(field),
});

/** Destaque da linha onde a VM está parada no depurador. */
export const setDebugLine = StateEffect.define<number | null>();
export const debugLine = StateField.define<DecorationSet>({
  create: () => Decoration.none,
  update(value, tr) {
    for (const effect of tr.effects) {
      if (effect.is(setDebugLine)) {
        if (effect.value === null) return Decoration.none;
        const line = tr.state.doc.line(Math.max(1, Math.min(effect.value, tr.state.doc.lines)));
        return Decoration.set([Decoration.line({ class: "cm-debug-line" }).range(line.from)]);
      }
    }
    return tr.docChanged ? Decoration.none : value.map(tr.changes);
  },
  provide: (field) => EditorView.decorations.from(field),
});

/** Converte um diagnóstico do serviço para o formato do CodeMirror. */
export function toCodeMirror(info: DiagnosticInfo, length: number, context?: QuickFixContext): Diagnostic {
  const from = Math.min(info.start.offset, length);
  const to = Math.min(Math.max(info.end.offset, from + 1), length);
  return {
    from,
    to: Math.max(to, from),
    severity: info.severity,
    source: info.code,
    message: info.help ? `${info.message}\nAjuda: ${info.help}` : info.message,
    ...(info.fix ? { actions: quickFixActions(info.fix, context) } : {}),
  };
}
