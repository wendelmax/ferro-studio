// Estado reativo simples de preferências compartilhadas entre controles da interface.

export interface PreferencesStore<T extends Record<string, unknown>> {
  get<K extends keyof T>(key: K): T[K];
  set<K extends keyof T>(key: K, value: T[K]): void;
  subscribe<K extends keyof T>(key: K, listener: (value: T[K]) => void): () => void;
}

/** Cria uma store reativa em memória para sincronizar preferências sem eventos DOM sintéticos. */
export function createPreferencesStore<T extends Record<string, unknown>>(
  initial: T,
): PreferencesStore<T> {
  const state: T = { ...initial };
  const listeners = new Map<keyof T, Set<(value: T[keyof T]) => void>>();

  return {
    get(key) {
      return state[key];
    },
    set(key, value) {
      if (Object.is(state[key], value)) return;
      state[key] = value;
      const subscribers = listeners.get(key);
      if (!subscribers) return;
      for (const listener of subscribers) {
        listener(value);
      }
    },
    subscribe(key, listener) {
      let subscribers = listeners.get(key);
      if (!subscribers) {
        subscribers = new Set();
        listeners.set(key, subscribers);
      }
      subscribers.add(listener as (value: T[keyof T]) => void);
      return () => {
        subscribers?.delete(listener as (value: T[keyof T]) => void);
      };
    },
  };
}
