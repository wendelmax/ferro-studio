import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import test from "node:test";
import { createTabsView } from "../src/state/tabs-view.ts";

class FakeElement {
  children = [];
  attributes = new Map();
  className = "";
  textContent = "";
  title = "";
  onclick = null;
  onauxclick = null;

  constructor(tagName) {
    this.tagName = tagName;
  }
  append(...children) {
    this.children.push(...children);
    this.textContent += children.filter((child) => typeof child === "string").join("");
  }
  prepend(...children) {
    this.children.unshift(...children);
  }
  replaceChildren(...children) {
    this.children = children;
  }
  setAttribute(name, value) {
    this.attributes.set(name, String(value));
  }
  getAttribute(name) {
    return this.attributes.get(name) ?? null;
  }
}

function fixture() {
  const doc = {
    title: "",
    createElement: (tagName) => new FakeElement(tagName),
  };
  const container = new FakeElement("nav");
  const events = [];
  const tabs = [
    { id: 1, path: "/tmp/aula.fer", dirty: true },
    { id: 2, path: null, exampleName: "exemplo.fer", dirty: false },
  ];
  let activeId = 1;
  const helpOpen = true;
  const view = createTabsView({
    container,
    document: doc,
    tabs: () => tabs,
    activeId: () => activeId,
    homeId: 0,
    helpId: -1,
    helpOpen: () => helpOpen,
    homeOpen: () => true,
    tabName: (tab) => tab.path?.split("/").at(-1) ?? tab.exampleName,
    isDirty: (tab) => tab.dirty,
    icon: (name) => {
      const element = new FakeElement("span");
      element.setAttribute("data-icon-name", name);
      return element;
    },
    activate: (id) => {
      activeId = id;
      events.push(["activate", id]);
    },
    newTab: () => events.push(["new"]),
    closeTab: (id) => events.push(["close", id]),
    closeHome: () => events.push(["close-home"]),
  });
  return {
    doc,
    container,
    events,
    tabs,
    view,
    setActiveId: (id) => {
      activeId = id;
    },
  };
}

test("tab strip renders home, help, file tabs, and new-file action", () => {
  const { container, view } = fixture();

  view.render();

  assert.deepEqual(
    container.children.map((element) => element.className),
    ["file-tab tab home-tab", "file-tab tab", "file-tab tab active", "file-tab tab", "tab add-tab"],
  );
  assert.equal(container.children[1].children[0].textContent, "Ajuda");
  assert.equal(container.children[2].children[0].textContent, "aula.fer");
  assert.equal(container.children[2].children[0].className, "dirty");
  assert.equal(container.children[3].children[0].textContent, "exemplo.fer");
  assert.equal(container.children[0].children[0].textContent, "Início");
  assert.equal(container.children[2].title, "/tmp/aula.fer");
  assert.equal(container.children[3].title, "Arquivo ainda não salvo");
  assert.equal(container.children.at(-1).children[0].getAttribute("data-icon-name"), "plus");
  assert.equal(container.children.at(-1).getAttribute("aria-label"), "Novo arquivo");
});

test("tab strip routes navigation, closing, and new-file actions to the shell", () => {
  const { container, events, view } = fixture();
  view.render();

  container.children[0].children[0].onclick();
  container.children[1].children[0].onclick();
  container.children[1].children[1].onclick({ stopPropagation() {} });
  container.children[2].children[1].onclick({ stopPropagation() {} });
  container.children.at(-1).onclick();

  assert.deepEqual(events, [
    ["activate", 0],
    ["activate", -1],
    ["close", -1],
    ["close", 1],
    ["new"],
  ]);
});

test("home tab exposes an accessible close action", () => {
  const { container, events, view } = fixture();
  view.render();
  const home = container.children[0];
  assert.equal(home.children[1].getAttribute("aria-label"), "Fechar Início");
  home.children[1].onclick();
  assert.deepEqual(events, [["close-home"]]);
});

test("tab strip updates the document title for file, home, and help", () => {
  const { doc, view, setActiveId } = fixture();
  view.render();
  assert.equal(doc.title, "aula.fer — Ferro Studio");

  setActiveId(0);
  view.render();
  assert.equal(doc.title, "Início — Ferro Studio");

  setActiveId(-1);
  view.render();
  assert.equal(doc.title, "Ajuda — Ferro Studio");
});

test("file tab close buttons include an accessible label naming the tab", () => {
  const { container, view } = fixture();
  view.render();

  assert.equal(container.children[2].children[1].getAttribute("aria-label"), "Fechar aula.fer");
  assert.equal(container.children[3].children[1].getAttribute("aria-label"), "Fechar exemplo.fer");
});

test("IDE delegates tab strip rendering to the tested view module", async () => {
  const [main, shell] = await Promise.all([
    readFile(new URL("../src/main.ts", import.meta.url), "utf8"),
    readFile(new URL("../src/state/tabs-shell.ts", import.meta.url), "utf8"),
  ]);
  assert.match(main, /createTabsShell\(/);
  assert.match(shell, /createTabsView\(/);
  assert.match(shell, /tabsView\.render\(\)/);
});
