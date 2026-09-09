import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { fetchPokemonList, staticSpriteUrl, PokemonEntry } from "./sprites";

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

const grid = document.getElementById("grid") as HTMLDivElement;
const search = document.getElementById("search") as HTMLInputElement;
const statusVal = document.getElementById("status-val") as HTMLSpanElement;
const saveBtn = document.getElementById("save") as HTMLButtonElement;

const toggleWander = document.getElementById("toggle-wander") as HTMLInputElement;
const toggleTyping = document.getElementById("toggle-typing") as HTMLInputElement;
const toggleMusic = document.getElementById("toggle-music") as HTMLInputElement;
const toggleVc = document.getElementById("toggle-vc") as HTMLInputElement;
const toggleFullscreen = document.getElementById("toggle-fullscreen") as HTMLInputElement;

const rangeSleep = document.getElementById("range-sleep") as HTMLInputElement;
const rangeSleepVal = document.getElementById("range-sleep-val") as HTMLSpanElement;
const rangeSpeed = document.getElementById("range-speed") as HTMLInputElement;
const rangeSpeedVal = document.getElementById("range-speed-val") as HTMLSpanElement;
const rangeScale = document.getElementById("range-scale") as HTMLInputElement;
const rangeScaleVal = document.getElementById("range-scale-val") as HTMLSpanElement;

const wanderAreaStatus = document.getElementById("wander-area-status") as HTMLDivElement;
const drawAreaBtn = document.getElementById("draw-area") as HTMLButtonElement;
const clearAreaBtn = document.getElementById("clear-area") as HTMLButtonElement;

let config: Config;
let pokemon: PokemonEntry[] = [];

function renderGrid(filter: string) {
  grid.innerHTML = "";
  const f = filter.trim().toLowerCase();
  for (const p of pokemon) {
    if (f && !p.name.includes(f)) continue;
    const el = document.createElement("div");
    el.className = "mon" + (p.id === config.activePokemonId ? " active" : "");
    el.innerHTML = `<img src="${staticSpriteUrl(p.id)}" loading="lazy" /><span>${p.name}</span>`;
    el.addEventListener("click", () => {
      config.activePokemonId = p.id;
      document.querySelectorAll(".mon.active").forEach((n) => n.classList.remove("active"));
      el.classList.add("active");
    });
    grid.appendChild(el);
  }
}

function syncFormFromConfig() {
  toggleWander.checked = config.wanderEnabled;
  toggleTyping.checked = config.typingEnabled;
  toggleMusic.checked = config.musicEnabled;
  toggleVc.checked = config.vcEnabled;
  toggleFullscreen.checked = config.hideOnFullscreen;
  rangeSleep.value = String(config.sleepAfterSecs);
  rangeSleepVal.textContent = `${config.sleepAfterSecs}s`;
  rangeSpeed.value = String(config.walkSpeed);
  rangeSpeedVal.textContent = `${config.walkSpeed}`;
  rangeScale.value = String(config.scale);
  rangeScaleVal.textContent = `${config.scale}%`;
  updateWanderAreaStatus();
}

function updateWanderAreaStatus() {
  const b = config.wanderBounds;
  wanderAreaStatus.textContent = b ? `Custom area: ${b[2]}×${b[3]} px` : "Whole screen";
}

for (const [input, label, suffix] of [
  [rangeSleep, rangeSleepVal, "s"],
  [rangeSpeed, rangeSpeedVal, ""],
  [rangeScale, rangeScaleVal, "%"],
] as [HTMLInputElement, HTMLSpanElement, string][]) {
  input.addEventListener("input", () => {
    label.textContent = `${input.value}${suffix}`;
  });
}

search.addEventListener("input", () => renderGrid(search.value));

saveBtn.addEventListener("click", async () => {
  config.wanderEnabled = toggleWander.checked;
  config.typingEnabled = toggleTyping.checked;
  config.musicEnabled = toggleMusic.checked;
  config.vcEnabled = toggleVc.checked;
  config.hideOnFullscreen = toggleFullscreen.checked;
  config.sleepAfterSecs = Number(rangeSleep.value);
  config.walkSpeed = Number(rangeSpeed.value);
  config.scale = Number(rangeScale.value);
  await invoke("set_config", { newConfig: config });
});

drawAreaBtn.addEventListener("click", async () => {
  await invoke("open_region_picker");
});

clearAreaBtn.addEventListener("click", async () => {
  config.wanderBounds = null;
  updateWanderAreaStatus();
  await invoke("set_config", { newConfig: config });
});

async function init() {
  config = await invoke<Config>("get_config");
  syncFormFromConfig();
  try {
    pokemon = await fetchPokemonList(151);
  } catch {
    pokemon = [];
    grid.innerHTML = '<p style="font-size:11px;color:rgba(255,255,255,.5)">Could not reach pokeapi.co — check your connection.</p>';
    return;
  }
  renderGrid("");

  await listen<StatePayload>("pet://state", (e) => {
    statusVal.textContent = e.payload.state.toUpperCase();
  });

  // Drawing a wander area (region.ts -> set_wander_bounds) updates config
  // from outside this window entirely — pick that up here too.
  await listen<Config>("pet://config", (e) => {
    config = e.payload;
    updateWanderAreaStatus();
  });
}

init();
