import assert from "node:assert/strict";
import { test } from "node:test";

function createDomEnvironment() {
  const byId = new Map();

  class FakeElement {
    constructor(tagName) {
      this.tagName = tagName.toUpperCase();
      this._id = "";
      this.className = "";
      this.textContent = "";
      this.hidden = false;
      this.disabled = false;
      this.open = false;
      this.method = "";
      this.attributes = new Map();
      this.children = [];
      this.onclick = null;
    }

    set id(value) {
      if (this._id) byId.delete(this._id);
      this._id = value;
      if (value) byId.set(value, this);
    }

    get id() {
      return this._id;
    }

    setAttribute(name, value) {
      this.attributes.set(name, String(value));
    }

    getAttribute(name) {
      return this.attributes.get(name) ?? null;
    }

    append(...nodes) {
      this.children.push(...nodes);
    }

    replaceChildren(...nodes) {
      this.children = [...nodes];
    }

    querySelector(selector) {
      for (const child of this.children) {
        if (child.tagName.toLowerCase() === selector.toLowerCase()) return child;
        const nested = child.querySelector?.(selector);
        if (nested) return nested;
      }
      return null;
    }

    showModal() {
      this.open = true;
    }

    close() {
      this.open = false;
    }
  }

  class FakeDialogElement extends FakeElement {}
  const body = new FakeElement("body");

  globalThis.HTMLDialogElement = FakeDialogElement;
  globalThis.document = {
    body,
    createElement(tagName) {
      return tagName.toLowerCase() === "dialog" ? new FakeDialogElement(tagName) : new FakeElement(tagName);
    },
    getElementById(id) {
      return byId.get(id) ?? null;
    },
  };

  const registerElement = (id, tagName = "button") => {
    const el = new FakeElement(tagName);
    el.id = id;
    body.append(el);
    return el;
  };

  return { body, byId, registerElement };
}

test("createShortcutsDialog builds accessible dialog and filters hidden commands", async () => {
  const { body } = createDomEnvironment();
  const { createShortcutsDialog, renderShortcutList } = await import("../src/commands/shortcuts.ts");

  const { dialog, list } = createShortcutsDialog(body);
  assert.equal(dialog.id, "shortcuts");
  assert.equal(dialog.className, "shortcuts-dialog");
  assert.equal(dialog.getAttribute("aria-labelledby"), "shortcuts-title");

  renderShortcutList(
    [
      { label: "Ctrl+S", command: "Salvar", matches: () => false, action: () => {} },
      { label: "via paleta de comandos", command: "Oculto", matches: () => false, action: () => {} },
      { label: "Ctrl+R", command: "Executar como Rust", matches: () => false, action: () => {} },
    ],
    list,
  );

  assert.equal(list.children.length, 2);
  assert.equal(list.children[0].children[0].textContent, "Ctrl+S");
  assert.equal(list.children[1].textContent, "Salvar");
});

test("mountProjectDialogs creates project dialogs and handles updates/alerts/report flows", async () => {
  const { body, byId, registerElement } = createDomEnvironment();
  registerElement("home-version", "span");
  const homeAbout = registerElement("home-about");
  const homeAlerts = registerElement("home-alerts");
  const homeReport = registerElement("home-report");
  const homeContribute = registerElement("home-contribute");
  registerElement("home-contribute-error", "p");

  const { mountProjectDialogs } = await import("../src/shell/project-dialogs.ts");

  const openedPages = [];
  mountProjectDialogs(
    { version: "0.9.5", license: "LGPL-3.0" },
    {
      parent: body,
      checkUpdates: async () => ({
        status: "available",
        current: "0.9.5",
        latest: "0.9.6",
        notes: "Correções importantes",
      }),
      projectAlerts: async () => [{ title: "Aviso", message: "Manutenção" }],
      openProjectPage: async (page) => {
        openedPages.push(page);
      },
    },
  );

  assert.equal(byId.get("home-version").textContent, "v0.9.5");
  assert.equal(byId.get("about-version").textContent, "Versão 0.9.5");
  assert.match(
    byId.get("about-author").textContent,
    /Jackson Wendel Santos Sá.*Centro Paula Souza.*jackson\.sa@cps\.sp\.gov\.br/,
  );
  assert.equal(byId.get("about-license").textContent, "LGPL-3.0");

  homeAbout.onclick();
  assert.equal(byId.get("about").open, true);

  await byId.get("about-updates").onclick();
  assert.equal(byId.get("updates").open, true);
  assert.match(byId.get("update-status").textContent, /0\.9\.6 disponível/);
  assert.equal(byId.get("update-notes").hidden, false);

  await homeAlerts.onclick();
  assert.equal(byId.get("alerts").open, true);
  assert.equal(byId.get("alerts-list").hidden, false);
  assert.equal(byId.get("alerts-list").children.length, 1);

  homeReport.onclick();
  assert.equal(byId.get("report").open, true);
  await byId.get("report-open").onclick();
  assert.equal(byId.get("report").open, false);

  await homeContribute.onclick();
  assert.deepEqual(openedPages, ["bug_report", "contribute"]);
});
