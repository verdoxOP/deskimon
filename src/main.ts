import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { loadAnim, listAnims, staticSpriteUrl, AnimMeta } from "./sprites";

interface Config {
  activePokemonId: number;
  wanderEnabled: boolean;
  typingEnabled: boolean;
  musicEnabled: boolean;
  vcEnabled: boolean;
  hideOnFullscreen: boolean;
  sleepAfterSecs: number;
  typingDecayMs: number;
  pollIntervalMs: number;
  walkSpeed: number;
  scale: number;
  vcApps: string[];
  wanderBounds: [number, number, number, number] | null;
}

type PetState = "wander" | "sleep" | "typing" | "dance" | "vc";
interface StatePayload {
  state: PetState;
  meta?: { track?: string; vcApp?: string };
}

const stage = document.getElementById("stage") as HTMLDivElement;
const spriteEl = document.getElementById("sprite") as HTMLDivElement;
const headsetEl = document.getElementById("headset") as HTMLImageElement;
const bubbleEl = document.getElementById("bubble") as HTMLDivElement;

let config: Config | null = null;
let current: PetState = "wander";
let facingLeft = false;
let wandering = false;

const VC_LINES = [
  "in a call...",
  "yapping in VC",
  "someone's mic is hot",
  "*static* ...say again?",
  "on comms, standby",
];
let bubbleIdx = 0;

// -- sprite-sheet animation --
// Real per-frame walk/idle/sleep cycles (PMDCollab SpriteCollab), stepped
// from here rather than a CSS transform trick on one static frame.
const FRAME_MS = 130;

// Different animations for the same species can use very different native
// frame canvases (Idle/Walk are typically small, ~32x40, while Attack or
// QuickStrike use much bigger canvases, e.g. 80x80 or 120x136, to leave
// room for a lunge/swing). This used to pick a fresh "fit the window" zoom
// per anim, clamped to a small fixed window size — meaning a reactive
// animation visibly SHRANK compared to Idle regardless of the `scale`
// setting, since a bigger native frame forced a smaller zoom just to
// avoid overflowing the window. The window itself is resized to fit
// instead now (resizeWindowForAnim, via the resize_window command), so
// the zoom only reflects the user's actual `scale` preference — a sane
// ceiling here just guards against something absurd, it's not meant to
// be hit in normal use.
const SANE_MAX_PX = 640;
const WINDOW_PADDING = 100; // headroom for the speech bubble above the sprite

function zoomFor(c: Config | null, frameWidth: number, frameHeight: number): number {
  const preferred = Math.max(1, Math.round(((c?.scale ?? 100) / 100) * 4));
  const maxDim = Math.max(frameWidth, frameHeight, 1);
  const maxThatFits = Math.max(1, Math.floor(SANE_MAX_PX / maxDim));
  return Math.min(preferred, maxThatFits);
}

let speciesZoom = 4;
let referenceFrameDims = { w: 32, h: 40 };

function recomputeSpeciesZoom() {
  speciesZoom = zoomFor(config, referenceFrameDims.w, referenceFrameDims.h);
}

function resizeWindowForAnim(anim: AnimMeta) {
  const w = Math.round(anim.frameWidth * speciesZoom + WINDOW_PADDING);
  const h = Math.round(anim.frameHeight * speciesZoom + WINDOW_PADDING);
  void invoke("resize_window", { width: w, height: h });
}

// Every species ships its own move/reaction set beyond the base three
// (Attack, Pose, Hop, Nod, Rotate, Swing, ... — genuinely varies per
// species). Reactive states (typing/dance/vc) pick randomly from whichever
// of these candidate lists the current species actually has, instead of
// always falling back to the same "Idle" sheet + generic CSS shake for
// every single Pokemon regardless of what it can really do.
const REACTIVE_CANDIDATES = [
  "Pose", "Hop", "Nod", "LookUp", "Wake", "Sit", "Cringe", "DeepBreath",
  "TailWhip", "Lick", "Head", "Float", "Pull", "Trip", "EventSleep",
];
const DANCE_CANDIDATES = [
  "Rotate", "Swing", "Hop", "Double", "Pose", "Twirl", "Charge", "Bounce",
];

let availableAnimNames: string[] = [];
let animCache = new Map<string, AnimMeta | null>();
let activeAnimName: string | null = null;
let activeAnim: AnimMeta | null = null;
let frameIndex = 0;
let frameElapsed = 0;
let fellBackToStatic = false;

async function getAnim(id: number, name: string): Promise<AnimMeta | null> {
  if (animCache.has(name)) return animCache.get(name)!;
  const meta = await loadAnim(id, name);
  animCache.set(name, meta);
  return meta;
}

function pickFromCandidates(candidates: string[]): string | null {
  const available = candidates.filter((n) => availableAnimNames.includes(n));
  if (available.length === 0) return null;
  return available[Math.floor(Math.random() * available.length)];
}

function wantedAnimName(): string {
  if (current === "sleep") return "Sleep";
  if (current === "wander" && wandering) return "Walk";
  if (current === "dance") return pickFromCandidates(DANCE_CANDIDATES) ?? "Idle";
  if (current === "typing" || current === "vc") {
    return pickFromCandidates(REACTIVE_CANDIDATES) ?? "Idle";
  }
  return "Idle";
}

// Resolves (and lazily loads) whichever animation currently fits, and
// swaps to it if it's not already showing. Called on every state change,
// plus periodically while sitting in a reactive state so a long typing/VC
// session doesn't lock onto the same one every time (the "randomise"
// part — see wantedAnimName()'s random pick among the fitting options).
async function resolveActiveAnim() {
  if (!config) return;
  const id = config.activePokemonId;
  const wanted = wantedAnimName();
  if (wanted === activeAnimName) return;

  let meta = await getAnim(id, wanted);
  let resolvedName = wanted;
  if (!meta && wanted !== "Idle") {
    meta = await getAnim(id, "Idle");
    resolvedName = "Idle";
  }
  if (resolvedName === activeAnimName) return;

  activeAnimName = resolvedName;
  activeAnim = meta;
  frameIndex = 0;
  frameElapsed = 0;
  fellBackToStatic = false;
  // A real sprite-driven reaction shouldn't also get the CSS shake/dance
  // overlay fighting it — that overlay is reserved for the "Idle"
  // fallback (species with nothing fitting available, or a load failure).
  stage.classList.toggle("native-anim", resolvedName !== "Idle");
  if (meta) resizeWindowForAnim(meta);
  renderFrame();
}

function renderFrame() {
  const anim = activeAnim;

  if (!anim) {
    // Nothing from SpriteCollab for this species (or the fetch failed) —
    // fall back to a plain static sprite rather than showing nothing.
    if (!fellBackToStatic && config) {
      fellBackToStatic = true;
      spriteEl.style.backgroundImage = `url(${staticSpriteUrl(config.activePokemonId)})`;
      spriteEl.style.backgroundSize = "contain";
      spriteEl.style.backgroundPosition = "center";
      const staticSize = Math.min(SANE_MAX_PX, 64 * (config.scale / 100));
      spriteEl.style.width = `${staticSize}px`;
      spriteEl.style.height = `${staticSize}px`;
      void invoke("resize_window", {
        width: Math.round(staticSize + WINDOW_PADDING),
        height: Math.round(staticSize + WINDOW_PADDING),
      });
    }
    return;
  }

  const zoom = speciesZoom;
  const fw = anim.frameWidth * zoom;
  const fh = anim.frameHeight * zoom;
  spriteEl.style.width = `${fw}px`;
  spriteEl.style.height = `${fh}px`;
  spriteEl.style.backgroundImage = `url(${anim.sheetUrl})`;
  // Scale the WHOLE sheet by the same zoom factor, using its real measured
  // size — not frameCount/a guessed row count, which was cropping into
  // nonsense whenever a sheet's actual layout didn't match that guess.
  spriteEl.style.backgroundSize = `${anim.sheetWidth * zoom}px ${anim.sheetHeight * zoom}px`;
  const col = frameIndex % anim.frameCount;
  spriteEl.style.backgroundPosition = `-${col * fw}px -${anim.row * fh}px`;
}

function stepFrame(dtMs: number) {
  frameElapsed += dtMs;
  if (frameElapsed >= FRAME_MS) {
    frameElapsed = 0;
    frameIndex++;
    renderFrame();
  }
}

async function loadAnimsFor(id: number) {
  animCache = new Map();
  activeAnimName = null;
  activeAnim = null;
  const entries = await listAnims(id);
  availableAnimNames = entries.map((a) => a.name);

  const reference = entries.find((a) => a.name === "Idle") ?? entries.find((a) => a.name === "Walk");
  referenceFrameDims = reference ? { w: reference.frameWidth, h: reference.frameHeight } : { w: 32, h: 40 };
  recomputeSpeciesZoom();

  await resolveActiveAnim();
}

function applyConfig(c: Config) {
  const speciesChanged = config?.activePokemonId !== c.activePokemonId;
  config = c;
  document.documentElement.style.setProperty("--scale", String(c.scale / 100));
  if (speciesChanged) {
    void loadAnimsFor(c.activePokemonId);
  } else {
    recomputeSpeciesZoom();
    if (activeAnim) resizeWindowForAnim(activeAnim);
    renderFrame();
  }
}

function applyState(p: StatePayload) {
  current = p.state;
  // Only actually roam during "wander" — every other state is a clear,
  // stationary reaction (typing/dance/vc). Walking continuously underneath
  // those made the reaction animations unreadable (looked "stuck"/janky
  // instead of responsive).
  wandering = p.state === "wander";
  void resolveActiveAnim();

  stage.classList.remove(
    "state-wander",
    "state-sleep",
    "state-typing",
    "state-dance",
    "state-vc",
  );
  stage.classList.add(`state-${p.state}`);

  if (p.state === "vc") {
    headsetEl.classList.remove("hidden");
    bubbleEl.classList.remove("hidden");
    bubbleEl.textContent = p.meta?.vcApp
      ? `${VC_LINES[bubbleIdx % VC_LINES.length]} (${p.meta.vcApp})`
      : VC_LINES[bubbleIdx % VC_LINES.length];
  } else {
    headsetEl.classList.add("hidden");
    if (p.state !== "dance") bubbleEl.classList.add("hidden");
  }

  if (p.state === "dance" && p.meta?.track) {
    bubbleEl.classList.remove("hidden");
    bubbleEl.textContent = `♪ ${p.meta.track}`;
  }
}

bubbleEl.addEventListener("click", () => {
  bubbleIdx++;
  if (current === "vc") {
    bubbleEl.textContent = VC_LINES[bubbleIdx % VC_LINES.length];
  }
});

// -- wandering movement --
// The window is a gtk-layer-shell overlay surface (src-tauri/src/layer_shell.rs),
// repositioned via its left/top margins through the `move_window` command.
// Regular Wayland toplevels can't be positioned by the client at all, which
// is why this doesn't go through Tauri's own window.setPosition().
let targetX = 0;
let targetY = 0;
let posX = 100;
let posY = 100;
let boundsW = 1920;
let boundsH = 1080;

async function refreshBounds() {
  // Queried directly from GDK on the Rust side (layer_shell.rs), not via
  // Tauri's currentMonitor(): that has no idea this window was converted
  // to a layer-shell surface, and previously reported a different
  // monitor's size than the one gtk-layer-shell actually placed the
  // surface on — shrinking the wander area down to a tiny, glitchy-looking
  // box.
  const [w, h] = await invoke<[number, number]>("get_monitor_size");
  boundsW = w;
  boundsH = h;
}

function pickTarget() {
  const margin = 40;
  const petSize = 260;
  // A user-drawn area (Settings -> Wander Area -> Draw Area) restricts
  // wandering to that box instead of the whole monitor. Same coordinate
  // space as move_window/get_monitor_size (monitor-local physical pixels).
  const b = config?.wanderBounds ?? null;
  const areaX = b ? b[0] : 0;
  const areaY = b ? b[1] : 0;
  const areaW = b ? b[2] : boundsW;
  const areaH = b ? b[3] : boundsH;
  targetX = areaX + margin + Math.random() * Math.max(1, areaW - margin * 2 - petSize);
  targetY = areaY + margin + Math.random() * Math.max(1, areaH - margin * 2 - petSize);
}

function moveTo(x: number, y: number) {
  posX = x;
  posY = y;
  void invoke("move_window", { x: Math.round(x), y: Math.round(y) });
}

let lastFrame = performance.now();
function loop() {
  const now = performance.now();
  const dtMs = Math.min(100, now - lastFrame);
  const dt = dtMs / 1000;
  lastFrame = now;

  stepFrame(dtMs);

  if (wandering && config) {
    const dx = targetX - posX;
    const dy = targetY - posY;
    const dist = Math.hypot(dx, dy);
    if (dist < 4) {
      pickTarget();
    } else {
      const speed = config.walkSpeed;
      const step = Math.min(dist, speed * dt);
      const wantLeft = dx < 0;
      if (wantLeft !== facingLeft) {
        facingLeft = wantLeft;
        spriteEl.classList.toggle("flip", facingLeft);
        headsetEl.classList.toggle("flip", facingLeft);
      }
      moveTo(posX + (dx / dist) * step, posY + (dy / dist) * step);
    }
  }
  requestAnimationFrame(loop);
}

// Dragging: layer-shell surfaces don't support the compositor's native
// interactive-move (that's an xdg_toplevel-only request), so this tracks
// pointer movement itself and repositions through the same command.
document.addEventListener("mousedown", (e) => {
  if (e.button !== 0) return;
  wandering = false;

  const onMove = (ev: MouseEvent) => {
    moveTo(posX + ev.movementX, posY + ev.movementY);
  };
  const onUp = () => {
    document.removeEventListener("mousemove", onMove);
    document.removeEventListener("mouseup", onUp);
    pickTarget();
    wandering = current === "wander";
  };
  document.addEventListener("mousemove", onMove);
  document.addEventListener("mouseup", onUp);
});

document.addEventListener("contextmenu", async (e) => {
  e.preventDefault();
  await invoke("show_context_menu");
});

async function init() {
  config = await invoke<Config>("get_config");
  await loadAnimsFor(config.activePokemonId);
  document.documentElement.style.setProperty("--scale", String(config.scale / 100));
  await refreshBounds();
  moveTo(boundsW / 2, boundsH / 2);
  pickTarget();

  await listen<Config>("pet://config", (e) => applyConfig(e.payload));
  await listen<StatePayload>("pet://state", (e) => applyState(e.payload));

  // The backend only broadcasts pet://state on change, and the very first
  // broadcast can fire before this listener is registered (it starts
  // computing state as soon as the Rust side boots, well before the
  // webview finishes this async init chain). Pull the current state once
  // directly so we don't miss it.
  applyState(await invoke<StatePayload>("get_state"));

  window.addEventListener("resize", () => void refreshBounds());
  requestAnimationFrame(loop);

  // The backend only re-broadcasts state on change, so a long sustained
  // typing/dance/vc session would otherwise lock onto whichever reaction
  // got picked first. Re-roll periodically for ongoing variety.
  setInterval(() => {
    if (current !== "wander" && current !== "sleep") {
      void resolveActiveAnim();
    }
  }, 6000);
}

init();
