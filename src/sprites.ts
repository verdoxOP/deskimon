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

// PokeAPI list/species/generation responses give a "url" like
// ".../pokemon-species/133/" — the trailing number IS the National Pokedex
// id, no extra fetch needed to resolve it (that id is what pad4() below,
// staticSpriteUrl(), and loadAnim() all key off of).
function idFromUrl(url: string): number {
  return Number(url.match(/\/(\d+)\/?$/)?.[1] ?? 0);
}

// Species (not /pokemon) so ids are true National Pokedex numbers — the
// plain /pokemon list also includes alternate forms/megas with much higher
// ids that don't correspond to a real dex entry.
export async function fetchPokemonList(limit = 151, offset = 0): Promise<PokemonEntry[]> {
  const res = await fetch(
    `https://pokeapi.co/api/v2/pokemon-species?limit=${limit}&offset=${offset}`,
  );
  if (!res.ok) throw new Error(`pokeapi list failed: ${res.status}`);
  const data = (await res.json()) as { results: { name: string; url: string }[] };
  return data.results.map((r) => ({ id: idFromUrl(r.url), name: r.name }));
}

export async function fetchGeneration(genId: number): Promise<PokemonEntry[]> {
  const res = await fetch(`https://pokeapi.co/api/v2/generation/${genId}`);
  if (!res.ok) throw new Error(`pokeapi generation failed: ${res.status}`);
  const data = (await res.json()) as { pokemon_species: { name: string; url: string }[] };
  return data.pokemon_species
    .map((r) => ({ id: idFromUrl(r.url), name: r.name }))
    .sort((a, b) => a.id - b.id);
}

// -- evolution family tree --
// /pokemon-species/{id} -> evolution_chain.url -> a tree of
// { species, evolves_to[] } links. evolves_to is itself an array so
// branching families (Eevee -> Vaporeon/Jolteon/Flareon/...) fall out
// naturally from the recursion, no special-casing needed.
export interface EvolutionNode {
  id: number;
  name: string;
  evolvesTo: EvolutionNode[];
}

interface RawChainLink {
  species: { name: string; url: string };
  evolves_to: RawChainLink[];
}

function buildEvolutionNode(link: RawChainLink): EvolutionNode {
  return {
    id: idFromUrl(link.species.url),
    name: link.species.name,
    evolvesTo: link.evolves_to.map(buildEvolutionNode),
  };
}

export async function fetchEvolutionFamily(pokedexId: number): Promise<EvolutionNode | null> {
  try {
    const speciesRes = await fetch(`https://pokeapi.co/api/v2/pokemon-species/${pokedexId}`);
    if (!speciesRes.ok) return null;
    const species = (await speciesRes.json()) as { evolution_chain: { url: string } | null };
    if (!species.evolution_chain) return null;

    const chainRes = await fetch(species.evolution_chain.url);
    if (!chainRes.ok) return null;
    const chainData = (await chainRes.json()) as { chain: RawChainLink };
    return buildEvolutionNode(chainData.chain);
  } catch {
    return null;
  }
}

// Depth-first flatten of the tree into a flat pick-list — each entry's id
// plugs straight into staticSpriteUrl(id) for a preview thumbnail, or
// loadAnim(id, anim) to actually switch the pet to that stage.
export function flattenEvolutionFamily(node: EvolutionNode): PokemonEntry[] {
  const out: PokemonEntry[] = [{ id: node.id, name: node.name }];
  for (const child of node.evolvesTo) {
    out.push(...flattenEvolutionFamily(child));
  }
  return out;
}
