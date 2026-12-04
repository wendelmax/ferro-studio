/** Elemento da página pelo id. Os ids usados pela IDE existem em `index.html`. */
export function $<T extends HTMLElement>(id: string): T {
  const element = document.getElementById(id);
  if (!element) {
    throw new Error(`Elemento #${id} ausente no DOM`);
  }
  return element as T;
}
