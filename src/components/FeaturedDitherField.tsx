import { useEffect, useRef } from 'react';

export type FeaturedAccent = 'blue' | 'green' | 'crimson';

interface FeaturedDitherFieldProps {
  accent: FeaturedAccent;
  active?: boolean;
  sweepTrigger?: number;
}

const PIXEL_PITCH = 3;

const BLUE_PALETTE: [number, number, number][] = [
  [59, 130, 246],  // #3B82F6 Tear CPU blue
  [96, 165, 250],  // #60A5FA soft sky blue
  [125, 211, 252], // #7DD3FC crisp ice sky
  [129, 140, 248], // #818CF8 cool indigo
];

const GREEN_PALETTE: [number, number, number][] = [
  [84, 168, 24],   // deep NVIDIA emerald
  [118, 185, 0],   // #76B900 signature NVIDIA green
  [132, 204, 22],  // #84CC16 vibrant lime
  [74, 222, 128],  // #4ADE80 cool mint highlight
];

const CRIMSON_PALETTE: [number, number, number][] = [
  [185, 28, 28],   // deep ruby red
  [220, 38, 38],   // crisp crimson
  [244, 63, 94],   // rose-ruby highlight
  [239, 68, 68],   // warm red glow
];

function lerp(a: number, b: number, t: number): number {
  return a + (b - a) * t;
}

function clamp01(v: number): number {
  return v < 0 ? 0 : v > 1 ? 1 : v;
}

function hash2(x: number, y: number): number {
  const s = Math.sin(x * 12.9898 + y * 78.233) * 43758.5453;
  return s - Math.floor(s);
}

function samplePalette(
  palette: [number, number, number][],
  t: number,
): [number, number, number] {
  const n = palette.length;
  const wrapped = ((t % n) + n) % n;
  const i0 = Math.floor(wrapped);
  const i1 = (i0 + 1) % n;
  const f = wrapped - i0;
  const s = f * f * (3 - 2 * f);
  const a = palette[i0];
  const b = palette[i1];
  return [
    a[0] + (b[0] - a[0]) * s,
    a[1] + (b[1] - a[1]) * s,
    a[2] + (b[2] - a[2]) * s,
  ];
}

// Exact same 6x6 maze ordered dither used by OptimizeCard
function mazeCell(col: number, row: number): number {
  const tx = Math.floor(col / 6);
  const ty = Math.floor(row / 6);
  const qx = col - tx * 6;
  const qy = row - ty * 6;
  const d = hash2(tx, ty) < 0.5 ? Math.abs(qx - qy) : Math.abs(qx + qy - 5);
  const before =
    d < 0.5 ? 0 : d < 1.5 ? 6 : d < 2.5 ? 16 : d < 3.5 ? 24 : d < 4.5 ? 30 : 34;
  const many =
    d < 0.5 ? 6 : d < 1.5 ? 10 : d < 2.5 ? 8 : d < 3.5 ? 6 : d < 4.5 ? 4 : 2;
  const mod4 = qx & 3;
  const fourth = mod4 === 0 ? 0 : mod4 === 1 ? 0.5 : mod4 === 2 ? 0.25 : 0.75;
  return (before + many * fourth) / 36;
}

/**
 * Tear's signature 6x6 maze-dither pixel wave tailored for featured General cards.
 * Rises softly along the bottom plane and fades seamlessly into dark obsidian
 * beneath the card header and description.
 */
export function FeaturedDitherField({
  accent,
  active = false,
  sweepTrigger = 0,
}: FeaturedDitherFieldProps) {
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const activeRef = useRef(active);
  const chargeRef = useRef(active ? 1 : 0);
  const sweepRef = useRef({ active: false, pos: -0.3, env: 0 });
  const prevTriggerRef = useRef(sweepTrigger);

  activeRef.current = active;

  useEffect(() => {
    if (sweepTrigger !== prevTriggerRef.current) {
      prevTriggerRef.current = sweepTrigger;
      sweepRef.current = { active: true, pos: -0.25, env: 1 };
    }
  }, [sweepTrigger]);

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const ctx = canvas.getContext('2d');
    if (!ctx) return;

    const palette =
      accent === 'blue'
        ? BLUE_PALETTE
        : accent === 'green'
          ? GREEN_PALETTE
          : CRIMSON_PALETTE;
    const phaseOffset =
      accent === 'blue' ? 0 : accent === 'green' ? 2.1 : 4.2;
    const reducedMotion = window.matchMedia(
      '(prefers-reduced-motion: reduce)',
    ).matches;

    let animId = 0;
    let width = 0;
    let height = 0;
    let cols = 0;
    let rows = 0;
    let mazeCache = new Float32Array(0);

    const resize = () => {
      const parent = canvas.parentElement;
      if (!parent) return;
      width = Math.max(1, Math.round(parent.clientWidth));
      height = Math.max(1, Math.round(parent.clientHeight));
      canvas.width = width;
      canvas.height = height;
      cols = Math.ceil(width / PIXEL_PITCH);
      rows = Math.ceil(height / PIXEL_PITCH);
      mazeCache = new Float32Array(cols * rows);
      for (let r = 0; r < rows; r++) {
        for (let c = 0; c < cols; c++) {
          mazeCache[r * cols + c] = mazeCell(c, r);
        }
      }
    };

    const draw = (timeSec: number, dt: number) => {
      ctx.clearRect(0, 0, width, height);

      const targetCharge = activeRef.current ? 1 : 0;
      chargeRef.current = lerp(
        chargeRef.current,
        targetCharge,
        1 - Math.exp(-3.2 * dt),
      );
      const charge = chargeRef.current;

      const sweep = sweepRef.current;
      if (sweep.active) {
        sweep.pos += dt * 1.45;
        if (sweep.pos > 1.35) {
          sweep.active = false;
        }
      }
      sweep.env = lerp(
        sweep.env,
        sweep.active ? 1 : 0,
        1 - Math.exp(-6.0 * dt),
      );

      // Calm, low-slung wave staying well below the title & description
      const nyPower = lerp(2.85, 2.25, charge);
      const baseStrength = lerp(0.56, 0.78, charge);
      const baseAlpha = lerp(0.18, 0.25, charge);
      const heightAlpha = lerp(0.26, 0.34, charge);
      const paletteSpeed = lerp(0.14, 0.2, charge);

      // Top 36% is always transparent; skip iterating it
      const startRow = Math.floor(rows * 0.36);

      for (let r = startRow; r < rows; r++) {
        const ny = (r + 0.5) / Math.max(1, rows);

        for (let c = 0; c < cols; c++) {
          const nx = Math.min(1, c / Math.max(1, cols - 1));
          const place = mazeCache[r * cols + c];

          const drift =
            0.065 * Math.sin(nx * 5.2 - timeSec * 0.78 + phaseOffset) +
            0.04 * Math.cos(nx * 9.6 + timeSec * 0.52 + phaseOffset);

          const heightProfile = Math.pow(
            clamp01(ny + drift * (1 - ny * 0.35)),
            nyPower,
          );
          if (heightProfile < 0.03) continue;

          const shimmer =
            0.88 + 0.12 * Math.sin(nx * 5.4 - timeSec * 0.95 + phaseOffset);

          const crestDist = (nx - sweep.pos) / 0.22;
          const crest = sweep.env * Math.exp(-crestDist * crestDist);

          const share = heightProfile * (baseStrength * shimmer + crest * 0.42);
          const lit = Math.min(1, Math.floor(share * 8 + place) / 8);
          if (lit <= 0.05) continue;

          const [rr, gg, bb] = samplePalette(
            palette,
            nx * 2.4 + timeSec * paletteSpeed + (1 - ny) * 0.35 + phaseOffset,
          );

          const lift = crest * heightProfile * 0.24;
          const outR = Math.round(rr + (235 - rr) * lift);
          const outG = Math.round(gg + (245 - gg) * lift);
          const outB = Math.round(bb + (255 - bb) * lift);
          const alpha =
            lit * (baseAlpha + heightProfile * heightAlpha + crest * 0.14);

          ctx.fillStyle = `rgba(${outR}, ${outG}, ${outB}, ${Math.min(0.68, alpha).toFixed(2)})`;
          ctx.fillRect(
            c * PIXEL_PITCH,
            r * PIXEL_PITCH,
            PIXEL_PITCH,
            PIXEL_PITCH,
          );
        }
      }
    };

    resize();
    const ro = new ResizeObserver(() => {
      resize();
      if (reducedMotion) draw(0.45, 1);
    });
    if (canvas.parentElement) ro.observe(canvas.parentElement);

    if (reducedMotion) {
      draw(0.45, 1);
      return () => ro.disconnect();
    }

    const start = performance.now();
    let prev = start;
    const loop = (now: number) => {
      const dt = Math.min(0.05, Math.max(0.001, (now - prev) / 1000));
      prev = now;
      draw((now - start) / 1000, dt);
      animId = window.requestAnimationFrame(loop);
    };
    animId = window.requestAnimationFrame(loop);

    return () => {
      ro.disconnect();
      window.cancelAnimationFrame(animId);
    };
  }, [accent]);

  return (
    <canvas
      ref={canvasRef}
      aria-hidden="true"
      className="pointer-events-none absolute inset-0 z-0 w-full h-full block [image-rendering:pixelated]"
      style={{
        WebkitMaskImage:
          'linear-gradient(to top, rgba(0,0,0,0.92) 0%, rgba(0,0,0,0.58) 32%, rgba(0,0,0,0.12) 56%, rgba(0,0,0,0) 74%)',
        maskImage:
          'linear-gradient(to top, rgba(0,0,0,0.92) 0%, rgba(0,0,0,0.58) 32%, rgba(0,0,0,0.12) 56%, rgba(0,0,0,0) 74%)',
      }}
    />
  );
}
