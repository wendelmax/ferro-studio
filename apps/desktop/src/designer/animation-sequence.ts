export const MAX_ANIMATION_FRAMES = 120;
export const MAX_ANIMATION_PIXELS = 16_000_000;

export type AnimationFrameSize = { width: number; height: number };
export type AnimationAdvance = { frame: number; elapsed: number; playing: boolean };

export function animationSequenceError(frames: readonly AnimationFrameSize[]): string | null {
  if (frames.length === 0) return "Selecione pelo menos uma imagem.";
  if (frames.length > MAX_ANIMATION_FRAMES) return `A prévia aceita no máximo ${MAX_ANIMATION_FRAMES} quadros.`;
  const pixels = frames.reduce((total, frame) => total + frame.width * frame.height, 0);
  if (
    frames.some(
      (frame) =>
        !Number.isSafeInteger(frame.width) ||
        !Number.isSafeInteger(frame.height) ||
        frame.width < 1 ||
        frame.height < 1,
    ) ||
    pixels > MAX_ANIMATION_PIXELS
  )
    return `A prévia é limitada a ${MAX_ANIMATION_PIXELS.toLocaleString("pt-BR")} pixels.`;
  return null;
}

/** Avança uma sequência sem perder o tempo excedente quando um quadro é curto. */
export function advanceAnimation(
  durations: readonly number[],
  frame: number,
  elapsed: number,
  loop: boolean,
): AnimationAdvance {
  if (durations.length === 0) return { frame: 0, elapsed: 0, playing: false };
  const normalized = durations.map((duration) => Math.max(10, duration || 100));
  let current = Math.min(Math.max(Math.trunc(frame), 0), normalized.length - 1);
  let remaining = Math.max(0, Number.isFinite(elapsed) ? elapsed : 0);
  if (loop) {
    const start = normalized.slice(0, current).reduce((total, duration) => total + duration, 0);
    const total = normalized.reduce((sum, duration) => sum + duration, 0);
    let position = (start + remaining) % total;
    current = 0;
    while (position >= normalized[current]) {
      position -= normalized[current];
      current += 1;
    }
    return { frame: current, elapsed: position, playing: true };
  }
  while (remaining >= normalized[current]) {
    remaining -= normalized[current];
    if (current === normalized.length - 1) return { frame: current, elapsed: 0, playing: false };
    current += 1;
  }
  return { frame: current, elapsed: remaining, playing: true };
}
