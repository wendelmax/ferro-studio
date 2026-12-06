// Inicialização e ligação do diálogo de Configurações, preferências, tema e dicas.

import { $ } from "../dom.ts";
import type { EditorPreferences } from "../editor/preferences.ts";
import { normalizeTabSize } from "../editor/preferences.ts";
import { themeChoice } from "../editor/theme.ts";
import { createTipsDialog } from "../help/tips-dialog.ts";
import { mountThemeEditor } from "../themes/themes.ts";
import { applyFontSizePreference, mountFontSizeControls } from "./font-size.ts";
import { createPreferencesStore } from "./preferences-store.ts";
import { createSettingsDialog } from "./settings-dialog.ts";

export interface SettingsShellDependencies {
  contextualGuidance: {
    level: () => string;
    setLevel: (level: "complete" | "reduced" | "off") => void;
    restore: () => void;
  };
  onGuidanceChanged: () => void;
  closeEditorOptions: () => void;
  resetLayout: () => void;
  onSettingsClose: () => void;
  getEditorPreferences: () => EditorPreferences;
  applyEditorPreferences: (next: EditorPreferences) => void;
  applyTheme: (choice: string) => void;
  restyleSplitEditor: () => void;
}

export function mountSettingsShell(deps: SettingsShellDependencies) {
  createSettingsDialog();
  createTipsDialog();

  const settingsDialog = $<HTMLDialogElement>("settings-dialog");
  const guidanceLevel = $<HTMLSelectElement>("settings-guidance-level");
  guidanceLevel.value = deps.contextualGuidance.level();
  guidanceLevel.onchange = () => {
    if (guidanceLevel.value === "complete" || guidanceLevel.value === "reduced" || guidanceLevel.value === "off") {
      deps.contextualGuidance.setLevel(guidanceLevel.value);
      deps.onGuidanceChanged();
    }
  };
  $("settings-guidance-reset").addEventListener("click", () => {
    deps.contextualGuidance.restore();
    deps.onGuidanceChanged();
  });

  function openSettings(focusId = "theme") {
    deps.closeEditorOptions();
    if (!settingsDialog.open) settingsDialog.showModal();
    $(focusId)?.focus();
  }

  function closeSettings() {
    if (settingsDialog.open) settingsDialog.close();
  }

  $("settings-reset-layout").onclick = deps.resetLayout;
  settingsDialog.addEventListener("close", deps.onSettingsClose);

  const themeSelect = $<HTMLSelectElement>("theme");
  const themeEditor = mountThemeEditor(themeSelect, deps.applyTheme);
  themeSelect.value = themeChoice();
  themeSelect.onchange = () => {
    deps.applyTheme(themeSelect.value);
    deps.restyleSplitEditor();
  };
  function openThemeEditor() {
    closeSettings();
    themeEditor.open();
  }
  $("editor-themes").onclick = openThemeEditor;

  mountFontSizeControls(["editor-font", "console-font"]);
  const consoleFontInput = $<HTMLInputElement>("console-font");
  const settingsConsoleFontInput = $<HTMLInputElement>("settings-console-font");
  const tipsStartupInput = $<HTMLInputElement>("tips-startup");
  const settingsTipsStartupInput = $<HTMLInputElement>("settings-tips-startup");

  const wordWrapInput = $<HTMLInputElement>("editor-word-wrap");
  const tabSizeSelect = $<HTMLSelectElement>("editor-tab-size");
  const initialPreferences = deps.getEditorPreferences();
  wordWrapInput.checked = initialPreferences.wordWrap;
  tabSizeSelect.value = String(initialPreferences.tabSize);
  wordWrapInput.onchange = () =>
    deps.applyEditorPreferences({ ...deps.getEditorPreferences(), wordWrap: wordWrapInput.checked });
  tabSizeSelect.onchange = () =>
    deps.applyEditorPreferences({ ...deps.getEditorPreferences(), tabSize: normalizeTabSize(tabSizeSelect.value) });

  const sharedPreferences = createPreferencesStore({
    consoleFont: consoleFontInput.value,
    tipsStartup: tipsStartupInput.checked,
  });

  const applyConsoleFont = (rawValue: string) => {
    const normalized = applyFontSizePreference("console-font", Number(rawValue));
    consoleFontInput.value = normalized;
    settingsConsoleFontInput.value = normalized;
    return normalized;
  };

  settingsConsoleFontInput.value = consoleFontInput.value;
  sharedPreferences.subscribe("consoleFont", (value) => {
    applyConsoleFont(value);
  });
  consoleFontInput.onchange = () => {
    sharedPreferences.set("consoleFont", applyConsoleFont(consoleFontInput.value));
  };
  settingsConsoleFontInput.onchange = () => {
    sharedPreferences.set("consoleFont", applyConsoleFont(settingsConsoleFontInput.value));
  };

  settingsTipsStartupInput.checked = tipsStartupInput.checked;
  sharedPreferences.subscribe("tipsStartup", (checked) => {
    tipsStartupInput.checked = checked;
    settingsTipsStartupInput.checked = checked;
    try {
      localStorage.setItem("ferro.tips.showOnStartup", String(checked));
    } catch {
      // A preferência vale nesta sessão.
    }
  });
  tipsStartupInput.onchange = () => sharedPreferences.set("tipsStartup", tipsStartupInput.checked);
  settingsTipsStartupInput.onchange = () => sharedPreferences.set("tipsStartup", settingsTipsStartupInput.checked);

  return {
    openSettings,
    closeSettings,
    openThemeEditor,
    syncEditorPreferences(next: EditorPreferences) {
      wordWrapInput.checked = next.wordWrap;
      tabSizeSelect.value = String(next.tabSize);
    },
  };
}
