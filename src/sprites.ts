// Sprite artwork is never bundled with this repo. Images are requested at
// runtime, directly from the community-maintained PokeAPI sprite mirror,
// exactly like the PokeAPI docs recommend for hobby/fan projects. Only this
// app's own code (this repo) is distributed as open source.
export const SPRITE_BASE =
  "https://raw.githubusercontent.com/PokeAPI/sprites/master/sprites/pokemon";

export function staticSpriteUrl(id: number): string {
  return `${SPRITE_BASE}/${id}.png`;
}

export function animatedSpriteUrl(id: number): string {
  return `${SPRITE_BASE}/versions/generation-v/black-white/animated/${id}.gif`;
}

// Real per-frame walk/idle/sleep animations, fetched the same way (at
// runtime, never bundled): PMDCollab's SpriteCollab is a community project
// building exactly these sprite sheets — 8-directional, multi-frame,
// designed for fan-game/tool reuse. PokeAPI only has a single-frame
// battle sprite (or a front-facing idle bounce GIF), no walk cycle at all,
// which is why the pet used to just "glide" — CSS transforms on one frame
// can't fake real leg movement.
const PMD_BASE = "https://raw.githubusercontent.com/PMDCollab/SpriteCollab/master/sprite";

// Row order in every SpriteCollab sheet: 8 compass directions, this one
// fixed order. We only ever render the "Right" row and mirror it
// (existing .flip class) for "Left", rather than juggling all 8.
const ROW_RIGHT = 2;

export type AnimName = "Walk" | "Idle" | "Sleep";

export interface AnimMeta {
  sheetUrl: string;
  frameWidth: number;
  frameHeight: number;
  frameCount: number;
  sheetWidth: number;
  sheetHeight: number;
  row: number;
}

function pad4(id: number): string {
  return String(id).padStart(4, "0");
}

function loadImageSize(url: string): Promise<{ width: number; height: number }> {
  return new Promise((resolve, reject) => {
    const img = new Image();
    img.onload = () => resolve({ width: img.naturalWidth, height: img.naturalHeight });
    img.onerror = reject;
    img.src = url;
  });
}

export async function loadAnim(pokedexId: number, anim: AnimName): Promise<AnimMeta | null> {
  const dir = pad4(pokedexId);
  try {
    const res = await fetch(`${PMD_BASE}/${dir}/AnimData.xml`);
    if (!res.ok) return null;
    const doc = new DOMParser().parseFromString(await res.text(), "application/xml");
    const node = Array.from(doc.getElementsByTagName("Anim")).find(
      (n) => n.getElementsByTagName("Name")[0]?.textContent === anim,
    );
    if (!node) return null;
    const frameWidth = Number(node.getElementsByTagName("FrameWidth")[0]?.textContent ?? 32);
    const frameHeight = Number(node.getElementsByTagName("FrameHeight")[0]?.textContent ?? 32);
    const frameCount = node.getElementsByTagName("Duration").length || 1;

    const sheetUrl = `${PMD_BASE}/${dir}/${anim}-Anim.png`;
    // Row count is NOT a fixed 8 across every anim — e.g. Sleep sheets are
    // often a flat single-row strip (no per-direction rows, since a
    // sleeping Pokemon has no facing). Reading the sheet's real pixel
    // dimensions and dividing by frameHeight is the only reliable way to
    // know how many rows actually exist (hardcoding 8 made the background
    // math read past the real image and show garbage/cropped nonsense).
    const { width: sheetWidth, height: sheetHeight } = await loadImageSize(sheetUrl);
    const rowCount = Math.max(1, Math.round(sheetHeight / frameHeight));

    return {
      sheetUrl,
      frameWidth,
      frameHeight,
      frameCount,
      sheetWidth,
      sheetHeight,
      row: Math.min(ROW_RIGHT, rowCount - 1),
    };
  } catch {
    return null;
  }
}

export interface PokemonEntry {
  id: number;
  name: string;
}

export async function fetchPokemonList(limit = 151): Promise<PokemonEntry[]> {
  const res = await fetch(`https://pokeapi.co/api/v2/pokemon?limit=${limit}`);
  if (!res.ok) throw new Error(`pokeapi list failed: ${res.status}`);
  const data = (await res.json()) as { results: { name: string }[] };
  return data.results.map((r, i) => ({ id: i + 1, name: r.name }));
}
