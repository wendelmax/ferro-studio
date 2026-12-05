// Tamanho das fontes do editor e do console, salvo entre sessões.

const MIN_SIZE = 10;
const MAX_SIZE = 50;
const FALLBACK_SIZE = 12;

/** Limita o tamanho digitado ao intervalo aceito. */
export function clampFontSize(value: number): number {
  return Math.round(Math.max(MIN_SIZE, Math.min(MAX_SIZE, value || FALLBACK_SIZE)));
}

/** Aplica o tamanho da fonte na variável CSS `--id` e persiste em `ferro.id`. */
export function applyFontSizePreference(id: string, rawValue: number, persist = true): string {
  const value = String(clampFontSize(rawValue));
  document.documentElement.style.setProperty(`--${id}`, `${value}px`);
  if (persist) {
    try {
      localStorage.setItem(`ferro.${id}`, value);
    } catch {
      // A preferência vale nesta sessão.
    }
  }
  return value;
}

/** Liga cada campo `id` à variável CSS `--id` e à preferência `ferro.id`. */
export function mountFontSizeControls(ids: readonly string[]) {
  for (const id of ids) {
    const input = document.getElementById(id) as HTMLInputElement;
    const key = `ferro.${id}`;
    try {
      input.value = localStorage.getItem(key) ?? input.value;
    } catch {
      // O ajuste manual permanece disponível.
    }
    input.value = applyFontSizePreference(id, input.valueAsNumber, false);
    input.onchange = () => {
      input.value = applyFontSizePreference(id, input.valueAsNumber, true);
    };
  }
}
