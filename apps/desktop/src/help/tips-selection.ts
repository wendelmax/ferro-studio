import type { TipCategory, TipItem } from "./tips-catalog.ts";

export interface TipState {
  seen: string[];
  recent: string[];
  lastId: string | null;
}

export interface TipsStateV1 {
  category: TipCategory;
  syntax: TipState;
  ide: TipState;
}

const RECENT_LIMIT = 5;

function emptyTipState(): TipState {
  return { seen: [], recent: [], lastId: null };
}

export function emptyTipsState(): TipsStateV1 {
  return {
    category: "syntax",
    syntax: emptyTipState(),
    ide: emptyTipState(),
  };
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

function knownIds(value: unknown, ids: readonly string[]): string[] {
  if (!Array.isArray(value)) {
    return [];
  }
  const known = new Set(ids);
  return value.filter((id): id is string => typeof id === "string" && known.has(id));
}

function knownId(value: unknown, ids: readonly string[]): string | null {
  return typeof value === "string" && ids.includes(value) ? value : null;
}

function normalizeTipState(value: unknown, ids: readonly string[]): TipState {
  const source = isRecord(value) ? value : {};
  return {
    seen: knownIds(source.seen, ids),
    recent: knownIds(source.recent, ids).slice(-RECENT_LIMIT),
    lastId: knownId(source.lastId, ids),
  };
}

export function loadTipsState(
  raw: string | null,
  idsByCategory: Record<TipCategory, readonly string[]>,
): TipsStateV1 {
  if (typeof raw !== "string") {
    return emptyTipsState();
  }
  let parsed: unknown;
  try {
    parsed = JSON.parse(raw);
  } catch {
    return emptyTipsState();
  }
  if (!isRecord(parsed)) {
    return emptyTipsState();
  }
  const category: TipCategory = parsed.category === "ide" ? "ide" : "syntax";
  return {
    category,
    syntax: normalizeTipState(parsed.syntax, idsByCategory.syntax ?? []),
    ide: normalizeTipState(parsed.ide, idsByCategory.ide ?? []),
  };
}

export function saveTipsState(state: TipsStateV1): string {
  return JSON.stringify(state);
}

export function setTipsCategory(state: TipsStateV1, category: TipCategory): TipsStateV1 {
  return { ...state, category };
}

export function pickRandomTip(
  items: readonly TipItem[],
  state: TipsStateV1,
  rng: () => number = Math.random,
): { tip: TipItem; state: TipsStateV1 } {
  const category = state.category;
  const pool = items.filter((item) => item.category === category);
  if (pool.length === 0) {
    throw new Error(`Nenhuma dica disponível para a categoria "${category}".`);
  }

  const current = state[category];
  const seen = new Set(current.seen);
  const recent = new Set(current.recent);
  const outsideBoth = pool.filter((item) => !recent.has(item.id) && item.id !== current.lastId);
  const outsideLast = pool.filter((item) => item.id !== current.lastId);
  const candidates =
    outsideBoth.length > 0 ? outsideBoth : outsideLast.length > 0 ? outsideLast : pool;

  const unseen = candidates.filter((item) => !seen.has(item.id));
  const chooseFrom = unseen.length > 0 ? unseen : candidates;
  const index = Math.min(chooseFrom.length - 1, Math.floor(rng() * chooseFrom.length));
  const tip = chooseFrom[index];

  const nextSeen = unseen.length > 0 ? [...current.seen, tip.id] : [tip.id];
  const nextRecent = [...current.recent.filter((id) => id !== tip.id), tip.id].slice(-RECENT_LIMIT);
  const nextTipState: TipState = {
    seen: nextSeen,
    recent: nextRecent,
    lastId: tip.id,
  };

  return category === "ide"
    ? { tip, state: { ...state, ide: nextTipState } }
    : { tip, state: { ...state, syntax: nextTipState } };
}
