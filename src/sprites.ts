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
