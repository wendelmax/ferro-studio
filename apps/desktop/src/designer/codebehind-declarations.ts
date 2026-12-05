import { StateEffect, StateField } from "@codemirror/state";
import { Decoration, EditorView, WidgetType } from "@codemirror/view";

export type ScreenDeclaration = { label: string; detail?: string };

export function screenDeclarationText(
  windowType: string,
  components: readonly ScreenDeclaration[],
): string {
  if (components.length === 0) return "";
  return [
    `// Componentes declarados em ${windowType}.design (gerados pelo designer)`,
    ...components.map(({ label, detail }) => `// tela.${label}: ${detail ?? "Componente"}`),
  ].join("\n");
}

class ScreenDeclarationsWidget extends WidgetType {
  private readonly text: string;

  constructor(text: string) {
    super();
    this.text = text;
  }

  eq(other: WidgetType): boolean {
    return other instanceof ScreenDeclarationsWidget && this.text === other.text;
  }

  toDOM(): HTMLElement {
    const block = document.createElement("pre");
    block.className = "cm-screen-declarations";
    block.setAttribute("role", "note");
    block.setAttribute("aria-label", "Componentes da tela gerados pelo designer");
    block.textContent = this.text;
    return block;
  }

  ignoreEvent(): boolean {
    return true;
  }
}

export const setScreenDeclarationsEffect = StateEffect.define<string>();

export const screenDeclarationsField = StateField.define({
  create: () => Decoration.none,
  update(decorations, transaction) {
    let next = decorations.map(transaction.changes);
    for (const effect of transaction.effects) {
      if (!effect.is(setScreenDeclarationsEffect)) continue;
      next = effect.value
        ? Decoration.set(
            Decoration.widget({
              widget: new ScreenDeclarationsWidget(effect.value),
              side: -1,
              block: true,
            }).range(0),
          )
        : Decoration.none;
    }
    return next;
  },
  provide: (field) => EditorView.decorations.from(field),
});

export function setScreenDeclarationsInEditor(
  view: EditorView,
  windowType: string,
  components: readonly ScreenDeclaration[],
): void {
  if (!view.state.field(screenDeclarationsField, false)) return;
  view.dispatch({
    effects: setScreenDeclarationsEffect.of(screenDeclarationText(windowType, components)),
  });
}
