// Sunflower: seeds set out as a sunflower sets them, each the golden part of a turn on from the last,
// which packs them evenly however many there are. New ones keep coming up in the middle and push the
// rest outwards, while slow waves pass through the field and swell the seeds they reach. On the
// light theme it is the negative. Written for xtermium (Apache-2.0); it runs on Shadertoy as it is,
// as the dark one.
#pragma xtermium(sharp)
#ifdef XTERMIUM
#define LIGHT xtermiumLight
#define SMALL xtermiumPreview
#else
#define LIGHT 0.0
#define SMALL 0.0
#endif

#define PHI 1.61803399
#define TAU 6.28318531
#define GAP mix(0.0180, 0.047, SMALL)   // between two seeds
#define GROW mix(30.0, 8.0, SMALL)      // seeds a second

// How far round seed `i` is, in turns. By 233 at a time, a Fibonacci number, after which it's all but
// back where it began: so it's as exact for the millionth as for the first.
float turns(float i) {
  float a = floor(i / 233.0);
  return fract(a * 0.00191937 + fract((i - a * 233.0) * 0.61803399));
}

void mainImage(out vec4 color, in vec2 at) {
  float t = iTime + 40.0, px = 1.0 / iResolution.y;
  vec2 p = (at - 0.5 * iResolution.xy) * px - 0.05 * vec2(sin(t * 0.07), cos(t * 0.09));
  // Seeds are counted from the youngest, and `young` is how far that one has come up.
  float born = floor(t * GROW), young = t * GROW - born, first = turns(born), spin = t * 0.05;
  float count = dot(p, p) / (GAP * GAP) - young, round_ = (atan(p.y, p.x) - spin) / TAU + first;
  round_ -= floor(round_ + 0.5);

  // Neighbours are two Fibonacci numbers of seeds apart, larger ones further out. On those two as a
  // grid the four corners around this spot hold the nearest seed, so none of the others are looked at.
  float k = max(2.0, floor(log(max(count, 1.0) * 7.0248) / log(PHI * PHI)));
  float f0 = floor(pow(PHI, k) / 2.2360680 + 0.5), f1 = floor(f0 * PHI + 0.5), d0 = turns(f0), d1 = turns(f1);
  d0 -= floor(d0 + 0.5);
  d1 -= floor(d1 + 0.5);
  float det = f0 * d1 - f1 * d0, best = 9.0, who = 0.0;
  for (int n = 0; n < 12; n++) {
    float q = round_ + float(n >> 2) - 1.0;
    vec2 c = floor(vec2(count * d1 - f1 * q, f0 * q - count * d0) / det) + vec2(n & 1, (n >> 1) & 1);
    float i = c.x * f0 + c.y * f1;
    if (i < 0.0) continue;
    float a = TAU * (turns(i) - first) + spin, d = distance(p, GAP * sqrt(i + young) * vec2(cos(a), sin(a)));
    if (d < best) { best = d; who = i; }
  }

  // The waves, taken at the seed's own place so that it stays round.
  float r = GAP * sqrt(who + young), a = TAU * (turns(who) - first) + spin;
  float wave = 0.5 + 0.5 * sin(r * 11.0 - t * 0.9 + 1.5 * sin(a * 2.0 + t * 0.17 - r * 4.0) + 0.7 * sin(a * 3.0 - t * 0.23 + r * 5.0));
  float size = GAP * mix(0.07, 0.44, wave * wave) * smoothstep(0.0, 8.0, who + young), soft = mix(px, 2.2 * px, SMALL);
  float light = clamp(0.5 + (size - best) / soft, 0.0, 1.0) * mix(0.18, 0.44, wave);
  color = vec4(vec3(mix(light, 1.0 - light * 0.92, LIGHT)), 1.0);
}
