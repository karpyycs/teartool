import { useEffect, useRef } from 'react';

export interface WaveOrigin {
  x: number;
  y: number;
  width: number;
  height: number;
}

interface DitherWaveOverlayProps {
  origin: WaveOrigin | null;
  runId: number;
  windowRadius?: number;
  onComplete?: () => void;
}

const PIXEL_PITCH = 3;
const OPTIMIZE_DONE_MS = 2200; // Matches OptimizeCard's OPTIMIZE_DURATION_MS
const FRAME_CLEAR_MS = 1300;   // Smoothly clears and disappears right after "Optimized"
const TOTAL_DURATION_MS = OPTIMIZE_DONE_MS + FRAME_CLEAR_MS;
const SPARK_COUNT = 48;
const LUMP_COUNT = 7;

// Tear's refined blue / teal / lavender palette (sRGB 0..255) converted to OKLab
const WAVE_HUES_RGB: [number, number, number][] = [
  [96, 165, 250],  // #60A5FA CPU blue
  [94, 194, 166],  // #5EC2A6 GPU teal
  [125, 211, 252], // #7DD3FC sky
  [157, 140, 240], // #9D8CF0 RAM lavender
  [129, 140, 248], // #818CF8 indigo
  [56, 189, 248],  // #38BDF8 cyan-blue
  [167, 139, 250], // #A78BFA soft violet
];
const WAVE_LEAD_RGB: [number, number, number] = [165, 228, 255];
const WAVE_TRAIL_RGB: [number, number, number] = [148, 122, 246];
const SPARK_RGB: [number, number, number] = [0.88, 0.95, 1.0];

function rgbToOklab(rgb: [number, number, number]): [number, number, number] {
  const lin = rgb.map((v) => {
    const s = v / 255;
    return s > 0.04045 ? Math.pow((s + 0.055) / 1.055, 2.4) : s / 12.92;
  });
  const l = Math.cbrt(0.4122214708 * lin[0] + 0.5363325363 * lin[1] + 0.0514459929 * lin[2]);
  const m = Math.cbrt(0.2119034982 * lin[0] + 0.6806995451 * lin[1] + 0.1073969566 * lin[2]);
  const s = Math.cbrt(0.0883024619 * lin[0] + 0.2817188376 * lin[1] + 0.6299787005 * lin[2]);
  return [
    0.2104542553 * l + 0.793617785 * m - 0.0040720468 * s,
    1.9779984951 * l - 2.428592205 * m + 0.4505937099 * s,
    0.0259040371 * l + 0.7827717662 * m - 0.808675766 * s,
  ];
}

function clamp01(v: number): number {
  return v < 0 ? 0 : v > 1 ? 1 : v;
}

function smoothstep(edge0: number, edge1: number, x: number): number {
  const t = clamp01((x - edge0) / (edge1 - edge0));
  return t * t * (3 - 2 * t);
}

function easeOutWave(t: number): number {
  return 1 - Math.pow(1 - clamp01(t), 4.6);
}

function hash1(n: number): number {
  const s = Math.sin(n * 91.3458 + 47.853) * 24634.6345;
  return s - Math.floor(s);
}

function fmtVec3(v: [number, number, number]): string {
  return `vec3(${v[0].toFixed(6)}, ${v[1].toFixed(6)}, ${v[2].toFixed(6)})`;
}

const VERTEX_SHADER = `
attribute vec2 aPos;
void main() {
  gl_Position = vec4(aPos, 0.0, 1.0);
}
`;

function buildFragmentShader(windowRadius: number): string {
  const leadLab = rgbToOklab(WAVE_LEAD_RGB);
  const trailLab = rgbToOklab(WAVE_TRAIL_RGB);
  const coreLab: [number, number, number] = [0.985, -0.01, -0.018];
  const lineWhite = `vec3(0.92, 0.97, 1.0)`;

  return `
precision mediump float;

uniform vec2 uBox;
uniform float uPixel;
uniform vec4 uOrigin;   // cx, cy, straightHalf, scaleX
uniform vec4 uWave;     // size, swayAmp, clock, swayFrom
uniform vec4 uLight;    // bandStrength, edgeStrength, edgeClearSize, lineClearSize
uniform float uFade;
uniform vec3 uHues[7];
uniform vec3 uLumps[${LUMP_COUNT}];
uniform vec3 uSparks[${SPARK_COUNT}];

const float ROUND = 6.2831853;

float chance(vec2 a, vec2 k, float s) {
  return fract(sin(dot(a, k)) * s);
}

// 4-step Bayer row fill order (0, 2, 1, 3)
float fourth(float n) {
  n = mod(n, 4.0);
  return n < 0.5 ? 0.0 : n < 1.5 ? 0.5 : n < 2.5 ? 0.25 : 0.75;
}

// Maze ordered dither: 6x6 tile random diagonal thickening through 36 steps
float mazeOf(vec2 a) {
  vec2 tile = floor(a / 6.0);
  vec2 q = a - tile * 6.0;
  float d = chance(tile, vec2(12.9898, 78.233), 43758.5453) < 0.5
    ? abs(q.x - q.y)
    : abs(q.x + q.y - 5.0);
  float before = d < 0.5 ? 0.0 : d < 1.5 ? 6.0 : d < 2.5 ? 16.0 : d < 3.5 ? 24.0 : d < 4.5 ? 30.0 : 34.0;
  float many   = d < 0.5 ? 6.0 : d < 1.5 ? 10.0 : d < 2.5 ? 8.0 : d < 3.5 ? 6.0 : d < 4.5 ? 4.0 : 2.0;
  return (before + many * fourth(q.x)) / 36.0;
}

struct Arc {
  float reach;
  float slope;
  vec2 own;
  float sway;
};

Arc arcOf(vec2 p) {
  vec2 from = p - uOrigin.xy;
  Arc arc;
  arc.own = from;
  float wide = arc.own.x * uOrigin.w;
  vec2 past = vec2(max(abs(wide) - uOrigin.z, 0.0), arc.own.y);
  arc.reach = max(length(past), 0.001);
  vec2 climb = vec2(past.x * sign(arc.own.x) * uOrigin.w, past.y) / arc.reach;
  arc.slope = max(length(climb), 0.001);
  float along = atan(arc.own.y, arc.own.x);
  arc.sway = 0.6 * sin(along * 3.0 + uWave.z * 1.15 + uWave.w)
           + 0.4 * sin(along * 5.0 - uWave.z * 1.45 + 1.9 + uWave.w * 1.7);
  return arc;
}

float aheadOf(Arc arc, float size, float swayAmp) {
  float d = (arc.reach - size) / (0.45 * max(size, 1.0));
  float near = exp(-d * d);
  return (arc.reach - size) / arc.slope + swayAmp * arc.sway * near;
}

float insideBy(vec2 c) {
  float r = ${windowRadius.toFixed(1)};
  vec2 q = abs(c) - (uBox * 0.5 - r);
  return max(-(length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - r), 0.0);
}

float lumpAt(float angle) {
  float deep = 0.08;
  for (int i = 0; i < ${LUMP_COUNT}; i++) {
    float off = angle - uLumps[i].x;
    off -= ROUND * floor(off / ROUND + 0.5);
    float k = off / uLumps[i].y;
    deep += uLumps[i].z * exp(-k * k);
  }
  return deep / 1.05;
}

vec3 ringAt(float x) {
  float at = fract(x) * 7.0;
  float first = floor(at);
  float t = at - first;
  float second = first + 1.0 >= 7.0 ? 0.0 : first + 1.0;
  vec3 a = uHues[0];
  vec3 b = uHues[0];
  for (int k = 0; k < 7; k++) {
    if (float(k) == first) a = uHues[k];
    if (float(k) == second) b = uHues[k];
  }
  return mix(a, b, t * t * (3.0 - 2.0 * t));
}

vec3 fromLab(vec3 lab) {
  vec3 cones = vec3(
    lab.x + 0.3963377774 * lab.y + 0.2158037573 * lab.z,
    lab.x - 0.1055613458 * lab.y - 0.0638541728 * lab.z,
    lab.x - 0.0894841775 * lab.y - 1.2914855480 * lab.z
  );
  cones = cones * cones * cones;
  vec3 linear = clamp(
    mat3(
       4.0767416621, -1.2684380046, -0.0041960863,
      -3.3077115913,  2.6097574011, -0.7034186147,
       0.2309699292, -0.3413193965,  1.7076147010
    ) * cones,
    0.0,
    1.0
  );
  return mix(linear * 12.92, 1.055 * pow(max(linear, vec3(0.00001)), vec3(1.0 / 2.4)) - 0.055, step(vec3(0.0031308), linear));
}

vec3 asLight(vec3 blend, vec3 edgeHue, float core, float rim, float band, float line, float either, float total, float shimmer) {
  vec3 lab = blend;
  lab.yz *= 1.2;
  lab = mix(lab, ${fmtVec3(coreLab)}, 0.72 * exp(-core * core));
  vec3 edge = edgeHue;
  edge.yz *= 1.1;
  lab = mix(lab, edge, rim / (rim + band + 0.0001));
  vec3 colour = fromLab(lab);
  if (line > 0.0) {
    vec3 pale = mix(fromLab(edge), ${lineWhite}, 0.92 * (0.5 + 0.5 * shimmer));
    colour = (colour * either * (1.0 - line) + pale * line) / max(total, 0.0001);
  }
  return colour;
}

void main() {
  // Flip Y so origin matches DOM coordinates (0,0 top-left)
  vec2 pxPos = vec2(gl_FragCoord.x, uBox.y - gl_FragCoord.y);
  vec2 cell = floor(pxPos / uPixel);
  vec2 middle = (cell + 0.5) * uPixel;
  float place = mazeOf(cell);

  Arc arc = arcOf(middle);
  float ahead = aheadOf(arc, uWave.x, uWave.y);
  float clock = uWave.z;

  vec2 fromMiddle = middle - uBox * 0.5;
  float inside = insideBy(fromMiddle);
  bool byEdge = uLight.y > 0.0 && inside < 58.0;

  float share = 0.0;
  vec3 colour = vec3(0.0);

  if (uLight.x > 0.0 || byEdge) {
    float band = 0.0;
    if (uLight.x > 0.0 && ahead < 84.0) {
      if (ahead >= 0.0) {
        float k = 1.0 - ahead / 84.0;
        band = k * k * (3.0 - 2.0 * k);
      } else {
        float lobe = 0.5 + 0.5 * sin(arc.own.x * 0.0145 + clock * 1.35) * cos(arc.own.x * 0.0072 - clock * 0.75 + 1.1);
        float tail = 1.0 - clamp(-ahead / (196.0 * (0.6 + 0.7 * lobe)), 0.0, 1.0);
        band = pow(max(tail, 0.00001), 2.4);
      }
      band *= uLight.x * 0.88 * (0.62 + 0.38 * exp(-inside / 92.0));
    }

    float angle = atan(fromMiddle.y / uBox.y, fromMiddle.x / uBox.x);
    float shimmer = 0.5;
    float rim = 0.0;
    float line = 0.0;

    if (byEdge) {
      float deep = max(lumpAt(angle), 0.04);
      float arrived = 1.0 - smoothstep(-58.0, 42.0, ahead);
      float kept = smoothstep(-220.0, 220.0, aheadOf(arc, uLight.z, uWave.y));
      shimmer = 0.5 + 0.5 * sin(clock * 3.3 - 2.0 * angle);
      float there = arrived * kept * uLight.y * (0.8 + 0.2 * shimmer);
      float depth = inside / (9.0 * deep);
      rim = exp(-depth * depth) * there;
      float lineKept = smoothstep(-220.0, 220.0, aheadOf(arc, uLight.w, uWave.y));
      line = (inside < uPixel ? 1.0 : 0.0) * arrived * lineKept * uLight.y * 0.85 * mix(0.5, 1.0, smoothstep(0.1, 1.5, deep)) * (0.73 + 0.27 * shimmer);
    }

    float either = 1.0 - (1.0 - band) * (1.0 - rim);
    float total = 1.0 - (1.0 - either) * (1.0 - line);

    if (total > 0.0005) {
      float along = 0.12 + (arc.own.x * 0.0021 + clock * 0.13) + ahead * 0.0024 + 0.05 * sin(arc.own.y * 0.015 + clock);
      float edgeAlong = 0.35 + (angle / ROUND + clock * 0.27) + inside * 0.002;
      float lead = (ahead - 18.0) / 30.0;
      float trail = (ahead + 50.0) / 43.0;
      float core = (ahead + 5.0) / 16.0;
      float leads = exp(-lead * lead);
      float trails = exp(-trail * trail);

      vec3 blend = (ringAt(along) + leads * ${fmtVec3(leadLab)} + trails * ${fmtVec3(trailLab)}) / (1.0 + leads + trails);
      vec3 edgeHue = ringAt(edgeAlong);
      colour = asLight(blend, edgeHue, core, rim, band, line, either, total, shimmer);
      share = total;
    }
  }

  // Quantize into 8 crisp light levels through the maze dither matrix
  float lit = clamp(floor(share * 8.0 + place) / 8.0, 0.0, 1.0) * uFade;

  // Drifting 1x1 grid-pixel sparks near the crest
  float spark = 0.0;
  for (int i = 0; i < ${SPARK_COUNT}; i++) {
    vec3 one = uSparks[i];
    if (one.z > 0.004 && floor(one.xy / uPixel) == cell) {
      spark = max(spark, one.z);
    }
  }
  spark = clamp(spark * 0.58, 0.0, 1.0) * uFade;

  vec3 sparkColour = vec3(${SPARK_RGB[0].toFixed(3)}, ${SPARK_RGB[1].toFixed(3)}, ${SPARK_RGB[2].toFixed(3)});
  float alpha = clamp(lit + spark * (1.0 - lit), 0.0, 1.0);
  vec3 outRgb = (colour * lit * (1.0 - spark) + sparkColour * spark);

  // Subtle screen-like premultiplied output so dark areas stay untouched
  gl_FragColor = vec4(outRgb, alpha);
}
`.trim();
}

interface LumpSeed {
  angle: number;
  width: number;
  height: number;
  speed: number;
}

interface SparkSeed {
  angle: number;
  born: number;
  life: number;
  drift: number;
  offset: number;
  strength: number;
}

function createLumps(seed: number): LumpSeed[] {
  return Array.from({ length: LUMP_COUNT }, (_, i) => ({
    angle: (i / LUMP_COUNT) * Math.PI * 2 + hash1(seed + i * 3.1) * 0.65,
    width: 0.22 + hash1(seed + i * 7.3) * 0.34,
    height: 0.28 + hash1(seed + i * 11.7) * 0.68,
    speed: (hash1(seed + i * 13.9) - 0.5) * 0.55,
  }));
}

function createSparks(seed: number): SparkSeed[] {
  return Array.from({ length: SPARK_COUNT }, (_, i) => ({
    angle: hash1(seed + i * 5.71) * Math.PI * 2,
    born: 0.04 + hash1(seed + i * 9.13) * 0.68,
    life: 0.28 + hash1(seed + i * 14.37) * 0.42,
    drift: 36 + hash1(seed + i * 19.23) * 96,
    offset: -24 + hash1(seed + i * 23.81) * 58,
    strength: 0.65 + hash1(seed + i * 29.41) * 0.55,
  }));
}

function compileShader(
  gl: WebGLRenderingContext,
  type: number,
  source: string,
): WebGLShader | null {
  const shader = gl.createShader(type);
  if (!shader) return null;
  gl.shaderSource(shader, source);
  gl.compileShader(shader);
  if (!gl.getShaderParameter(shader, gl.COMPILE_STATUS)) {
    gl.deleteShader(shader);
    return null;
  }
  return shader;
}

export function DitherWaveOverlay({
  origin,
  runId,
  windowRadius = 14,
  onComplete,
}: DitherWaveOverlayProps) {
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const onCompleteRef = useRef(onComplete);
  onCompleteRef.current = onComplete;

  useEffect(() => {
    if (!origin || runId === 0) return;

    const canvas = canvasRef.current;
    if (!canvas) return;
    const parent = canvas.parentElement;
    if (!parent) return;

    const reducedMotion = window.matchMedia(
      '(prefers-reduced-motion: reduce)',
    ).matches;

    let width = Math.max(1, Math.round(parent.clientWidth));
    let height = Math.max(1, Math.round(parent.clientHeight));
    canvas.width = width;
    canvas.height = height;

    const cx = origin.x + origin.width * 0.5;
    const cy = origin.y + origin.height * 0.5;
    const cap = Math.max(12, origin.height * 0.5);
    const straightHalf = Math.max(0, origin.width * 0.5 - cap);
    const scaleX = 1.0;

    const computeTargetSize = (w: number, h: number) => {
      const corners: [number, number][] = [
        [0, 0],
        [w, 0],
        [0, h],
        [w, h],
      ];
      const maxCornerDist = corners.reduce((maxDist, [x, y]) => {
        const dx = Math.max(Math.abs(x - cx) - straightHalf, 0);
        const dy = y - cy;
        return Math.max(maxDist, Math.hypot(dx, dy));
      }, 100);
      return maxCornerDist + 260;
    };

    let targetSize = computeTargetSize(width, height);

    const seed = runId * 17.31 + 3.7;
    const lumps = createLumps(seed);
    const sparks = createSparks(seed + 41.2);
    const swayFrom = hash1(seed + 9.4) * Math.PI * 2;

    const gl = canvas.getContext('webgl', {
      alpha: true,
      premultipliedAlpha: true,
      antialias: false,
      depth: false,
      stencil: false,
    });

    if (gl) {
      const vert = compileShader(gl, gl.VERTEX_SHADER, VERTEX_SHADER);
      const frag = compileShader(
        gl,
        gl.FRAGMENT_SHADER,
        buildFragmentShader(windowRadius),
      );
      const program = gl.createProgram();

      if (vert && frag && program) {
        gl.attachShader(program, vert);
        gl.attachShader(program, frag);
        gl.linkProgram(program);

        if (gl.getProgramParameter(program, gl.LINK_STATUS)) {
          gl.useProgram(program);
          gl.viewport(0, 0, width, height);
          gl.clearColor(0, 0, 0, 0);

          const buf = gl.createBuffer();
          gl.bindBuffer(gl.ARRAY_BUFFER, buf);
          gl.bufferData(
            gl.ARRAY_BUFFER,
            new Float32Array([-1, -1, 1, -1, -1, 1, 1, 1]),
            gl.STATIC_DRAW,
          );
          const posLoc = gl.getAttribLocation(program, 'aPos');
          gl.enableVertexAttribArray(posLoc);
          gl.vertexAttribPointer(posLoc, 2, gl.FLOAT, false, 0, 0);

          const uBox = gl.getUniformLocation(program, 'uBox');
          const uPixel = gl.getUniformLocation(program, 'uPixel');
          const uOrigin = gl.getUniformLocation(program, 'uOrigin');
          const uWave = gl.getUniformLocation(program, 'uWave');
          const uLight = gl.getUniformLocation(program, 'uLight');
          const uFade = gl.getUniformLocation(program, 'uFade');
          const uHues = gl.getUniformLocation(program, 'uHues');
          const uLumps = gl.getUniformLocation(program, 'uLumps');
          const uSparks = gl.getUniformLocation(program, 'uSparks');

          const hueData = new Float32Array(
            WAVE_HUES_RGB.flatMap((rgb) => rgbToOklab(rgb)),
          );
          gl.uniform2f(uBox, width, height);
          gl.uniform1f(uPixel, PIXEL_PITCH);
          gl.uniform4f(uOrigin, cx, cy, straightHalf, scaleX);
          gl.uniform3fv(uHues, hueData);

          const lumpData = new Float32Array(LUMP_COUNT * 3);
          const sparkData = new Float32Array(SPARK_COUNT * 3);

          let rafId = 0;
          let disposed = false;
          let notifiedComplete = false;
          const startTime = performance.now();

          const drawFrame = (now: number) => {
            const elapsedMs = now - startTime;
            const elapsedSec = elapsedMs / 1000;
            const t = Math.min(1, elapsedMs / TOTAL_DURATION_MS);
            const runT = Math.min(1, elapsedMs / OPTIMIZE_DONE_MS);
            const clearT =
              elapsedMs <= OPTIMIZE_DONE_MS
                ? 0
                : Math.min(1, (elapsedMs - OPTIMIZE_DONE_MS) / FRAME_CLEAR_MS);

            // Wave expands across the entire window during the Running phase (0..2200ms)
            const grow = easeOutWave(Math.min(1, runT / 0.88));
            const size = cap + (targetSize - cap) * grow;
            const swayAmp =
              elapsedMs >= OPTIMIZE_DONE_MS
                ? 0
                : 18 * Math.sin(Math.min(1, runT / 0.88) * Math.PI);

            const bandIn = smoothstep(0.0, 0.08, runT);
            const bandOut = 1 - smoothstep(0.58, 0.98, runT);
            const bandStrength = bandIn * bandOut * 0.92;

            // Frame rim lights up during Running and stays lit until Optimized hits, then clears away smoothly
            const edgeIn = smoothstep(0.06, 0.28, runT);
            const edgeOut = 1 - smoothstep(0.20, 1.0, clearT);
            const edgeStrength = edgeIn * edgeOut * 0.88;

            const edgeClearSize =
              clearT <= 0
                ? -999
                : -999 + (targetSize + 1500) * smoothstep(0.0, 0.92, clearT);
            const lineClearSize =
              clearT <= 0
                ? -999
                : -999 + (targetSize + 1500) * smoothstep(0.10, 1.0, clearT);
            const fade = 1 - smoothstep(0.55, 1.0, clearT);

            for (let i = 0; i < LUMP_COUNT; i++) {
              const l = lumps[i];
              lumpData[i * 3] = l.angle + elapsedSec * l.speed;
              lumpData[i * 3 + 1] = l.width;
              lumpData[i * 3 + 2] = l.height;
            }

            for (let i = 0; i < SPARK_COUNT; i++) {
              const s = sparks[i];
              const age = (runT - s.born) / s.life;
              if (age <= 0 || age >= 1 || clearT > 0.25) {
                sparkData[i * 3] = -999;
                sparkData[i * 3 + 1] = -999;
                sparkData[i * 3 + 2] = 0;
              } else {
                const birthGrow = easeOutWave(Math.min(1, s.born / 0.88));
                const birthSize = cap + (targetSize - cap) * birthGrow;
                const r = birthSize + s.offset + s.drift * age;
                const sx = cx + Math.cos(s.angle) * (r + straightHalf * 0.55);
                const sy = cy + Math.sin(s.angle) * r;
                const env = Math.sin(age * Math.PI);
                sparkData[i * 3] = sx;
                sparkData[i * 3 + 1] = sy;
                sparkData[i * 3 + 2] = env * s.strength;
              }
            }

            gl.clear(gl.COLOR_BUFFER_BIT);
            gl.uniform4f(uWave, size, swayAmp, elapsedSec, swayFrom);
            gl.uniform4f(
              uLight,
              bandStrength,
              edgeStrength,
              edgeClearSize,
              lineClearSize,
            );
            gl.uniform1f(uFade, fade);
            gl.uniform3fv(uLumps, lumpData);
            gl.uniform3fv(uSparks, sparkData);
            gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);

            return t >= 1;
          };

          const ro = new ResizeObserver(() => {
            if (disposed) return;
            const nextW = Math.max(1, Math.round(parent.clientWidth));
            const nextH = Math.max(1, Math.round(parent.clientHeight));
            if (nextW === width && nextH === height) return;
            width = nextW;
            height = nextH;
            canvas.width = width;
            canvas.height = height;
            targetSize = computeTargetSize(width, height);
            gl.viewport(0, 0, width, height);
            gl.uniform2f(uBox, width, height);
            if (reducedMotion) drawFrame(startTime);
          });
          ro.observe(parent);

          if (reducedMotion) {
            gl.clear(gl.COLOR_BUFFER_BIT);
            onCompleteRef.current?.();
            return () => {
              disposed = true;
              ro.disconnect();
              if (buf) gl.deleteBuffer(buf);
              gl.deleteProgram(program);
              gl.deleteShader(vert);
              gl.deleteShader(frag);
            };
          }

          const render = (now: number) => {
            if (disposed) return;
            const done = drawFrame(now);
            if (done) {
              gl.clear(gl.COLOR_BUFFER_BIT);
              if (!notifiedComplete) {
                notifiedComplete = true;
                onCompleteRef.current?.();
              }
              return;
            }
            rafId = window.requestAnimationFrame(render);
          };

          rafId = window.requestAnimationFrame(render);

          return () => {
            disposed = true;
            ro.disconnect();
            window.cancelAnimationFrame(rafId);
            if (buf) gl.deleteBuffer(buf);
            gl.deleteProgram(program);
            gl.deleteShader(vert);
            gl.deleteShader(frag);
          };
        }
        gl.deleteProgram(program);
      }
      if (vert) gl.deleteShader(vert);
      if (frag) gl.deleteShader(frag);
    }

    // Lightweight Canvas 2D pixel-dither fallback if WebGL is unavailable
    const ctx = canvas.getContext('2d');
    if (!ctx) {
      onCompleteRef.current?.();
      return;
    }

    const bayer4 = [0, 2, 1, 3];
    let rafId = 0;
    let disposed = false;
    let notifiedComplete = false;
    const startTime = performance.now();

    const drawFallback = (now: number) => {
      const cols = Math.ceil(width / PIXEL_PITCH);
      const rows = Math.ceil(height / PIXEL_PITCH);
      const elapsedMs = now - startTime;
      const t = Math.min(1, elapsedMs / TOTAL_DURATION_MS);
      const runT = Math.min(1, elapsedMs / OPTIMIZE_DONE_MS);
      const clearT =
        elapsedMs <= OPTIMIZE_DONE_MS
          ? 0
          : Math.min(1, (elapsedMs - OPTIMIZE_DONE_MS) / FRAME_CLEAR_MS);

      const clock = elapsedMs / 1000;
      const grow = easeOutWave(Math.min(1, runT / 0.88));
      const size = cap + (targetSize - cap) * grow;
      const bandFade =
        (1 - smoothstep(0.58, 0.98, runT)) * smoothstep(0.0, 0.08, runT);
      const edgeFade =
        smoothstep(0.08, 0.30, runT) * (1 - smoothstep(0.20, 1.0, clearT)) * 0.82;

      ctx.clearRect(0, 0, width, height);
      for (let r = 0; r < rows; r++) {
        const my = (r + 0.5) * PIXEL_PITCH;
        const ty = Math.floor(r / 6);
        const qy = r - ty * 6;
        for (let c = 0; c < cols; c++) {
          const mx = (c + 0.5) * PIXEL_PITCH;
          const edgeDist = Math.min(mx, width - mx, my, height - my);
          let share = 0;
          if (edgeFade > 0.01 && edgeDist < 22) {
            share = Math.exp(-Math.pow(edgeDist / 8, 2)) * edgeFade;
            if (edgeDist < PIXEL_PITCH) share = Math.max(share, edgeFade * 0.9);
          }
          if (bandFade > 0.01) {
            const dx = Math.max(Math.abs(mx - cx) - straightHalf, 0);
            const dy = my - cy;
            const ahead = Math.hypot(dx, dy) - size;
            if (ahead <= 80 && ahead >= -180) {
              const band =
                ahead >= 0
                  ? Math.pow(1 - ahead / 80, 2)
                  : Math.pow(1 + ahead / 180, 2.4);
              share = Math.max(share, band * bandFade);
            }
          }
          if (share <= 0.02) continue;

          const tx = Math.floor(c / 6);
          const qx = c - tx * 6;
          const diag =
            hash1(tx * 12.9898 + ty * 78.233) < 0.5
              ? Math.abs(qx - qy)
              : Math.abs(qx + qy - 5);
          const place = ((diag * 6 + bayer4[qx & 3] * 1.5) % 36) / 36;
          const lit = Math.min(1, Math.floor(share * 8 + place) / 8);
          if (lit <= 0.02) continue;

          const hueIdx =
            Math.abs(Math.floor((c + r + clock * 10) * 0.06)) % WAVE_HUES_RGB.length;
          const [rr, gg, bb] = WAVE_HUES_RGB[hueIdx];
          ctx.fillStyle = `rgba(${rr}, ${gg}, ${bb}, ${(lit * 0.72).toFixed(2)})`;
          ctx.fillRect(c * PIXEL_PITCH, r * PIXEL_PITCH, PIXEL_PITCH, PIXEL_PITCH);
        }
      }
      return t >= 1;
    };

    const roFallback = new ResizeObserver(() => {
      if (disposed) return;
      width = Math.max(1, Math.round(parent.clientWidth));
      height = Math.max(1, Math.round(parent.clientHeight));
      canvas.width = width;
      canvas.height = height;
      targetSize = computeTargetSize(width, height);
    });
    roFallback.observe(parent);

    if (reducedMotion) {
      ctx.clearRect(0, 0, width, height);
      onCompleteRef.current?.();
      return () => {
        disposed = true;
        roFallback.disconnect();
      };
    }

    const renderFallback = (now: number) => {
      if (disposed) return;
      const done = drawFallback(now);
      if (done) {
        ctx.clearRect(0, 0, width, height);
        if (!notifiedComplete) {
          notifiedComplete = true;
          onCompleteRef.current?.();
        }
        return;
      }
      rafId = window.requestAnimationFrame(renderFallback);
    };

    rafId = window.requestAnimationFrame(renderFallback);
    return () => {
      disposed = true;
      roFallback.disconnect();
      window.cancelAnimationFrame(rafId);
    };
  }, [origin, runId, windowRadius]);

  if (!origin) return null;

  return (
    <canvas
      ref={canvasRef}
      data-testid="dither-wave-overlay"
      aria-hidden="true"
      className="pointer-events-none absolute inset-0 z-50 w-full h-full [image-rendering:pixelated]"
    />
  );
}
