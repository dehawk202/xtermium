// The shaders xtermium brings with it (Settings › Appearance, Background). Each is a file in
// assets/shaders, written for xtermium: in black and white, light enough to be drawn sharp
// (shader.ts), and readable under text in both themes. A new one is a file there and a line here.
import aura from "../../assets/shaders/aura.glsl?raw";
import rings from "../../assets/shaders/golden-rings.glsl?raw";
import spiral from "../../assets/shaders/golden-spiral.glsl?raw";
import triangle from "../../assets/shaders/golden-triangle.glsl?raw";
import goo from "../../assets/shaders/goo.glsl?raw";
import swarm from "../../assets/shaders/swarm.glsl?raw";
import universe from "../../assets/shaders/universe.glsl?raw";
import wind from "../../assets/shaders/wind.glsl?raw";
import type { Background } from "./api";
import { N_ } from "./i18n.svelte";

/** Each one's name and source, in the order they're offered: ones that look alike stay apart. */
export const SHADERS: [string, string][] = [
  [N_("Universe"), universe],
  [N_("Golden spiral"), spiral],
  [N_("Swarm"), swarm],
  [N_("Golden triangle"), triangle],
  [N_("Golden rings"), rings],
  [N_("Goo"), goo],
  [N_("Aura"), aura],
  [N_("Wind"), wind],
];

/** The source of the built-in shader a background is, if it is one. It's picked by name (a file's
 *  carries its ending, so it's never taken for one) and drawn from here rather than from the copy
 *  kept with the background, so it stays the one this version brings. */
export const builtIn = (b: Background) => (b.kind === "shader" ? SHADERS.find(([name]) => name === b.name)?.[1] : undefined);
