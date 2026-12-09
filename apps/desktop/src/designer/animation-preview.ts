import { advanceAnimation, animationSequenceError, MAX_ANIMATION_FRAMES } from "./animation-sequence.ts";

type LoadedFrame = {
  name: string;
  url: string;
  image: HTMLImageElement;
  width: number;
  height: number;
  duration: number;
};

export interface AnimationPreviewElements {
  trigger: HTMLButtonElement;
  dialog: HTMLDialogElement;
  fileInput: HTMLInputElement;
  choose: HTMLButtonElement;
  canvas: HTMLCanvasElement;
  frames: HTMLOListElement;
  status: HTMLElement;
  previous: HTMLButtonElement;
  play: HTMLButtonElement;
  pause: HTMLButtonElement;
  next: HTMLButtonElement;
  restart: HTMLButtonElement;
  loop: HTMLInputElement;
}

export interface AnimationPreviewRuntime {
  createImage: () => HTMLImageElement;
  createObjectURL: (file: File) => string;
  revokeObjectURL: (url: string) => void;
  requestFrame: (callback: FrameRequestCallback) => number;
  cancelFrame: (handle: number) => void;
  now: () => number;
}

const browserRuntime: AnimationPreviewRuntime = {
  createImage: () => new Image(),
  createObjectURL: (file) => URL.createObjectURL(file),
  revokeObjectURL: (url) => URL.revokeObjectURL(url),
  requestFrame: (callback) => requestAnimationFrame(callback),
  cancelFrame: (handle) => cancelAnimationFrame(handle),
  now: () => performance.now(),
};

/** Protótipo temporário: mantém a sequência somente enquanto o diálogo estiver aberto. */
export function mountAnimationPreview(
  elements: AnimationPreviewElements,
  runtime: AnimationPreviewRuntime = browserRuntime,
): { loadFiles: (files: readonly File[]) => Promise<boolean>; destroy: () => void } {
  let loaded: LoadedFrame[] = [];
  let frameIndex = 0;
  let elapsed = 0;
  let playing = false;
  let loadGeneration = 0;
  const pendingUrls = new Map<number, Set<string>>();
  let lastTimestamp: number | null = null;
  let request: number | null = null;

  function status(message: string) {
    elements.status.textContent = message;
  }

  function releaseFrames() {
    for (const frame of loaded) runtime.revokeObjectURL(frame.url);
    loaded = [];
    frameIndex = 0;
    elapsed = 0;
    elements.frames.replaceChildren();
    elements.previous.disabled = true;
    elements.next.disabled = true;
    elements.restart.disabled = true;
    const context = elements.canvas.getContext("2d");
    context?.clearRect(0, 0, elements.canvas.width, elements.canvas.height);
  }

  function releasePending(generation?: number) {
    const batches = generation === undefined ? [...pendingUrls.keys()] : [generation];
    for (const batch of batches) {
      for (const url of pendingUrls.get(batch) ?? []) runtime.revokeObjectURL(url);
      pendingUrls.delete(batch);
    }
  }

  function stop() {
    playing = false;
    lastTimestamp = null;
    if (request !== null) runtime.cancelFrame(request);
    request = null;
    elements.play.disabled = loaded.length === 0;
    elements.pause.disabled = true;
  }

  function render() {
    const frame = loaded[frameIndex];
    const context = elements.canvas.getContext("2d");
    if (!frame || !context) return;
    context.clearRect(0, 0, elements.canvas.width, elements.canvas.height);
    const scale = Math.min(elements.canvas.width / frame.width, elements.canvas.height / frame.height, 1);
    const width = Math.max(1, Math.floor(frame.width * scale));
    const height = Math.max(1, Math.floor(frame.height * scale));
    context.imageSmoothingEnabled = false;
    context.drawImage(
      frame.image,
      (elements.canvas.width - width) / 2,
      (elements.canvas.height - height) / 2,
      width,
      height,
    );
    status(`Quadro ${frameIndex + 1} de ${loaded.length} · ${frame.duration} ms · ${frame.name}`);
  }

  function renderFrameList() {
    elements.frames.replaceChildren();
    loaded.forEach((frame, index) => {
      const row = document.createElement("li");
      row.className = "animation-preview-frame";
      const show = document.createElement("button");
      show.type = "button";
      show.className = "animation-preview-frame-select";
      show.textContent = `${index + 1}. ${frame.name}`;
      show.setAttribute("aria-label", `Mostrar quadro ${index + 1}: ${frame.name}`);
      show.setAttribute("aria-current", index === frameIndex ? "true" : "false");
      show.addEventListener("click", () => {
        stop();
        frameIndex = index;
        elapsed = 0;
        render();
        renderFrameList();
      });

      const durationLabel = document.createElement("label");
      durationLabel.textContent = "Duração (ms)";
      const duration = document.createElement("input");
      duration.type = "number";
      duration.min = "10";
      duration.max = "10000";
      duration.step = "10";
      duration.value = String(frame.duration);
      duration.setAttribute("aria-label", `Duração do quadro ${index + 1} em milissegundos`);
      duration.addEventListener("change", () => {
        const parsed = Number(duration.value);
        if (!Number.isSafeInteger(parsed) || parsed < 10 || parsed > 10000) {
          duration.value = String(frame.duration);
          status("Informe uma duração inteira entre 10 e 10.000 ms.");
          return;
        }
        frame.duration = parsed;
        elapsed = 0;
        render();
      });
      durationLabel.append(duration);
      row.append(show, durationLabel);
      elements.frames.append(row);
    });
  }

  async function loadFiles(files: readonly File[]): Promise<boolean> {
    const generation = ++loadGeneration;
    releasePending();
    stop();
    releaseFrames();
    const selected = [...files]
      .filter((file) => file.type.startsWith("image/"))
      .sort((a, b) => a.name.localeCompare(b.name, undefined, { numeric: true, sensitivity: "base" }));
    if (selected.length === 0) {
      status("Selecione imagens para montar a sequência.");
      return false;
    }
    if (selected.length > MAX_ANIMATION_FRAMES) {
      status(`A prévia aceita no máximo ${MAX_ANIMATION_FRAMES} quadros.`);
      return false;
    }
    const urls = new Set<string>();
    pendingUrls.set(generation, urls);
    try {
      const next: LoadedFrame[] = [];
      for (const file of selected) {
        const url = runtime.createObjectURL(file);
        urls.add(url);
        const image = runtime.createImage();
        image.src = url;
        await image.decode();
        if (generation !== loadGeneration) {
          releasePending(generation);
          return false;
        }
        next.push({
          name: file.name,
          url,
          image,
          width: image.naturalWidth,
          height: image.naturalHeight,
          duration: 100,
        });
        const error = animationSequenceError(next);
        if (error) {
          releasePending(generation);
          status(error);
          return false;
        }
      }
      if (generation !== loadGeneration) {
        releasePending(generation);
        return false;
      }
      pendingUrls.delete(generation);
      loaded = next;
      frameIndex = 0;
      elapsed = 0;
      elements.play.disabled = false;
      elements.previous.disabled = false;
      elements.next.disabled = false;
      elements.restart.disabled = false;
      renderFrameList();
      render();
      return true;
    } catch {
      releasePending(generation);
      if (generation !== loadGeneration) return false;
      status("Não foi possível abrir uma das imagens selecionadas.");
      return false;
    }
  }

  function selectRelative(direction: -1 | 1) {
    if (loaded.length === 0) return;
    stop();
    const loop = elements.loop.checked;
    frameIndex = loop
      ? (frameIndex + direction + loaded.length) % loaded.length
      : Math.min(Math.max(frameIndex + direction, 0), loaded.length - 1);
    elapsed = 0;
    render();
    renderFrameList();
  }

  function tick(timestamp: number) {
    if (!playing || loaded.length === 0) return;
    if (lastTimestamp !== null) {
      const delta = Math.min(Math.max(0, timestamp - lastTimestamp), 250);
      const previousFrame = frameIndex;
      const advanced = advanceAnimation(
        loaded.map((frame) => frame.duration),
        frameIndex,
        elapsed + delta,
        elements.loop.checked,
      );
      frameIndex = advanced.frame;
      elapsed = advanced.elapsed;
      if (!advanced.playing) {
        stop();
        render();
        renderFrameList();
        return;
      }
      if (frameIndex !== previousFrame) {
        render();
        renderFrameList();
      }
    }
    lastTimestamp = timestamp;
    request = runtime.requestFrame(tick);
  }

  const open = () => elements.dialog.showModal();
  elements.trigger.addEventListener("click", open);
  elements.choose.addEventListener("click", () => elements.fileInput.click());
  elements.fileInput.addEventListener("change", () => {
    void loadFiles(Array.from(elements.fileInput.files ?? []));
    elements.fileInput.value = "";
  });
  elements.play.addEventListener("click", () => {
    if (loaded.length === 0 || playing) return;
    playing = true;
    elements.play.disabled = true;
    elements.pause.disabled = false;
    lastTimestamp = null;
    request = runtime.requestFrame(tick);
  });
  elements.pause.addEventListener("click", stop);
  elements.previous.addEventListener("click", () => selectRelative(-1));
  elements.next.addEventListener("click", () => selectRelative(1));
  elements.restart.addEventListener("click", () => {
    stop();
    frameIndex = 0;
    elapsed = 0;
    render();
    renderFrameList();
  });
  elements.dialog.addEventListener("close", () => {
    loadGeneration += 1;
    stop();
    releaseFrames();
    releasePending();
    status("A sequência é temporária e não altera a cena.");
  });
  elements.pause.disabled = true;
  elements.previous.disabled = true;
  elements.next.disabled = true;
  elements.restart.disabled = true;

  return {
    loadFiles,
    destroy() {
      loadGeneration += 1;
      stop();
      releaseFrames();
      releasePending();
      elements.trigger.removeEventListener("click", open);
    },
  };
}
