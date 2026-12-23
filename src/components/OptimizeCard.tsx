import { useEffect, useRef, useState } from 'react';
import { Zap } from 'lucide-react';
import { MorphStatusButton } from './MorphStatusButton';

interface OptimizeCardProps {
  onOptimize?: (originRect: DOMRect) => void;
}

const OPTIMIZE_DURATION_MS = 2200;
const PIXEL_PITCH = 3;

// Tear's own refined palette: blue -> teal -> soft lavender (smoothly interpolated, zero banding)
const TEAR_PALETTE: [number, number, number][] = [
  [96, 165, 250],  // #60A5FA CPU blue
  [94, 194, 166],  // #5EC2A6 GPU teal
  [125, 211, 252], // #7DD3FC crisp sky
  [157, 140, 240], // #9D8CF0 RAM lavender
  [129, 140, 248], // #818CF8 indigo
];

function lerp(a: number, b: number, t: number): number {
  return a + (b - a) * t;
}

function clamp01(v: number): number {
  return v < 0 ? 0 : v > 1 ? 1 : v;
}

function easeOutCubic(t: number): number {
  return 1 - Math.pow(1 - clamp01(t), 3);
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

// Same 6x6 maze ordered dither used by DitherWaveOverlay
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

export function OptimizeCard({ onOptimize }: OptimizeCardProps) {
  const [status, setStatus] = useState<'idle' | 'optimizing' | 'done'>('idle');
  const buttonRef = useRef<HTMLButtonElement>(null);
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const rafRef = useRef<number>(0);

  // Continuous animation state so idle -> optimizing -> done never jumps or teleports
  const chargeRef = useRef(0);        // 0 = calm idle, 1 = fully charged up
  const sweepActiveRef = useRef(0);   // smooth envelope 0..1 while the sweep crest travels
  const sweepPosRef = useRef(-0.3);   // continuous horizontal position of the sweep crest
  const statusRef = useRef(status);
  statusRef.current = status;

  useEffect(() => {
    return () => {
      if (rafRef.current) window.cancelAnimationFrame(rafRef.current);
    };
  }, []);

  // Full-bleed edge-to-edge maze-dither field fading smoothly upward like the sparkline graphs
  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const ctx = canvas.getContext('2d');
    if (!ctx) return;

    const reducedMotion = window.matchMedia(
      '(prefers-reduced-motion: reduce)',
    ).matches;

    let animId = 0;
    let width = 0;
    let height = 0;
    let cols = 0;
    let rows = 0;
    let mazeCache: Float32Array = new Float32Array(0);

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

      // Smoothly ramp charge level instead of hard-switching modes
      const targetCharge =
        statusRef.current === 'idle' ? 0 : 1;
      const chargeSpeed = statusRef.current === 'optimizing' ? 1.45 : 2.2;
      const blend = 1 - Math.exp(-chargeSpeed * dt);
      chargeRef.current = lerp(chargeRef.current, targetCharge, blend);

      const targetSweep = statusRef.current === 'optimizing' ? 1 : 0;
      sweepActiveRef.current = lerp(
        sweepActiveRef.current,
        targetSweep,
        1 - Math.exp(-5.0 * dt),
      );

      const charge = chargeRef.current;
      const sweepEnv = sweepActiveRef.current;
      const sweepPos = sweepPosRef.current;

      // Single continuous vertical curve rising smoothly from idle (1.95) to charged (1.22)
      const nyPower = lerp(1.95, 1.22, charge);
      const baseStrength = lerp(0.56, 0.88, charge);
      const baseAlpha = lerp(0.24, 0.34, charge);
      const heightAlpha = lerp(0.36, 0.44, charge);
      const paletteSpeed = lerp(0.18, 0.24, charge);

      for (let r = 0; r < rows; r++) {
        const ny = (r + 0.5) / Math.max(1, rows);

        for (let c = 0; c < cols; c++) {
          const nx = Math.min(1, c / Math.max(1, cols - 1));
          const place = mazeCache[r * cols + c];

          // Continuous drifting wave across all states (no phase jump on click or completion)
          const drift =
            0.08 * Math.sin(nx * 5.6 - timeSec * 0.92) +
            0.05 * Math.cos(nx * 10.2 + timeSec * 0.6);
          const heightProfile = Math.pow(
            clamp01(ny + drift * (1 - ny * 0.35)),
            nyPower,
          );
          if (heightProfile < 0.025) continue;

          // Subtle rolling shimmer present gently across all states
          const shimmer = 0.86 + 0.14 * Math.sin(nx * 5.8 - timeSec * 1.1);

          // Soft traveling crest during optimization that fades in/out continuously
          const crestDist = (nx - sweepPos) / 0.22;
          const crest = sweepEnv * Math.exp(-crestDist * crestDist);

          const share = heightProfile * (baseStrength * shimmer + crest * 0.38);
          const lit = Math.min(1, Math.floor(share * 8 + place) / 8);
          if (lit <= 0.05) continue;

          const [rr, gg, bb] = samplePalette(
            TEAR_PALETTE,
            nx * 2.9 + timeSec * paletteSpeed + (1 - ny) * 0.38,
          );

          // Gentle cool tint boost on crest without harsh white shine
          const lift = crest * heightProfile * 0.2;
          const outR = Math.round(rr + (212 - rr) * lift);
          const outG = Math.round(gg + (232 - gg) * lift);
          const outB = Math.round(bb + (252 - bb) * lift);
          const alpha =
            lit * (baseAlpha + heightProfile * heightAlpha + crest * 0.12);

          ctx.fillStyle = `rgba(${outR}, ${outG}, ${outB}, ${Math.min(0.88, alpha).toFixed(2)})`;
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
      chargeRef.current = statusRef.current === 'idle' ? 0 : 1;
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
  }, []);

  const handleClick = () => {
    if (status !== 'idle') return;

    const btn = buttonRef.current;
    if (btn && onOptimize) {
      onOptimize(btn.getBoundingClientRect());
    }

    const reducedMotion = window.matchMedia(
      '(prefers-reduced-motion: reduce)',
    ).matches;
    if (reducedMotion) {
      chargeRef.current = 1;
      setStatus('done');
      return Promise.resolve();
    }

    setStatus('optimizing');
    sweepPosRef.current = -0.25;

    return new Promise<void>((resolve) => {
      const startTime = performance.now();
      const step = (now: number) => {
        const elapsed = now - startTime;
        const t = Math.min(1, elapsed / OPTIMIZE_DURATION_MS);
        const eased = easeOutCubic(t);
        sweepPosRef.current = lerp(-0.25, 1.35, eased);
        if (t < 1) {
          rafRef.current = window.requestAnimationFrame(step);
        } else {
          setStatus('done');
          resolve();
        }
      };

      rafRef.current = window.requestAnimationFrame(step);
    });
  };

  const headline =
    status === 'optimizing'
      ? 'Optimizing'
      : status === 'done'
        ? 'Optimized'
        : 'Optimize';

  return (
    <div
      data-testid="optimize-card"
      className="tear-glass-v2 relative isolate overflow-hidden rounded-[12px] w-full h-[126px] px-[16px] py-[15px] flex flex-col justify-start"
    >
      {/* Full-bleed pixel maze-dither field fading smoothly up toward the top like the sparkline graphs */}
      <canvas
        ref={canvasRef}
        aria-hidden="true"
        className="tear-graph-fade pointer-events-none absolute inset-0 w-full h-full block [image-rendering:pixelated]"
      />

      {/* Top white glow disabled
      <div
        aria-hidden="true"
        className="pointer-events-none absolute inset-x-[18%] top-0 z-10 h-px bg-gradient-to-r from-transparent via-white/[0.09] to-transparent"
      />
      */}

      {/* Header + compact frosted-blur action button over the faded top area */}
      <div className="relative z-10 flex flex-col gap-[5px] min-w-0">
        <div className="flex items-center justify-between gap-[10px]">
          <span
            data-testid="optimize-status-value"
            className="text-[19px] font-semibold tracking-[-0.025em] leading-[1.15] text-white whitespace-nowrap"
          >
            {headline}
          </span>

          <MorphStatusButton
            ref={buttonRef}
            data-testid="optimize-btn"
            idleIcon={
              <Zap
                aria-hidden="true"
                className="w-[12px] h-[12px] shrink-0"
                strokeWidth={2.1}
              />
            }
            loadingLabel="Running…"
            successLabel="Optimized"
            errorLabel="Failed"
            resetAfter={0}
            disabled={status === 'done'}
            onClick={handleClick}
          >
            Run
          </MorphStatusButton>
        </div>

        <p className="text-[12px] font-normal tracking-[-0.005em] leading-[1.35] text-white/[0.48] truncate">
          Optimizes your computer with 1 click.
        </p>
      </div>
    </div>
  );
}
