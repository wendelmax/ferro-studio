import type { FerroExerciseSummary } from "../api.ts";
import { requiredElement } from "../dom.ts";
import { ferroExerciseDocument } from "./exercise-opening.ts";
import type { ExerciseDocument } from "./exercises.ts";

export interface LessonAuthorCaseDraft {
  name: string;
  input: string;
  expectedOutput: string;
  hidden?: boolean;
}

export interface LessonAuthorDraft {
  id: string;
  title: string;
  statement: string;
  starterCode: string;
  hints: string[];
  cases: LessonAuthorCaseDraft[];
}

export interface FerroExerciseCaseDefinition {
  name: string;
  input: string;
  expected_output: string;
  hidden?: boolean;
}

export interface FerroExerciseDefinition {
  schema_version: 1;
  id: string;
  title: string;
  statement: string;
  starter_code: string;
  hints: string[];
  cases: FerroExerciseCaseDefinition[];
}

export interface LessonAuthorDependencies {
  inspectExercise: (rawJson: string) => Promise<FerroExerciseSummary>;
  saveLessonFile: (suggestedFileName: string, contents: string) => Promise<string | null>;
  openExercise: (document: ExerciseDocument) => void;
  setStatus?: (message: string, kind?: "error" | "ok") => void;
}

const DEFAULT_STARTER_CODE = `funcao inicio() {
    seja valor: inteiro = leia();
    escreva(valor);
}
`;

export function slugifyLessonId(title: string): string {
  const slug = title
    .normalize("NFD")
    .replace(/\p{Diacritic}/gu, "")
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^-+|-+$/g, "");
  return slug ? `ferro-${slug}` : "";
}

export function validateLessonAuthorDraft(draft: LessonAuthorDraft): string[] {
  const errors: string[] = [];
  const title = draft.title.trim();
  const id = (draft.id.trim() || slugifyLessonId(title)).trim();

  if (!title) {
    errors.push("Informe o título da lição.");
  }
  if (!id) {
    errors.push("Informe um identificador válido ou um título com letras/números.");
  }
  if (!draft.statement.trim()) {
    errors.push("Informe o enunciado da lição.");
  }
  if (!draft.starterCode.trim()) {
    errors.push("Informe o código inicial em Ferro.");
  }
  if (draft.cases.length === 0) {
    errors.push("Adicione pelo menos um caso de teste.");
  }
  return errors;
}

export function buildFerroExerciseDefinition(draft: LessonAuthorDraft): FerroExerciseDefinition {
  const title = draft.title.trim();
  const id = draft.id.trim() || slugifyLessonId(title);
  const hints = draft.hints.map((hint) => hint.trim()).filter(Boolean);
  const cases: FerroExerciseCaseDefinition[] = draft.cases.map((testCase, index) => {
    const entry: FerroExerciseCaseDefinition = {
      name: testCase.name.trim() || `Caso ${index + 1}`,
      input: testCase.input,
      expected_output: testCase.expectedOutput,
    };
    if (testCase.hidden) entry.hidden = true;
    return entry;
  });

  return {
    schema_version: 1,
    id,
    title,
    statement: draft.statement.trim(),
    starter_code: draft.starterCode,
    hints,
    cases,
  };
}

export function serializeFerroExercise(definition: FerroExerciseDefinition): string {
  return `${JSON.stringify(definition, null, 2)}\n`;
}

export function mountLessonAuthor(dependencies: LessonAuthorDependencies) {
  const dialog = document.querySelector<HTMLDialogElement>("#lesson-author");
  if (!dialog) {
    return { open: () => {} };
  }

  const titleInput = requiredElement<HTMLInputElement>(dialog, "#lesson-author-title-input");
  const idInput = requiredElement<HTMLInputElement>(dialog, "#lesson-author-id-input");
  const statementInput = requiredElement<HTMLTextAreaElement>(dialog, "#lesson-author-statement");
  const starterInput = requiredElement<HTMLTextAreaElement>(dialog, "#lesson-author-starter");
  const hintsContainer = requiredElement<HTMLElement>(dialog, "#lesson-author-hints");
  const addHintButton = requiredElement<HTMLButtonElement>(dialog, "#lesson-author-add-hint");
  const casesContainer = requiredElement<HTMLElement>(dialog, "#lesson-author-cases");
  const addCaseButton = requiredElement<HTMLButtonElement>(dialog, "#lesson-author-add-case");
  const errorBox = requiredElement<HTMLElement>(dialog, "#lesson-author-error");
  const statusBox = requiredElement<HTMLElement>(dialog, "#lesson-author-status");
  const validateButton = requiredElement<HTMLButtonElement>(dialog, "#lesson-author-validate");
  const saveButton = requiredElement<HTMLButtonElement>(dialog, "#lesson-author-save");
  const openButton = requiredElement<HTMLButtonElement>(dialog, "#lesson-author-open");

  function showError(message: string) {
    errorBox.textContent = message;
    errorBox.hidden = !message;
    if (message) statusBox.textContent = "";
  }

  function showStatus(message: string) {
    statusBox.textContent = message;
    if (message) errorBox.hidden = true;
  }

  function addHintRow(value = "") {
    const row = document.createElement("div");
    row.className = "lesson-author-hint-row";

    const input = document.createElement("input");
    input.type = "text";
    input.className = "lesson-author-hint-input";
    input.value = value;
    input.placeholder = `Dica progressiva ${hintsContainer.children.length + 1}`;
    input.setAttribute("aria-label", input.placeholder);

    const remove = document.createElement("button");
    remove.type = "button";
    remove.textContent = "Remover";
    remove.onclick = () => {
      row.remove();
    };

    row.append(input, remove);
    hintsContainer.append(row);
  }

  function addCaseRow(initial: Partial<LessonAuthorCaseDraft> = {}) {
    const row = document.createElement("fieldset");
    row.className = "lesson-author-case-row";

    const legend = document.createElement("legend");
    legend.textContent = `Caso de teste ${casesContainer.children.length + 1}`;

    const nameLabel = document.createElement("label");
    nameLabel.textContent = "Nome do caso";
    const nameInput = document.createElement("input");
    nameInput.type = "text";
    nameInput.className = "lesson-author-case-name";
    nameInput.value = initial.name ?? "";
    nameInput.placeholder = `Caso ${casesContainer.children.length + 1}`;
    nameLabel.append(nameInput);

    const inputLabel = document.createElement("label");
    inputLabel.textContent = "Entrada (stdin)";
    const inputArea = document.createElement("textarea");
    inputArea.className = "lesson-author-case-input";
    inputArea.rows = 2;
    inputArea.value = initial.input ?? "";
    inputLabel.append(inputArea);

    const outputLabel = document.createElement("label");
    outputLabel.textContent = "Saída esperada";
    const outputArea = document.createElement("textarea");
    outputArea.className = "lesson-author-case-output";
    outputArea.rows = 2;
    outputArea.value = initial.expectedOutput ?? "";
    outputLabel.append(outputArea);

    const footer = document.createElement("div");
    footer.className = "lesson-author-case-footer";

    const hiddenLabel = document.createElement("label");
    hiddenLabel.className = "lesson-author-case-hidden-label";
    const hiddenCheck = document.createElement("input");
    hiddenCheck.type = "checkbox";
    hiddenCheck.className = "lesson-author-case-hidden";
    hiddenCheck.checked = Boolean(initial.hidden);
    hiddenLabel.append(hiddenCheck, document.createTextNode(" Caso oculto"));

    const remove = document.createElement("button");
    remove.type = "button";
    remove.textContent = "Remover caso";
    remove.onclick = () => {
      if (casesContainer.children.length <= 1) {
        showError("A lição precisa de pelo menos um caso de teste.");
        return;
      }
      row.remove();
    };

    footer.append(hiddenLabel, remove);
    row.append(legend, nameLabel, inputLabel, outputLabel, footer);
    casesContainer.append(row);
  }

  function readDraft(): LessonAuthorDraft {
    const hints = Array.from(hintsContainer.querySelectorAll<HTMLInputElement>(".lesson-author-hint-input")).map(
      (input) => input.value,
    );
    const cases = Array.from(casesContainer.querySelectorAll<HTMLElement>(".lesson-author-case-row")).map((row) => ({
      name: row.querySelector<HTMLInputElement>(".lesson-author-case-name")?.value ?? "",
      input: row.querySelector<HTMLTextAreaElement>(".lesson-author-case-input")?.value ?? "",
      expectedOutput: row.querySelector<HTMLTextAreaElement>(".lesson-author-case-output")?.value ?? "",
      hidden: row.querySelector<HTMLInputElement>(".lesson-author-case-hidden")?.checked ?? false,
    }));
    return {
      id: idInput.value,
      title: titleInput.value,
      statement: statementInput.value,
      starterCode: starterInput.value,
      hints,
      cases,
    };
  }

  async function validateAndSerialize(): Promise<{
    definition: FerroExerciseDefinition;
    json: string;
    summary: FerroExerciseSummary;
  } | null> {
    const draft = readDraft();
    const errors = validateLessonAuthorDraft(draft);
    if (errors.length > 0) {
      showError(errors[0]);
      return null;
    }
    const definition = buildFerroExerciseDefinition(draft);
    const json = serializeFerroExercise(definition);
    try {
      const summary = await dependencies.inspectExercise(json);
      showStatus(`Lição “${summary.title}” válida (${summary.cases} caso(s) de teste).`);
      return { definition, json, summary };
    } catch (error) {
      showError(typeof error === "string" ? error : "Não foi possível validar a lição .licao.");
      return null;
    }
  }

  function resetForm() {
    titleInput.value = "";
    idInput.value = "";
    statementInput.value = "";
    starterInput.value = DEFAULT_STARTER_CODE;
    hintsContainer.replaceChildren();
    addHintRow();
    addHintRow();
    casesContainer.replaceChildren();
    addCaseRow({ name: "caso básico", input: "5\n", expectedOutput: "5" });
    showError("");
    showStatus("");
  }

  titleInput.oninput = () => {
    const suggested = slugifyLessonId(titleInput.value);
    idInput.placeholder = suggested || "ferro-minha-licao";
  };

  addHintButton.onclick = () => addHintRow();
  addCaseButton.onclick = () => addCaseRow();

  validateButton.onclick = () => {
    void validateAndSerialize();
  };

  saveButton.onclick = async () => {
    saveButton.disabled = true;
    try {
      const validated = await validateAndSerialize();
      if (!validated) return;
      const fileName = `${validated.definition.id}.licao`;
      const savedPath = await dependencies.saveLessonFile(fileName, validated.json);
      if (savedPath) {
        showStatus(`Lição salva em ${savedPath}.`);
        dependencies.setStatus?.(`Lição .licao salva em ${savedPath}.`, "ok");
      }
    } catch (error) {
      showError(typeof error === "string" ? error : "Não foi possível salvar o arquivo .licao.");
    } finally {
      saveButton.disabled = false;
    }
  };

  openButton.onclick = async () => {
    openButton.disabled = true;
    try {
      const validated = await validateAndSerialize();
      if (!validated) return;
      dialog.close();
      dependencies.openExercise(ferroExerciseDocument(validated.summary, validated.summary.title, validated.json));
    } finally {
      openButton.disabled = false;
    }
  };

  resetForm();

  return {
    open() {
      showError("");
      showStatus("");
      dialog.showModal();
      titleInput.focus();
    },
  };
}
