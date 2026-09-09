import { invoke } from "@tauri-apps/api/core";

const rectEl = document.getElementById("rect") as HTMLDivElement;

let dragging = false;
let startX = 0;
let startY = 0;

function showRect(x: number, y: number, w: number, h: number) {
  rectEl.style.left = `${x}px`;
  rectEl.style.top = `${y}px`;
  rectEl.style.width = `${w}px`;
  rectEl.style.height = `${h}px`;
  rectEl.classList.remove("hidden");
}

document.addEventListener("mousedown", (e) => {
  if (e.button !== 0) return;
  dragging = true;
  startX = e.clientX;
  startY = e.clientY;
  showRect(startX, startY, 0, 0);
});

document.addEventListener("mousemove", (e) => {
  if (!dragging) return;
  const x = Math.min(startX, e.clientX);
  const y = Math.min(startY, e.clientY);
  showRect(x, y, Math.abs(e.clientX - startX), Math.abs(e.clientY - startY));
});

document.addEventListener("mouseup", async (e) => {
  if (!dragging) return;
  dragging = false;

  const x = Math.min(startX, e.clientX);
  const y = Math.min(startY, e.clientY);
  const w = Math.abs(e.clientX - startX);
  const h = Math.abs(e.clientY - startY);

  if (w < 20 || h < 20) {
    // Too small to be a deliberate box — treat like a cancel.
    await invoke("close_region_picker");
    return;
  }

  // CSS pixels -> physical pixels, matching the space get_monitor_size()/
  // move_window() already use (GDK monitor geometry).
  const dpr = window.devicePixelRatio || 1;
  const bounds: [number, number, number, number] = [
    Math.round(x * dpr),
    Math.round(y * dpr),
    Math.round(w * dpr),
    Math.round(h * dpr),
  ];
  await invoke("set_wander_bounds", { bounds });
});

document.addEventListener("keydown", async (e) => {
  if (e.key === "Escape") {
    dragging = false;
    await invoke("close_region_picker");
  }
});
