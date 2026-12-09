export type PreviewSize = { width: number; height: number };

export type PreviewPreset = PreviewSize & { id: string; label: string };

export const PREVIEW_PRESETS: readonly PreviewPreset[] = [
  { id: "small", label: "Pequena — 320 × 240", width: 320, height: 240 },
  { id: "vga", label: "VGA — 640 × 480", width: 640, height: 480 },
  { id: "svga", label: "Padrão — 800 × 600", width: 800, height: 600 },
  { id: "hd", label: "HD — 1024 × 768", width: 1024, height: 768 },
];

export type PreviewBounds = { left: number; top: number; right: number; bottom: number };

export type OverflowControl = {
  path: string;
  name: string | null;
  tag: string;
  bounds: PreviewBounds;
};

export type OverflowingControl = OverflowControl & {
  clipped: Array<"left" | "right" | "top" | "bottom">;
};

export function parseCustomPreviewSize(width: string, height: string): PreviewSize | null {
  const parse = (value: string) => {
    if (!/^\d+$/.test(value)) return null;
    const number = Number(value);
    return Number.isSafeInteger(number) && number >= 1 && number <= 4096 ? number : null;
  };
  const parsedWidth = parse(width);
  const parsedHeight = parse(height);
  return parsedWidth === null || parsedHeight === null ? null : { width: parsedWidth, height: parsedHeight };
}

export function findOverflowingControls(
  windowBounds: PreviewBounds,
  controls: readonly OverflowControl[],
): OverflowingControl[] {
  const values = [windowBounds.left, windowBounds.top, windowBounds.right, windowBounds.bottom];
  if (
    !values.every(Number.isFinite) ||
    windowBounds.right <= windowBounds.left ||
    windowBounds.bottom <= windowBounds.top
  )
    return [];

  return controls.flatMap((control) => {
    const bounds = control.bounds;
    if (![bounds.left, bounds.top, bounds.right, bounds.bottom].every(Number.isFinite)) return [];
    const clipped: OverflowingControl["clipped"] = [];
    if (bounds.left < windowBounds.left) clipped.push("left");
    if (bounds.right > windowBounds.right) clipped.push("right");
    if (bounds.top < windowBounds.top) clipped.push("top");
    if (bounds.bottom > windowBounds.bottom) clipped.push("bottom");
    return clipped.length === 0 ? [] : [{ ...control, clipped }];
  });
}
