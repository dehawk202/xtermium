// Golden star: a star in the pentagon of a star, and a zoom into them that never ends. On the light
// theme it is the negative. Written for xtermium (Apache-2.0); it runs on Shadertoy as it is, as the
// dark one.
//
// Join the corners of a pentagon and the five lines cut each other in the golden ratio: the pentagon
// left in the middle is PHI * PHI times smaller, and upside down.
#pragma xtermium(sharp)
#ifdef XTERMIUM
#define LIGHT xtermiumLight
#define SMALL xtermiumPreview
#else
#define LIGHT 0.0
#define SMALL 0.0
#endif

#define PHI2 2.61803399
#define FIFTH 1.25663706
#define SPEED 0.07   // stars a second

void mainImage(out vec4 color, in vec2 at) {
  float px = 1.0 / iResolution.y, go = iTime * SPEED, on = fract(go), light = 0.0;
  float flip = mod(floor(go), 2.0) > 0.5 ? -1.0 : 1.0, spin = iTime * 0.02;
  vec2 p = (at - 0.5 * iResolution.xy) * px - 0.05 * vec2(sin(iTime * 0.07), cos(iTime * 0.09));
  p = flip * mat2(cos(spin), sin(spin), -sin(spin), cos(spin)) * p;

  // Half of a line's width: thin, and no thinner on a larger screen. A preview is drawn small.
  float thin = mix(0.6 * max(px, 1.0 / 1080.0), 2.4 * px, SMALL);

  for (int i = -1; i < 7; i++) {
    float size = 2.6 * pow(PHI2, on - float(i));
    vec2 q = mod(float(i) + 2.0, 2.0) > 0.5 ? -p : p;
    float line = 1e3;
    for (int k = 0; k < 5; k++) {   // its five lines, each from tip to tip
      float a = float(k) * FIFTH;
      vec2 n = vec2(sin(a), cos(a));
      line = min(line, max(abs(dot(q, n) - size * 0.30901699), abs(dot(q, vec2(n.y, -n.x))) - size * 0.95105652));
    }
    // The smallest come up out of the dark.
    float near = smoothstep(0.004, 0.14, size);
    light = max(light, near * 0.46 * smoothstep(thin + px, thin, line));
    light = max(light, near * 0.15 * smoothstep(thin + px, thin, abs(length(q) - size)));
  }
  color = vec4(vec3(mix(light, 1.0 - light * 0.92, LIGHT)), 1.0);
}
