export type SplitOrientation = "side-by-side" | "stacked";

export function createSplitOrientation() {
  let orientation: SplitOrientation = "side-by-side";
  return {
    current: () => orientation,
    toggle: () => {
      orientation = orientation === "side-by-side" ? "stacked" : "side-by-side";
      return orientation;
    },
    reset: () => {
      orientation = "side-by-side";
    },
  };
}

export function splitOrientationButtonState(orientation: SplitOrientation) {
  const label =
    orientation === "side-by-side" ? "Empilhar editores" : "Colocar editores lado a lado";
  return { label, title: label, pressed: orientation === "stacked" };
}
