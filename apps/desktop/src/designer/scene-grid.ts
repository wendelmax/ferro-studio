/** Geometria da grade do editor de cenas, sempre em coordenadas lógicas. */
export const DEFAULT_SCENE_GRID_STEP = 24;

export type ScenePoint = { x: number; y: number };
export type SceneRect = { x: number; y: number; width: number; height: number };

export function snapScenePoint(point: ScenePoint, step: number): ScenePoint {
  const safeStep = Number.isFinite(step) && step > 0 ? step : DEFAULT_SCENE_GRID_STEP;
  return {
    x: Math.max(0, Math.round(point.x / safeStep) * safeStep),
    y: Math.max(0, Math.round(point.y / safeStep) * safeStep),
  };
}

/** Converte o ponteiro do viewport para coordenadas lógicas, sem depender do zoom. */
export function sceneLogicalPoint(
  client: ScenePoint,
  stage: Pick<DOMRect, "left" | "top" | "width" | "height">,
  logical: Pick<SceneRect, "width" | "height">,
  grab: ScenePoint,
): ScenePoint {
  const scaleX = stage.width / logical.width || 1;
  const scaleY = stage.height / logical.height || 1;
  return {
    x: (client.x - stage.left) / scaleX - grab.x,
    y: (client.y - stage.top) / scaleY - grab.y,
  };
}

/** Guia central simples, para orientar alinhamento sem alterar a geometria. */
export function sceneAlignmentGuides(rect: SceneRect, stage: Pick<SceneRect, "width" | "height">) {
  const guides: Array<"vertical" | "horizontal"> = [];
  if (Math.abs(rect.x + rect.width / 2 - stage.width / 2) <= 4) guides.push("vertical");
  if (Math.abs(rect.y + rect.height / 2 - stage.height / 2) <= 4) guides.push("horizontal");
  return guides;
}
