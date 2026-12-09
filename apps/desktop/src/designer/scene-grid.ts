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

export type SceneGuide = { axis: "vertical" | "horizontal"; position: number };

/** Closest matching edge/center line against the stage and peer object rectangles. */
export function sceneAlignmentGuides(
  rect: SceneRect,
  stage: Pick<SceneRect, "width" | "height">,
  peers: readonly SceneRect[],
  tolerance = 4,
): SceneGuide[] {
  const targetsX = [0, stage.width / 2, stage.width];
  const targetsY = [0, stage.height / 2, stage.height];
  for (const peer of peers) {
    targetsX.push(peer.x, peer.x + peer.width / 2, peer.x + peer.width);
    targetsY.push(peer.y, peer.y + peer.height / 2, peer.y + peer.height);
  }
  const closest = (moving: number[], targets: number[]) => {
    let match: { position: number; delta: number } | null = null;
    for (const position of moving) {
      for (const target of targets) {
        const delta = Math.abs(position - target);
        if (delta <= tolerance && (!match || delta < match.delta)) match = { position: target, delta };
      }
    }
    return match?.position;
  };
  const x = closest([rect.x, rect.x + rect.width / 2, rect.x + rect.width], targetsX);
  const y = closest([rect.y, rect.y + rect.height / 2, rect.y + rect.height], targetsY);
  return [
    ...(x === undefined ? [] : [{ axis: "vertical" as const, position: x }]),
    ...(y === undefined ? [] : [{ axis: "horizontal" as const, position: y }]),
  ];
}
