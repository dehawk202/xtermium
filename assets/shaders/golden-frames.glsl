// Golden frames: golden rectangles one inside the other, and a zoom into them that never ends. Each
// is turned a little against the one around it, and that turn slowly winds up and unwinds, so curves
// nobody drew appear where the corners meet. On the light theme it is the negative. Written for
// xtermium (Apache-2.0); it runs on Shadertoy as it is, as the dark one.
#pragma xtermium(sharp)
#ifdef XTERMIUM
#define LIGHT xtermiumLight
#define SMALL xtermiumPreview
#else
#define LIGHT 0.0
#define SMALL 0.0
#endif

#define PHI 1.61803399
#define EACH 3.0     // rectangles until they are PHI times smaller
#define SPEED 0.35   // rectangles a second

void mainImage(out vec4 color, in vec2 at) {
  float t = iTime + 20.0, px = 1.0 / iResolution.y, on = fract(t * SPEED), light = 0.0;
  vec2 p = (at - 0.5 * iResolution.xy) * px - 0.04 * vec2(sin(t * 0.07), cos(t * 0.09));

  // Half of a line's width: thin, and no thinner on a larger screen. A preview is drawn small.
  float thin = mix(0.5 * max(px, 1.0 / 1080.0), 1.5 * px, SMALL), turn = 0.30 * sin(t * 0.045);

  for (int i = -3; i < 27; i++) {
    float deep = float(i) - on, size = 1.6 * pow(PHI, -deep / EACH), a = turn * deep + t * 0.01;
    vec2 q = abs(mat2(cos(a), sin(a), -sin(a), cos(a)) * p) - size * vec2(0.80901699, 0.5);
    float edge = length(max(q, 0.0)) + min(max(q.x, q.y), 0.0);
    // The smallest come up out of the dark.
    light = max(light, 0.44 * smoothstep(0.01, 0.40, size) * smoothstep(thin + px, thin, abs(edge)));
  }
  color = vec4(vec3(mix(light, 1.0 - light * 0.92, LIGHT)), 1.0);
}
