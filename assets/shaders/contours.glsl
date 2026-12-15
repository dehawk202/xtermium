// Contours: a map of hills that never stay still. Hairlines join what is equally high, every fifth a
// little bolder, as on a hiker's map; the land passes below, swells and sinks, and the side of a
// hill that faces the light is brighter. On the light theme it is the negative. Written for xtermium
// (Apache-2.0); it runs on Shadertoy as it is, as the dark one.
#pragma xtermium(sharp)
#ifdef XTERMIUM
#define LIGHT xtermiumLight
#define SMALL xtermiumPreview
#else
#define LIGHT 0.0
#define SMALL 0.0
#endif

precision highp int;

#define LINES mix(17.0, 8.0, SMALL)    // from one height to the next unit up
#define WIDE mix(1.9, 1.15, SMALL)     // how much land the window is high

// Chance: a number's bits stirred until nothing of it shows, the same on every graphics card (sin()
// isn't).
uint stir(uint x) {
  x = (x ^ (x >> 15u)) * 2654435769u;
  x = (x ^ (x >> 13u)) * 1640531527u;
  return x ^ (x >> 16u);
}
// Which way the land leans at a corner of the grid: each turns at a pace of its own.
vec2 lean(ivec2 c, float t) {
  uint a = stir(uint(c.x) + stir(uint(c.y)));
  float w = float(a >> 8u) / 16777216.0 * 6.2832 + t * (0.6 + 0.8 * float(a & 255u) / 255.0);
  return vec2(cos(w), sin(w));
}
// Smooth hills, and smaller ones on them: how high it is here (z), and how steep (xy). The whole cells
// gone by are counted apart (`from`), so it's as fine after days. (Slope and all in one go: looked at
// from three places instead, it took four times as long to load.)
vec3 land(vec2 at, ivec2 from, float t) {
  vec3 sum = vec3(0.0);
  for (int k = 0; k < 3; k++) {
    float size = float(1 << k), high = k == 0 ? 1.0 : k == 1 ? 0.42 : 0.09;
    vec2 p = at * size + 0.37 * float(k);
    ivec2 c = ivec2(floor(p));
    vec2 f = p - vec2(c), u = f * f * f * (f * (f * 6.0 - 15.0) + 10.0), du = 30.0 * f * f * (f * (f - 2.0) + 1.0);
    c += from * (1 << k) + 91 * k;
    for (int n = 0; n < 4; n++) {
      ivec2 o = ivec2(n & 1, n >> 1);
      vec2 g = lean(c + o, t * (0.30 + 0.15 * float(k))), far = vec2(1 - o), w = mix(u, 1.0 - u, far), dw = mix(du, -du, far);
      float d = dot(g, f - vec2(o));
      sum += high * vec3((g * w.x * w.y + d * vec2(dw.x * w.y, w.x * dw.y)) * size, d * w.x * w.y);
    }
  }
  return sum;
}

void mainImage(out vec4 color, in vec2 at) {
  float t = iTime + 30.0, px = 1.0 / iResolution.y, a = 0.25 * sin(t * 0.031);
  vec2 s = mat2(cos(a), -sin(a), sin(a), cos(a)) * (at - 0.5 * iResolution.xy) * px;
  // The map lies tilted away, its far side at the top.
  float away = 1.0 / (1.0 - 0.55 * s.y);
  vec2 go = vec2(0.06, 0.20) * t, p = vec2(s.x, s.y + 0.2) * away * WIDE + fract(go);
  ivec2 c = ivec2(floor(go));

  vec3 here = land(p, c, t);
  vec2 slope = here.xy;
  // How many lines a pixel is wide here, and how many of them away the nearest is. Where it's all but
  // level the land's bend counts too, or a line would swell into a blot between two hills.
  float wide = px * WIDE * away * away, one = length(slope) * LINES * wide, bend = 9.0 * LINES * wide * wide;
  float v = here.z * LINES + t * 0.12, n = floor(v + 0.5), off = abs(v - n);
  off = 2.0 * off / (one + sqrt(one * one + 2.0 * bend * off) + 1e-6);

  bool bold = mod(n, 5.0) < 0.5;
  // No thinner on a larger screen, and softer in the preview, which is drawn small.
  float thin = mix((bold ? 0.85 : 0.45) * max(1.0, iResolution.y / 1080.0), bold ? 1.7 : 1.2, SMALL), soft = 1.0 + SMALL;
  float lit = 0.5 + 0.5 * dot(normalize(vec3(-slope, 1.0)), normalize(vec3(-0.6, 0.7, 0.2)));
  float light = clamp(0.5 + (thin - off) / soft, 0.0, 1.0) * (bold ? 0.58 : 0.46) * mix(0.45, 1.0, smoothstep(0.35, 0.95, lit));
  // It fades out far away, and where the lines would run together.
  light *= smoothstep(2.3, 1.1, away) * smoothstep(0.7, 0.3, one);
  color = vec4(vec3(mix(light, 1.0 - light * 0.92, LIGHT)), 1.0);
}
