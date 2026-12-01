export type HomeView = "start" | "learn" | "examples";

const HOME_VIEWS: readonly HomeView[] = ["start", "learn", "examples"];

export function nextHomeView(view: HomeView, direction: "left" | "right"): HomeView {
  const index = HOME_VIEWS.indexOf(view);
  const offset = direction === "right" ? 1 : -1;
  return HOME_VIEWS[(index + offset + HOME_VIEWS.length) % HOME_VIEWS.length]!;
}
