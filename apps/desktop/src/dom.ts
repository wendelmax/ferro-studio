/** Elemento da página pelo id. Os ids usados pela IDE existem em `index.html`. */
export function $<T extends HTMLElement>(id: string): T {
  const element = document.getElementById(id);
  if (!element) {
    throw new Error(`Elemento #${id} ausente no DOM`);
  }
  return element as T;
}

/** Primeiro elemento de `root` que casa com o seletor; falha se não existir. */
export function requiredElement<K extends keyof HTMLElementTagNameMap>(
  root: ParentNode,
  selector: K,
): HTMLElementTagNameMap[K];
export function requiredElement<T extends Element = Element>(root: ParentNode, selector: string): T;
export function requiredElement(root: ParentNode, selector: string): Element {
  const element = root.querySelector(selector);
  if (!element) {
    throw new Error(`Elemento ${selector} ausente no DOM`);
  }
  return element;
}
