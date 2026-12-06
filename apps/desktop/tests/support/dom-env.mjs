// Ambiente DOM mínimo para testar factories de diálogos em Node.

export function createDomEnvironment() {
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
      this.type = "";
      this.name = "";
      this.value = "";
      this.required = false;
      this.checked = false;
      this.selected = false;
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
      for (const node of nodes) {
        if (typeof node === "string") {
          this.children.push({ tagName: "#TEXT", textContent: node, children: [] });
          this.textContent += node;
        } else {
          this.children.push(node);
          if (node.textContent) this.textContent += node.textContent;
        }
      }
    }

    replaceChildren(...nodes) {
      this.children = [];
      this.textContent = "";
      this.append(...nodes);
    }

    matches(selector) {
      if (selector.startsWith("#")) return this.id === selector.slice(1);
      if (selector.startsWith(".")) return this.className.split(/\s+/).includes(selector.slice(1));
      const attrMatch = selector.match(/^\[([^=\]]+)(?:="([^"]*)")?\]$/);
      if (attrMatch) {
        const [, attr, expected] = attrMatch;
        const actual = this.getAttribute(attr);
        return expected === undefined ? actual !== null : actual === expected;
      }
      return this.tagName.toLowerCase() === selector.toLowerCase();
    }

    querySelector(selector) {
      return this.querySelectorAll(selector)[0] ?? null;
    }

    querySelectorAll(selector) {
      const results = [];
      for (const child of this.children) {
        if (typeof child?.matches === "function") {
          if (child.matches(selector)) results.push(child);
          results.push(...child.querySelectorAll(selector));
        }
      }
      return results;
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
  globalThis.HTMLElement = FakeElement;
  globalThis.document = {
    body,
    createElement(tagName) {
      return tagName.toLowerCase() === "dialog" ? new FakeDialogElement(tagName) : new FakeElement(tagName);
    },
    getElementById(id) {
      return byId.get(id) ?? null;
    },
    querySelector(selector) {
      return body.querySelector(selector);
    },
    querySelectorAll(selector) {
      return body.querySelectorAll(selector);
    },
  };

  return { body, byId };
}
