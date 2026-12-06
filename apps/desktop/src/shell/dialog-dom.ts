// Utilitários leves e tipados para construir diálogos modais fora do HTML estático.

export interface DialogOptions {
  id?: string;
  className?: string;
  labelledBy: string;
  describedBy?: string;
  testId?: string;
}

/** Cria um `<dialog>` acessível e, se `id` for informado, reutiliza um já montado. */
export function createDialogElement(options: DialogOptions): HTMLDialogElement {
  const dialog = document.createElement("dialog");
  if (options.id) dialog.id = options.id;
  if (options.className) dialog.className = options.className;
  if (options.testId) dialog.setAttribute("data-testid", options.testId);
  dialog.setAttribute("aria-labelledby", options.labelledBy);
  if (options.describedBy) dialog.setAttribute("aria-describedby", options.describedBy);
  return dialog;
}

/** Cria um elemento HTML tipado com `id`, `className`, texto e atributos opcionais. */
export function el<K extends keyof HTMLElementTagNameMap>(
  tag: K,
  props?: {
    id?: string;
    className?: string;
    text?: string;
    hidden?: boolean;
    disabled?: boolean;
    attrs?: Record<string, string>;
  },
  ...children: (Node | string)[]
): HTMLElementTagNameMap[K] {
  const node = document.createElement(tag);
  if (props?.id) node.id = props.id;
  if (props?.className) node.className = props.className;
  if (props?.text !== undefined) node.textContent = props.text;
  if (props?.hidden) node.hidden = true;
  if (props?.disabled && "disabled" in node) (node as HTMLButtonElement).disabled = true;
  if (props?.attrs) {
    for (const [key, value] of Object.entries(props.attrs)) {
      node.setAttribute(key, value);
    }
  }
  if (children.length > 0) node.append(...children);
  return node;
}

/** Cria um `<button>` com `type` explícito (`button` por padrão). */
export function createButton(
  text: string,
  options?: {
    id?: string;
    className?: string;
    type?: "button" | "submit";
    disabled?: boolean;
    attrs?: Record<string, string>;
  },
): HTMLButtonElement {
  const button = el("button", {
    id: options?.id,
    className: options?.className,
    text,
    disabled: options?.disabled,
    attrs: {
      type: options?.type ?? "button",
      ...options?.attrs,
    },
  });
  button.type = options?.type ?? "button";
  return button;
}

/** Cria `<form method="dialog"><button type="submit">Fechar</button></form>`. */
export function createCloseDialogForm(label = "Fechar", className?: string): HTMLFormElement {
  const form = el("form", { className, attrs: { method: "dialog" } });
  form.method = "dialog";
  const button = createButton(label, { type: "submit", className: className ? "primary" : undefined });
  form.append(button);
  return form;
}

/** Cria um `<label>` com texto e controle filho opcional. */
export function createLabeledControl(
  text: string,
  control?: HTMLElement,
  options?: { id?: string; className?: string; htmlFor?: string; hidden?: boolean },
): HTMLLabelElement {
  const label = el("label", {
    id: options?.id,
    className: options?.className,
    hidden: options?.hidden,
    attrs: options?.htmlFor ? { for: options.htmlFor } : undefined,
  });
  if (text) label.append(text);
  if (control) label.append(control);
  return label;
}

/** Cria um `<input>` com atributos e propriedades comuns. */
export function createInput(options: {
  id?: string;
  type?: string;
  name?: string;
  value?: string;
  required?: boolean;
  checked?: boolean;
  maxLength?: number;
  min?: string;
  max?: string;
  placeholder?: string;
  autocomplete?: string;
  spellcheck?: boolean;
  describedBy?: string;
  attrs?: Record<string, string>;
}): HTMLInputElement {
  const attrs: Record<string, string> = {
    type: options.type ?? "text",
    ...options.attrs,
  };
  if (options.name) attrs.name = options.name;
  if (options.maxLength !== undefined) attrs.maxlength = String(options.maxLength);
  if (options.min !== undefined) attrs.min = options.min;
  if (options.max !== undefined) attrs.max = options.max;
  if (options.placeholder !== undefined) attrs.placeholder = options.placeholder;
  if (options.autocomplete !== undefined) attrs.autocomplete = options.autocomplete;
  if (options.spellcheck !== undefined) attrs.spellcheck = String(options.spellcheck);
  if (options.describedBy) attrs["aria-describedby"] = options.describedBy;

  const input = el("input", { id: options.id, attrs });
  input.type = options.type ?? "text";
  if (options.name) input.name = options.name;
  if (options.value !== undefined) input.value = options.value;
  if (options.required) {
    input.required = true;
    input.setAttribute("required", "");
  }
  if (options.checked) {
    input.checked = true;
    input.setAttribute("checked", "");
  }
  return input;
}

/** Cria um parágrafo de status/erro acessível. */
export function createMessageParagraph(
  id: string,
  role: "alert" | "status",
  options?: { live?: "assertive" | "polite"; tabindex?: string; hidden?: boolean; className?: string; text?: string },
): HTMLParagraphElement {
  const attrs: Record<string, string> = { role };
  if (options?.live) attrs["aria-live"] = options.live;
  if (options?.tabindex !== undefined) attrs.tabindex = options.tabindex;
  return el("p", {
    id,
    className: options?.className,
    text: options?.text,
    hidden: options?.hidden,
    attrs,
  });
}

/** Cria um `<option>` para `<select>`. */
export function createOption(value: string, label: string, selected = false): HTMLOptionElement {
  const option = el("option", { text: label, attrs: { value } });
  option.value = value;
  if (selected) {
    option.selected = true;
    option.setAttribute("selected", "");
  }
  return option;
}
