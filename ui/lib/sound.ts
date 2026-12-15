// Backgrounds that move with the sound the computer plays (src/sound.rs tells how loud it is).
// shader.ts reads `sound` every frame.
// ponytail: a test still, so what's picked is remembered by the page alone; a Settings field when it stays.
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { N_ } from "./i18n.svelte";
import { SHADERS } from "./shaders";

/** What the sound can do to a shader, each turned on or off by itself and as strong as you like. */
export const EFFECTS = [
  ["rush", N_("Faster on the beat")],
  ["zoom", N_("Zoom on the beat")],
  ["speed", N_("Faster when louder")],
  ["glow", N_("Light up on the beat")],
] as const;
type Effect = (typeof EFFECTS)[number][0];

const KEY = "sound-test-3";
/** On at all, the effects turned off, and how strong each is (1 is as made, up to 2). What was on
 *  before the effects were made calmer stays on, at the new amounts. */
const { on: wasOn = false, off: wasOff = [] } = JSON.parse(localStorage.getItem("sound-test-2") ?? "{}");
const options: { on: boolean; off: Effect[]; much: Record<Effect, number> } = { on: wasOn, off: wasOff, much: { rush: 1, zoom: 1, speed: 1, glow: 1 }, ...JSON.parse(localStorage.getItem(KEY) ?? "{}") };
export const soundOptions = () => structuredClone(options);
export function setSound(to: Partial<typeof options>) {
  Object.assign(options, to);
  localStorage.setItem(KEY, JSON.stringify(options));
}
/** Listens, or stops, as `options.on` says. Why it can't, or nothing. */
export const listenNow = () => invoke("sound_listen", { on: options.on }).then(() => "", String);

/** What's heard: bass, middle, treble, beat. */
let heard = [0, 0, 0, 0];
/** What the shaders make of it: how many seconds they're ahead of the clock, how much nearer
 *  everything is, and how bright: never less than without sound. */
export const sound = { ahead: 0, zoom: 1, glow: 1 };
let [loud, beat] = [0, 0];

/** How much further than `sound.ahead` the sound takes each built-in shader. They all have a calm pace
 *  of their own, which slows what's added to their clock too; with these the most of each picture goes
 *  about as fast at the top of a beat (measured), and the fastest parts not so fast that they smear. */
const PUSH: Record<string, number> = { Universe: 6, Vortex: 6, Swarm: 3, "Golden triangle": 4.5, Goo: 3.5, Contours: 5.5, Aura: 3.5, Wind: 3, "Golden rings": 4.5, Honeycomb: 14, "Golden spiral": 6, "Star nest": 4, "Liquid metal": 7 };
const pushes = new Map(SHADERS.map(([name, src]) => [src, PUSH[name]]));
export const push = (src: string) => pushes.get(src) ?? 1;

/** One frame on. With nothing playing everything goes back to as it was. */
export function hear(dt: number) {
  dt = Math.min(dt, 0.1);
  const now = options.on ? heard : [0, 0, 0, 0];
  const level = 0.5 * now[0] + 0.3 * now[1] + 0.2 * now[2];
  loud += (level - loud) * Math.min(1, dt * 9);
  // It swells and settles: a jump looks like a flicker. src/sound.rs says the beat that much sooner
  // (LEAD there), so the top of the swell is on it, and that top is about 1.
  beat += (now[3] / 0.7 - beat) * (1 - Math.exp(-dt / 0.03));
  const of = (effect: Effect) => (options.off.includes(effect) ? 0 : options.much[effect]);
  // Small enough that thin lines stay lines: faster or nearer than this and they smear, so more of
  // an effect would only show less of the picture.
  sound.ahead += dt * (of("rush") * 2 * beat + of("speed") * 0.8 * loud * loud);
  sound.zoom = 1 + of("zoom") * 0.03 * beat;
  sound.glow = 1 + of("glow") * 0.8 * beat;
}

void listen<number[]>("sound", (e) => (heard = e.payload));
if (options.on) void listenNow();
