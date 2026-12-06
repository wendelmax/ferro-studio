import {
  closeSearchPanel,
  findNext,
  findPrevious,
  getSearchQuery,
  replaceAll,
  replaceNext,
  SearchQuery,
  search,
  searchKeymap,
  setSearchQuery,
} from "@codemirror/search";
import type { Command } from "@codemirror/view";
import { $, requiredElement } from "../dom.ts";

export const editorSearchKeys = searchKeymap.filter(({ key }) => key !== "F3");

export const findDialog = search({
  createPanel(view) {
    const template = $<HTMLTemplateElement>("find-template");
    const dom = document.createElement("div");
    dom.append(template.content.cloneNode(true));
    const dialog = requiredElement(dom, "dialog");
    const form = requiredElement(dom, "form");
    const input = requiredElement<HTMLInputElement>(dom, "[main-field]");
    const replacement = requiredElement<HTMLInputElement>(dom, "[name=replace]");
    const caseSensitive = requiredElement<HTMLInputElement>(dom, "[name=case]");
    const wholeWord = requiredElement<HTMLInputElement>(dom, "[name=whole]");
    const regexp = requiredElement<HTMLInputElement>(dom, "[name=regex]");
    const markAll = requiredElement<HTMLInputElement>(dom, "[name=mark]");
    const backwards = requiredElement<HTMLInputElement>(dom, "[name=direction][value=back]");
    const status = requiredElement(dom, "[role=status]");
    const replace = requiredElement<HTMLButtonElement>(dom, "[name=replace-one]");
    const all = requiredElement<HTMLButtonElement>(dom, "[name=replace-all]");
    let query = getSearchQuery(view.state);

    function fill() {
      input.value = query.search;
      replacement.value = query.replace;
      caseSensitive.checked = query.caseSensitive;
      wholeWord.checked = query.wholeWord;
      regexp.checked = query.regexp;
      replace.disabled = all.disabled = view.state.readOnly;
    }

    function commit() {
      const next = new SearchQuery({
        search: input.value,
        replace: replacement.value,
        caseSensitive: caseSensitive.checked,
        wholeWord: wholeWord.checked,
        regexp: regexp.checked,
      });
      if (!query.eq(next)) {
        query = next;
        view.dispatch({ effects: setSearchQuery.of(next) });
      }
      return next;
    }

    function run(command: Command) {
      const next = commit();
      if (!next.valid) {
        status.textContent = next.search ? "Expressão regular inválida." : "Digite o texto a procurar.";
        return;
      }
      status.textContent = command(view) ? "" : "Nenhuma ocorrência encontrada.";
    }

    form.oninput = () => {
      commit();
      status.textContent = "";
      view.dom.classList.toggle("find-mark-all", markAll.checked);
    };
    form.onsubmit = (event) => {
      event.preventDefault();
      run(backwards.checked ? findPrevious : findNext);
    };
    const replacePrevious: Command = () => {
      const { from, to } = view.state.selection.main;
      const match = query.getCursor(view.state, from, to).next();
      if (match.done || match.value.from !== from || match.value.to !== to) {
        return findPrevious(view);
      }
      if (!replaceNext(view)) return false;
      view.dispatch({ selection: { anchor: from }, userEvent: "select.search" });
      findPrevious(view);
      return true;
    };
    replace.onclick = () => run(backwards.checked ? replacePrevious : replaceNext);
    all.onclick = () => run(replaceAll);
    const close = () => {
      closeSearchPanel(view);
    };
    requiredElement<HTMLButtonElement>(dom, "[name=cancel]").onclick = close;
    dialog.oncancel = (event) => {
      event.preventDefault();
      close();
    };
    fill();

    return {
      dom,
      mount() {
        dialog.showModal();
        view.dom.classList.toggle("find-mark-all", markAll.checked);
      },
      update(update) {
        const next = getSearchQuery(update.state);
        if (!query.eq(next)) {
          query = next;
          fill();
        }
      },
      destroy() {
        dialog.close();
        view.dom.classList.remove("find-mark-all");
      },
    };
  },
});
