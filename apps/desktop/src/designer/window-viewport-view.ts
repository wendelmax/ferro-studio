import type { OverflowingControl } from "./window-viewport.ts";

const SIDE_LABELS: Record<OverflowingControl["clipped"][number], string> = {
  left: "à esquerda",
  right: "à direita",
  top: "acima",
  bottom: "abaixo",
};

export function renderOverflowList(
  container: HTMLElement,
  controls: readonly OverflowingControl[],
  select: (path: string) => void,
): void {
  container.replaceChildren();
  container.hidden = controls.length === 0;
  if (controls.length === 0) return;

  const heading = document.createElement("p");
  heading.className = "design-preview-overflow-summary";
  heading.setAttribute("role", "status");
  heading.setAttribute("aria-live", "polite");
  heading.textContent = `${controls.length} ${controls.length === 1 ? "controle fora" : "controles fora"} da janela`;

  const guidance = document.createElement("p");
  guidance.className = "design-preview-overflow-guidance";
  guidance.textContent =
    "A prévia conserva o layout atual. Controles absolutos não se reposicionam; âncoras ainda não são aplicadas pelo runtime.";

  const list = document.createElement("ul");
  list.className = "design-preview-overflow-list";
  for (const control of controls) {
    const item = document.createElement("li");
    const label = control.name ?? control.tag;
    const sides = control.clipped.map((side) => SIDE_LABELS[side]).join(" e ");
    const button = document.createElement("button");
    button.type = "button";
    button.className = "design-preview-overflow-item";
    button.textContent = `${label} (${control.tag}) — ${sides}`;
    button.setAttribute("aria-label", `Selecionar ${label}, controle fora da janela ${sides}`);
    button.addEventListener("click", () => select(control.path));
    item.append(button);
    list.append(item);
  }

  container.append(heading, guidance, list);
}
