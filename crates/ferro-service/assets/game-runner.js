(() => {
  "use strict";

  const decoder = new TextDecoder();
  const encoder = new TextEncoder();

  function argbToCss(argb, opacity) {
    const u = argb >>> 0;
    const r = (u >> 16) & 255;
    const g = (u >> 8) & 255;
    const b = u & 255;
    const a = Math.max(0, Math.min(1, (opacity ?? 255) / 255));
    return `rgba(${r}, ${g}, ${b}, ${a})`;
  }

  function makeFillStyle(ctx, paint, x, y, w, h) {
    if (paint?.kind !== "gradient") {
      return argbToCss(paint?.color ?? 0xff000000, paint?.opacity ?? 255);
    }
    const c1 = argbToCss(paint.start, paint.opacity);
    const c2 = argbToCss(paint.end, paint.opacity);
    let grad;
    switch (paint.direction) {
      case 1:
        grad = ctx.createLinearGradient(x + w, y, x, y);
        break;
      case 2:
        grad = ctx.createLinearGradient(x, y + h, x, y);
        break;
      case 3:
        grad = ctx.createLinearGradient(x, y, x, y + h);
        break;
      case 4:
        grad = ctx.createLinearGradient(x, y, x + w, y + h);
        break;
      case 5:
        grad = ctx.createLinearGradient(x + w, y, x, y + h);
        break;
      case 6:
        grad = ctx.createLinearGradient(x, y + h, x + w, y);
        break;
      case 7:
        grad = ctx.createLinearGradient(x + w, y + h, x, y);
        break;
      default:
        grad = ctx.createLinearGradient(x, y, x + w, y);
        break;
    }
    grad.addColorStop(0, c1);
    grad.addColorStop(1, c2);
    return grad;
  }

  function mapKeyToVk(e) {
    switch (e.code) {
      case "ArrowLeft":
        return 37;
      case "ArrowUp":
        return 38;
      case "ArrowRight":
        return 39;
      case "ArrowDown":
        return 40;
      case "Space":
        return 32;
      case "Enter":
      case "NumpadEnter":
        return 10;
      case "Escape":
        return 27;
      case "Backspace":
        return 8;
      case "Tab":
        return 9;
      case "ShiftLeft":
      case "ShiftRight":
        return 16;
      case "ControlLeft":
      case "ControlRight":
        return 17;
      case "AltLeft":
      case "AltRight":
        return 18;
      case "Delete":
        return 127;
      case "Home":
        return 36;
      case "End":
        return 35;
      case "PageUp":
        return 33;
      case "PageDown":
        return 34;
      case "Insert":
        return 155;
      default: {
        if (e.code?.startsWith("Key") && e.code.length === 4) {
          return e.code.charCodeAt(3);
        }
        if (e.code?.startsWith("Digit") && e.code.length === 6) {
          return e.code.charCodeAt(5);
        }
        return e.keyCode || 0;
      }
    }
  }

  async function loadWasm(url) {
    const imports = {};
    let result;
    if (typeof WebAssembly.instantiateStreaming === "function") {
      try {
        result = await WebAssembly.instantiateStreaming(fetch(url), imports);
      } catch {
        const bytes = await (await fetch(url)).arrayBuffer();
        result = await WebAssembly.instantiate(bytes, imports);
      }
    } else {
      const bytes = await (await fetch(url)).arrayBuffer();
      result = await WebAssembly.instantiate(bytes, imports);
    }
    const exports = result.instance.exports;

    function callWithStr(fn, ...argsAndStr) {
      const str = argsAndStr.pop();
      const bytes = encoder.encode(str);
      const ptr = exports.ferro_alloc(bytes.length || 1);
      if (bytes.length > 0) {
        new Uint8Array(exports.memory.buffer, ptr, bytes.length).set(bytes);
      }
      try {
        fn(...argsAndStr, ptr, bytes.length);
      } finally {
        exports.ferro_free(ptr, bytes.length || 1);
      }
      const resPtr = exports.ferro_result_ptr();
      const resLen = exports.ferro_result_len();
      const out = decoder.decode(new Uint8Array(exports.memory.buffer, resPtr, resLen));
      return JSON.parse(out);
    }

    return {
      gameStart: (payload) => callWithStr(exports.ferro_game_start, JSON.stringify(payload)),
      gameStep: (session, input) => callWithStr(exports.ferro_game_step, session, JSON.stringify(input)),
      gameClose: (session) => {
        exports.ferro_game_close(session);
        const resPtr = exports.ferro_result_ptr();
        const resLen = exports.ferro_result_len();
        return JSON.parse(decoder.decode(new Uint8Array(exports.memory.buffer, resPtr, resLen)));
      },
    };
  }

  function createAudioEngine(audioBuffers) {
    const AudioCtx = window.AudioContext || window.webkitAudioContext;
    const ctx = AudioCtx ? new AudioCtx() : null;
    const active = new Map();

    function unlock() {
      if (ctx && ctx.state === "suspended") {
        ctx.resume().catch(() => {});
      }
    }

    function handle(cmd) {
      if (!ctx) return;
      unlock();
      if (cmd.op === "play") {
        const buf = audioBuffers.get(cmd.path);
        if (!buf) return;
        const prev = active.get(cmd.id);
        if (prev) {
          try {
            prev.source.stop();
          } catch {}
        }
        const source = ctx.createBufferSource();
        source.buffer = buf;
        source.loop = !!cmd.loop;
        const gain = ctx.createGain();
        gain.gain.value = Math.max(0, Math.min(1, (cmd.volume ?? 100) / 100));
        source.connect(gain);
        gain.connect(ctx.destination);
        source.start();
        active.set(cmd.id, { source, gain });
      } else if (cmd.op === "stop" || cmd.op === "pause") {
        const entry = active.get(cmd.id);
        if (entry) {
          try {
            entry.source.stop();
          } catch {}
          active.delete(cmd.id);
        }
      } else if (cmd.op === "volume") {
        const entry = active.get(cmd.id);
        if (entry) {
          entry.gain.gain.value = Math.max(0, Math.min(1, (cmd.volume ?? 100) / 100));
        }
      } else if (cmd.op === "tone") {
        const osc = ctx.createOscillator();
        const gain = ctx.createGain();
        osc.type = "sine";
        osc.frequency.value = cmd.frequency;
        gain.gain.value = Math.max(0, Math.min(1, ((cmd.volume ?? 100) / 100) * 0.2));
        osc.connect(gain);
        gain.connect(ctx.destination);
        const now = ctx.currentTime;
        osc.start(now);
        osc.stop(now + cmd.durationMs / 1000);
      } else if (cmd.op === "noise") {
        const len = Math.max(1, Math.floor((ctx.sampleRate * cmd.durationMs) / 1000));
        const buffer = ctx.createBuffer(1, len, ctx.sampleRate);
        const data = buffer.getChannelData(0);
        for (let i = 0; i < len; i++) {
          data[i] = (Math.random() * 2 - 1) * 0.2;
        }
        const source = ctx.createBufferSource();
        source.buffer = buffer;
        const filter = ctx.createBiquadFilter();
        filter.type = "lowpass";
        filter.frequency.value = 150 * 60 ** ((cmd.brightness ?? 50) / 100);
        const gain = ctx.createGain();
        gain.gain.value = Math.max(0, Math.min(1, (cmd.volume ?? 100) / 100));
        source.connect(filter);
        filter.connect(gain);
        gain.connect(ctx.destination);
        source.start();
      }
    }

    return { ctx, unlock, handle };
  }

  function renderDraws(ctx, canvas, draws, loadedImages) {
    for (const cmd of draws) {
      switch (cmd.op) {
        case "clear": {
          ctx.save();
          ctx.setTransform(1, 0, 0, 1, 0, 0);
          ctx.fillStyle = makeFillStyle(ctx, cmd.paint, 0, 0, canvas.width, canvas.height);
          ctx.fillRect(0, 0, canvas.width, canvas.height);
          ctx.restore();
          break;
        }
        case "rect": {
          ctx.save();
          const cx = cmd.x + cmd.w / 2;
          const cy = cmd.y + cmd.h / 2;
          if (cmd.rotation) {
            ctx.translate(cx, cy);
            ctx.rotate((cmd.rotation * Math.PI) / 180);
            ctx.translate(-cx, -cy);
          }
          ctx.beginPath();
          if (cmd.rounded && typeof ctx.roundRect === "function") {
            ctx.roundRect(cmd.x, cmd.y, cmd.w, cmd.h, Math.min(cmd.w, cmd.h) * 0.2);
          } else {
            ctx.rect(cmd.x, cmd.y, cmd.w, cmd.h);
          }
          const style = makeFillStyle(ctx, cmd.paint, cmd.x, cmd.y, cmd.w, cmd.h);
          if (cmd.filled) {
            ctx.fillStyle = style;
            ctx.fill();
          } else {
            ctx.strokeStyle = style;
            ctx.lineWidth = 1;
            ctx.stroke();
          }
          ctx.restore();
          break;
        }
        case "ellipse": {
          ctx.save();
          const rx = cmd.w / 2;
          const ry = cmd.h / 2;
          const cx = cmd.x + rx;
          const cy = cmd.y + ry;
          if (cmd.rotation) {
            ctx.translate(cx, cy);
            ctx.rotate((cmd.rotation * Math.PI) / 180);
            ctx.translate(-cx, -cy);
          }
          ctx.beginPath();
          ctx.ellipse(cx, cy, Math.abs(rx), Math.abs(ry), 0, 0, Math.PI * 2);
          const style = makeFillStyle(ctx, cmd.paint, cmd.x, cmd.y, cmd.w, cmd.h);
          if (cmd.filled) {
            ctx.fillStyle = style;
            ctx.fill();
          } else {
            ctx.strokeStyle = style;
            ctx.lineWidth = 1;
            ctx.stroke();
          }
          ctx.restore();
          break;
        }
        case "line": {
          ctx.save();
          ctx.strokeStyle = makeFillStyle(
            ctx,
            cmd.paint,
            Math.min(cmd.x1, cmd.x2),
            Math.min(cmd.y1, cmd.y2),
            Math.abs(cmd.x2 - cmd.x1) || 1,
            Math.abs(cmd.y2 - cmd.y1) || 1,
          );
          ctx.lineWidth = 1;
          ctx.beginPath();
          ctx.moveTo(cmd.x1, cmd.y1);
          ctx.lineTo(cmd.x2, cmd.y2);
          ctx.stroke();
          ctx.restore();
          break;
        }
        case "point": {
          ctx.fillStyle = makeFillStyle(ctx, cmd.paint, cmd.x, cmd.y, 1, 1);
          ctx.fillRect(cmd.x, cmd.y, 1, 1);
          break;
        }
        case "polygon": {
          if (!cmd.points || cmd.points.length < 3) break;
          ctx.save();
          ctx.beginPath();
          ctx.moveTo(cmd.points[0][0], cmd.points[0][1]);
          for (let i = 1; i < cmd.points.length; i++) {
            ctx.lineTo(cmd.points[i][0], cmd.points[i][1]);
          }
          ctx.closePath();
          const style = makeFillStyle(ctx, cmd.paint, 0, 0, canvas.width, canvas.height);
          if (cmd.filled) {
            ctx.fillStyle = style;
            ctx.fill();
          } else {
            ctx.strokeStyle = style;
            ctx.stroke();
          }
          ctx.restore();
          break;
        }
        case "text": {
          ctx.save();
          const prefix = [cmd.italic ? "italic" : "", cmd.bold ? "bold" : ""].filter(Boolean).join(" ");
          const size = cmd.size || 16;
          ctx.font = `${prefix ? `${prefix} ` : ""}${size}px ${cmd.font || "sans-serif"}`;
          ctx.textBaseline = "top";
          ctx.fillStyle = makeFillStyle(ctx, cmd.paint, cmd.x, cmd.y, 200, size);
          if (cmd.rotation) {
            ctx.translate(cmd.x, cmd.y);
            ctx.rotate((cmd.rotation * Math.PI) / 180);
            ctx.fillText(cmd.text, 0, 0);
          } else {
            ctx.fillText(cmd.text, cmd.x, cmd.y);
          }
          ctx.restore();
          break;
        }
        case "image": {
          const img = loadedImages.get(cmd.path);
          if (!img) break;
          ctx.save();
          ctx.globalAlpha = Math.max(0, Math.min(1, (cmd.opacity ?? 255) / 255));
          if (cmd.rotation) {
            const cx = cmd.x + img.width / 2;
            const cy = cmd.y + img.height / 2;
            ctx.translate(cx, cy);
            ctx.rotate((cmd.rotation * Math.PI) / 180);
            ctx.drawImage(img, -img.width / 2, -img.height / 2);
          } else {
            ctx.drawImage(img, cmd.x, cmd.y);
          }
          ctx.restore();
          break;
        }
        case "image_part": {
          const img = loadedImages.get(cmd.path);
          if (!img) break;
          ctx.save();
          ctx.globalAlpha = Math.max(0, Math.min(1, (cmd.opacity ?? 255) / 255));
          ctx.drawImage(img, cmd.sx, cmd.sy, cmd.w, cmd.h, cmd.x, cmd.y, cmd.w, cmd.h);
          ctx.restore();
          break;
        }
      }
    }
  }

  window.FerroWebGame = {
    async run(canvas) {
      const [wasm, gameConfig] = await Promise.all([
        loadWasm("./ferro_wasm.wasm"),
        fetch("./game.json").then((r) => {
          if (!r.ok) throw new Error(`Falha ao carregar game.json (${r.status})`);
          return r.json();
        }),
      ]);

      canvas.width = gameConfig.width || 800;
      canvas.height = gameConfig.height || 600;
      if (gameConfig.title) document.title = gameConfig.title;

      const loadedImages = new Map();
      const imageMeta = {};
      const audioBuffers = new Map();
      const soundMeta = {};
      const audioEngine = createAudioEngine(audioBuffers);
      audioEngine.unlock();

      const resources = gameConfig.resources || [];
      await Promise.all(
        resources.map(async (res) => {
          const lower = res.toLowerCase();
          if (/\.(png|jpe?g|gif|bmp|webp|svg)$/.test(lower)) {
            await new Promise((resolve) => {
              const img = new Image();
              img.onload = () => {
                loadedImages.set(res, img);
                imageMeta[res] = { width: img.naturalWidth || img.width, height: img.naturalHeight || img.height };
                resolve();
              };
              img.onerror = () => resolve();
              img.src = `./${res}`;
            });
          } else if (/\.(wav|ogg|mp3|flac)$/.test(lower)) {
            soundMeta[res] = { durationMs: 0 };
            if (audioEngine.ctx) {
              try {
                const buf = await (await fetch(`./${res}`)).arrayBuffer();
                const decoded = await audioEngine.ctx.decodeAudioData(buf);
                audioBuffers.set(res, decoded);
                soundMeta[res] = { durationMs: Math.round(decoded.duration * 1000) };
              } catch {
                // Ignora erro de decodificação de áudio sem travar o jogo.
              }
            }
          }
        }),
      );

      const started = wasm.gameStart({
        module: gameConfig.module,
        width: canvas.width,
        height: canvas.height,
        title: gameConfig.title || "",
        images: imageMeta,
        sounds: soundMeta,
      });
      if (!started.ok) {
        throw new Error(started.error || "Não foi possível iniciar o jogo.");
      }

      const session = started.session;
      const ctx = canvas.getContext("2d");
      if (started.draws) renderDraws(ctx, canvas, started.draws, loadedImages);
      if (started.audio) started.audio.forEach(audioEngine.handle);
      document.documentElement.dataset.ferroStarted = "true";

      const keysDown = new Set();
      let mouseX = 0;
      let mouseY = 0;
      const mouseButtons = [false, false, false];

      window.addEventListener("keydown", (e) => {
        const vk = mapKeyToVk(e);
        if (vk) keysDown.add(vk);
        if ([32, 37, 38, 39, 40].includes(vk)) e.preventDefault();
      });
      window.addEventListener("keyup", (e) => {
        const vk = mapKeyToVk(e);
        if (vk) keysDown.delete(vk);
      });
      window.addEventListener("blur", () => {
        keysDown.clear();
        mouseButtons[0] = mouseButtons[1] = mouseButtons[2] = false;
      });
      canvas.addEventListener("mousemove", (e) => {
        const rect = canvas.getBoundingClientRect();
        mouseX = Math.round(((e.clientX - rect.left) * canvas.width) / (rect.width || 1));
        mouseY = Math.round(((e.clientY - rect.top) * canvas.height) / (rect.height || 1));
      });
      canvas.addEventListener("mousedown", (e) => {
        if (e.button >= 0 && e.button <= 2) mouseButtons[e.button] = true;
      });
      window.addEventListener("mouseup", (e) => {
        if (e.button >= 0 && e.button <= 2) mouseButtons[e.button] = false;
      });

      let last = performance.now();
      let running = true;
      function frame(now) {
        if (!running) return;
        const dt = Math.min(0.1, Math.max(0.001, (now - last) / 1000));
        last = now;
        const step = wasm.gameStep(session, {
          dt,
          keysDown: Array.from(keysDown),
          mouseX,
          mouseY,
          mouseButtons,
        });
        if (!step.ok) {
          running = false;
          console.error("Erro no jogo Ferro:", step.error);
          return;
        }
        if (step.width && step.height && (canvas.width !== step.width || canvas.height !== step.height)) {
          canvas.width = step.width;
          canvas.height = step.height;
        }
        if (step.draws) renderDraws(ctx, canvas, step.draws, loadedImages);
        if (step.audio) step.audio.forEach(audioEngine.handle);
        requestAnimationFrame(frame);
      }
      requestAnimationFrame(frame);
    },
  };
})();
