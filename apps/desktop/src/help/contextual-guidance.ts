export type ContextualHelpLevel = "complete" | "reduced" | "off";

const levelKey = "ferro.contextualHelp.level";
const dismissedKey = "ferro.contextualHelp.dismissed";
const usedKey = "ferro.contextualHelp.used";

type StorageLike = Pick<Storage, "getItem" | "setItem" | "removeItem">;

function read(storage: StorageLike | null, key: string): string | null {
  try {
    return storage?.getItem(key) ?? null;
  } catch {
    return null;
  }
}

function write(storage: StorageLike | null, key: string, value: string): void {
  try {
    storage?.setItem(key, value);
  } catch {
    // Mantém a preferência em memória quando o armazenamento não está disponível.
  }
}

function appStorage(): StorageLike | null {
  try {
    return globalThis.localStorage;
  } catch {
    return null;
  }
}

function parseDismissed(value: string | null): Set<string> {
  if (!value) return new Set();
  try {
    const parsed: unknown = JSON.parse(value);
    return Array.isArray(parsed)
      ? new Set(parsed.filter((item): item is string => typeof item === "string"))
      : new Set();
  } catch {
    return new Set();
  }
}

/** Preferências locais de ajuda contextual, sem acoplar a escolha ao projeto aberto. */
export function createContextualGuidance(storage: StorageLike | null = appStorage()) {
  const storedLevel = read(storage, levelKey);
  let currentLevel: ContextualHelpLevel =
    storedLevel === "reduced" || storedLevel === "off" ? storedLevel : "complete";
  const dismissed = parseDismissed(read(storage, dismissedKey));
  const used = parseDismissed(read(storage, usedKey));

  return {
    level(): ContextualHelpLevel {
      return currentLevel;
    },
    setLevel(level: ContextualHelpLevel): void {
      currentLevel = level;
      write(storage, levelKey, level);
    },
    isDismissed(id: string): boolean {
      return dismissed.has(id);
    },
    dismiss(id: string): void {
      dismissed.add(id);
      write(storage, dismissedKey, JSON.stringify([...dismissed]));
    },
    isUsed(id: string): boolean {
      return used.has(id);
    },
    markUsed(id: string): void {
      used.add(id);
      write(storage, usedKey, JSON.stringify([...used]));
    },
    restore(): void {
      dismissed.clear();
      used.clear();
      try {
        storage?.removeItem(dismissedKey);
        storage?.removeItem(usedKey);
      } catch {
        // A restauração ainda vale para a sessão atual.
      }
    },
  };
}
