import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow, currentMonitor } from "@tauri-apps/api/window";
import { PhysicalPosition } from "@tauri-apps/api/dpi";
import { staticSpriteUrl, animatedSpriteUrl } from "./sprites";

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
}

type PetState = "wander" | "sleep" | "typing" | "dance" | "vc";
interface StatePayload {
  state: PetState;
  meta?: { track?: string; vcApp?: string };
}

const win = getCurrentWindow();
const stage = document.getElementById("stage") as HTMLDivElement;
const spriteEl = document.getElementById("sprite") as HTMLImageElement;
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

function setSprite(id: number) {
  spriteEl.onerror = () => {
    spriteEl.onerror = null;
    spriteEl.src = staticSpriteUrl(id);
  };
  spriteEl.src = animatedSpriteUrl(id);
}

function applyConfig(c: Config) {
  config = c;
  document.documentElement.style.setProperty("--scale", String(c.scale / 100));
  setSprite(c.activePokemonId);
}

function applyState(p: StatePayload) {
  current = p.state;
  wandering = p.state === "wander";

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

// -- wandering movement: the OS window itself is dragged around the screen --
let targetX = 0;
let targetY = 0;
let posX = 100;
let posY = 100;
let boundsW = 1920;
let boundsH = 1080;
let monX = 0;
let monY = 0;

async function refreshBounds() {
  const monitor = await currentMonitor();
  if (monitor) {
    boundsW = monitor.size.width;
    boundsH = monitor.size.height;
    monX = monitor.position.x;
    monY = monitor.position.y;
  }
}

function pickTarget() {
  const margin = 40;
  const petSize = 160;
  targetX = margin + Math.random() * Math.max(1, boundsW - margin * 2 - petSize);
  targetY = margin + Math.random() * Math.max(1, boundsH - margin * 2 - petSize);
}

let lastFrame = performance.now();
async function loop() {
  const now = performance.now();
  const dt = Math.min(0.1, (now - lastFrame) / 1000);
  lastFrame = now;

  if (wandering && config) {
    const dx = targetX - posX;
    const dy = targetY - posY;
    const dist = Math.hypot(dx, dy);
    if (dist < 4) {
      pickTarget();
    } else {
      const speed = config.walkSpeed;
      const step = Math.min(dist, speed * dt);
      posX += (dx / dist) * step;
      posY += (dy / dist) * step;
      const wantLeft = dx < 0;
      if (wantLeft !== facingLeft) {
        facingLeft = wantLeft;
        spriteEl.classList.toggle("flip", facingLeft);
        headsetEl.classList.toggle("flip", facingLeft);
      }
      await win.setPosition(new PhysicalPosition(Math.round(monX + posX), Math.round(monY + posY)));
    }
  }
  requestAnimationFrame(loop);
}

async function resyncPosition() {
  const p = await win.outerPosition();
  posX = p.x - monX;
  posY = p.y - monY;
}

document.addEventListener("mousedown", async (e) => {
  if (e.button !== 0) return;
  wandering = false;
  await win.startDragging();
  await resyncPosition();
  pickTarget();
  wandering = current === "wander";
});

document.addEventListener("contextmenu", async (e) => {
  e.preventDefault();
  await invoke("show_context_menu");
});

async function init() {
  config = await invoke<Config>("get_config");
  applyConfig(config);
  await refreshBounds();
  await resyncPosition();
  pickTarget();

  await listen<Config>("pet://config", (e) => applyConfig(e.payload));
  await listen<StatePayload>("pet://state", (e) => applyState(e.payload));

  window.addEventListener("resize", () => void refreshBounds());
  requestAnimationFrame(loop);
}

init();
