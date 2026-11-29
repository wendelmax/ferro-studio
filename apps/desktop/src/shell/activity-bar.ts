export interface ActivityBarButton {
  dataset: DOMStringMap;
  onclick: GlobalEventHandlers["onclick"];
  setAttribute: (name: string, value: string) => void;
}

export interface ActivityBarDependencies {
  setInspectorView: (visible: boolean) => void;
  showPanel: (panel: "learning" | "debug") => void;
  /** Página inicial: "start" (Começar) ou "learn" (Aprender: trilha e exemplos). */
  activateHome: (view: "start" | "learn") => void;
  /** Sai da página inicial de volta ao editor. */
  leaveHome?: () => void;
  showUtilities: (visible: boolean) => void;
  openSettings: () => void;
  /** A vista Aprender da página inicial está à vista. */
  isLearningActive?: () => boolean;
  /** O painel de depuração está à vista: clicar de novo no ícone oculta o painel. */
  isDebugActive?: () => boolean;
  hidePanel?: () => void;
}

/** Binds the activity rail to the current IDE views and keeps its pressed state in sync. */
export function mountActivityBar(
  buttons: Iterable<ActivityBarButton>,
  dependencies: ActivityBarDependencies,
) {
  const activities = [...buttons];
  let pressed: string | null = null;

  function setPressed(activeActivity: string | null) {
    pressed = activeActivity;
    for (const activity of activities) {
      activity.setAttribute("aria-pressed", String(activeActivity !== null && activity.dataset.activity === activeActivity));
    }
  }

  for (const button of activities) {
    button.onclick = () => {
      if (button.dataset.activity === "learn" && dependencies.isLearningActive?.() && dependencies.leaveHome) {
        setPressed(null);
        dependencies.leaveHome();
        return;
      }
      // Como no VS Code: clicar no ícone ativo recolhe a vista dele.
      if (button.dataset.activity === "debug" && pressed === "debug" && dependencies.isDebugActive?.() && dependencies.hidePanel) {
        setPressed(null);
        dependencies.hidePanel();
        return;
      }
      setPressed(button.dataset.activity ?? null);
      dependencies.setInspectorView(false);
      switch (button.dataset.activity) {
        case "learn":
          dependencies.activateHome("learn");
          break;
        case "home":
          dependencies.activateHome("start");
          break;
        case "debug":
          dependencies.showUtilities(true);
          dependencies.showPanel("debug");
          break;
        case "settings":
          dependencies.openSettings();
          break;
      }
    };
  }

  return {
    setPressed,
    /** Solta o botão se ele for uma das atividades dadas (ex.: ao sair da página inicial). */
    release(names: readonly string[]) {
      if (pressed !== null && names.includes(pressed)) setPressed(null);
    },
  };
}
