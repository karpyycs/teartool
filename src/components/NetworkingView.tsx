import { useCallback, useEffect, useId, useMemo, useRef, useState } from 'react';
import {
  AlertTriangle,
  ArrowDown,
  ArrowUp,
  Check,
  ChevronUp,
  Globe,
  Play,
  RotateCcw,
  Square,
  X,
  Zap,
} from 'lucide-react';
import { MorphStatusButton, type MorphStatus } from './MorphStatusButton';
import { TearScrollArea } from './TearScrollArea';
import {
  DNS_PRESETS,
  INITIAL_NETWORK_SNAPSHOT,
  buildTestRunProfile,
  computeLatencyStats,
  evaluateConnectionActivities,
  gradeAccentColor,
  gradeFromDelta,
  type DnsPresetId,
  type LatencyStats,
  type NetworkTestSnapshot,
  type TestPhase,
} from './networkTest';

const TEST_DURATION_MS = 6200;
const PHASE_UNLOADED_END = 0.27;
const PHASE_DOWNLOAD_END = 0.64;

const SPECTRUM_PITCH = 3;

function hash2(x: number, y: number): number {
  const s = Math.sin(x * 12.9898 + y * 78.233) * 43758.5453;
  return s - Math.floor(s);
}

// Tear's signature 6x6 ordered maze-dither cell used in OptimizeCard & FeaturedDitherField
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

function clamp01(v: number): number {
  return v < 0 ? 0 : v > 1 ? 1 : v;
}

/**
 * Tear-native Bufferbloat Latency vs Load spectrum chamber.
 * Left side renders Tear's living 6x6 maze-dither in muted rose-violet (Latency pressure),
 * right side renders a silky frosted sky-teal atmosphere (Available Load headroom).
 */
function BufferbloatSpectrumBar({
  latencyShare,
  isRunning,
}: {
  latencyShare: number;
  isRunning: boolean;
}) {
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const runningRef = useRef(isRunning);
  runningRef.current = isRunning;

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
    let mazeCache = new Float32Array(0);

    const resize = () => {
      const parent = canvas.parentElement;
      if (!parent) return;
      width = Math.max(1, Math.round(parent.clientWidth));
      height = Math.max(1, Math.round(parent.clientHeight));
      canvas.width = width;
      canvas.height = height;
      cols = Math.ceil(width / SPECTRUM_PITCH);
      rows = Math.ceil(height / SPECTRUM_PITCH);
      mazeCache = new Float32Array(cols * rows);
      for (let r = 0; r < rows; r++) {
        for (let c = 0; c < cols; c++) {
          mazeCache[r * cols + c] = mazeCell(c, r);
        }
      }
    };

    const draw = (timeSec: number) => {
      ctx.clearRect(0, 0, width, height);
      const speed = runningRef.current ? 1.55 : 0.7;

      for (let r = 0; r < rows; r++) {
        const ny = (r + 0.5) / Math.max(1, rows);
        const verticalBell = Math.sin(ny * Math.PI);

        for (let c = 0; c < cols; c++) {
          const nx = (c + 0.5) / Math.max(1, cols);
          const place = mazeCache[r * cols + c];

          const wave =
            0.55 +
            0.28 * Math.sin(nx * 6.5 - timeSec * speed + ny * 2.2) +
            0.17 * Math.cos(nx * 11.4 + timeSec * (speed * 0.7));

          const density = clamp01(
            (0.32 + nx * 0.54) * (0.52 + verticalBell * 0.48) * wave,
          );
          const lit = Math.min(1, Math.floor(density * 7 + place) / 7);
          if (lit <= 0.08) continue;

          const rr = Math.round(168 + nx * 64);
          const gg = Math.round(86 + (1 - nx) * 44);
          const bb = Math.round(184 + (1 - nx) * 56);
          const alpha = lit * (0.28 + nx * 0.48);

          ctx.fillStyle = `rgba(${rr}, ${gg}, ${bb}, ${Math.min(0.76, alpha).toFixed(2)})`;
          ctx.fillRect(
            c * SPECTRUM_PITCH,
            r * SPECTRUM_PITCH,
            SPECTRUM_PITCH - 0.4,
            SPECTRUM_PITCH - 0.4,
          );
        }
      }
    };

    resize();
    const ro = new ResizeObserver(() => {
      resize();
      if (reducedMotion) draw(0.4);
    });
    if (canvas.parentElement) ro.observe(canvas.parentElement);

    if (reducedMotion) {
      draw(0.4);
      return () => ro.disconnect();
    }

    const start = performance.now();
    const loop = (now: number) => {
      draw((now - start) / 1000);
      animId = window.requestAnimationFrame(loop);
    };
    animId = window.requestAnimationFrame(loop);

    return () => {
      ro.disconnect();
      window.cancelAnimationFrame(animId);
    };
  }, []);

  const pct = Math.min(82, Math.max(18, Math.round(latencyShare * 100)));

  return (
    <div
      aria-label={`Latency pressure ${pct}%, Load headroom ${100 - pct}%`}
      className="relative h-[56px] w-full rounded-[8px] border border-white/[0.08] bg-[#0B0B0B]/80 overflow-hidden select-none"
    >
      {/* Left chamber: Latency dither field */}
      <div
        style={{
          width: `${pct}%`,
          transition: 'width 460ms cubic-bezier(0.22, 1, 0.36, 1)',
        }}
        className="absolute inset-y-0 left-0 overflow-hidden bg-gradient-to-r from-[#8B5CF6]/[0.10] via-[#C084FC]/[0.16] to-[#EC4899]/[0.20]"
      >
        <canvas
          ref={canvasRef}
          aria-hidden="true"
          className="w-full h-full block [image-rendering:pixelated]"
        />
      </div>

      {/* Right chamber: Silky frosted sky-teal Load chamber */}
      <div
        style={{
          left: `${pct}%`,
          transition: 'left 460ms cubic-bezier(0.22, 1, 0.36, 1)',
        }}
        className="absolute inset-y-0 right-0 overflow-hidden"
      >
        <div
          style={{
            background:
              'radial-gradient(ellipse 95% 110% at 38% 50%, rgba(94, 194, 166, 0.24) 0%, rgba(56, 189, 248, 0.16) 48%, rgba(14, 165, 233, 0.04) 100%)',
          }}
          className="w-full h-full"
        />
        <div
          aria-hidden="true"
          className="pointer-events-none absolute inset-0 bg-gradient-to-b from-white/[0.045] via-transparent to-black/[0.24]"
        />
      </div>

      {/* Precision frosted balance divider */}
      <div
        aria-hidden="true"
        style={{
          left: `${pct}%`,
          transition: 'left 460ms cubic-bezier(0.22, 1, 0.36, 1)',
        }}
        className="pointer-events-none absolute inset-y-0 -translate-x-1/2 flex flex-col items-center justify-between z-10"
      >
        <span className="w-[5px] h-[5px] -mt-[2px] rounded-full bg-white/[0.55] border border-black/60" />
        <span className="w-[1.5px] flex-1 bg-white/[0.34] shadow-[0_0_8px_rgba(255,255,255,0.28)]" />
        <span className="w-[5px] h-[5px] -mb-[2px] rounded-full bg-white/[0.55] border border-black/60" />
      </div>
    </div>
  );
}

function buildSpeedPath(
  values: readonly number[],
  maxSlots: number,
  maxValue: number,
  width: number,
  topY: number,
  bottomY: number,
): { linePath: string; areaPath: string; endX: number; endY: number } {
  if (values.length === 0) {
    return { linePath: '', areaPath: '', endX: 0, endY: bottomY };
  }
  const spanY = Math.max(1, bottomY - topY);
  const stepX = maxSlots > 1 ? width / (maxSlots - 1) : width;

  const pts = values.map((v, i) => {
    const norm = clamp01(v / Math.max(1, maxValue));
    return {
      x: Number((i * stepX).toFixed(1)),
      y: Number((bottomY - norm * spanY).toFixed(1)),
    };
  });

  if (pts.length === 1) {
    const p = pts[0];
    return {
      linePath: `M 0 ${p.y} L ${Math.max(4, p.x)} ${p.y}`,
      areaPath: `M 0 ${bottomY} L 0 ${p.y} L ${Math.max(4, p.x)} ${p.y} L ${Math.max(4, p.x)} ${bottomY} Z`,
      endX: p.x,
      endY: p.y,
    };
  }

  let d = `M ${pts[0].x} ${pts[0].y}`;
  for (let i = 1; i < pts.length; i++) {
    const prev = pts[i - 1];
    const curr = pts[i];
    const midX = Number(((prev.x + curr.x) / 2).toFixed(1));
    d += ` C ${midX} ${prev.y}, ${midX} ${curr.y}, ${curr.x} ${curr.y}`;
  }

  const last = pts[pts.length - 1];
  const areaPath = `${d} L ${last.x} ${bottomY} L ${pts[0].x} ${bottomY} Z`;
  return { linePath: d, areaPath, endX: last.x, endY: last.y };
}

/**
 * Dual-lane Internet Speed card matching Tear's TemperatureCard craft.
 */
function SpeedMonitorCard({ snapshot }: { snapshot: NetworkTestSnapshot }) {
  const uid = useId().replace(/:/g, '');
  const chartW = 200;
  const chartH = 44;

  const downMax = Math.max(500, ...snapshot.downloadTrace, 950);
  const upMax = Math.max(250, ...snapshot.uploadTrace, 520);

  const downGeo = useMemo(
    () =>
      buildSpeedPath(snapshot.downloadTrace, 28, downMax, chartW, 6, chartH - 3),
    [snapshot.downloadTrace, downMax],
  );

  const upGeo = useMemo(
    () =>
      buildSpeedPath(snapshot.uploadTrace, 28, upMax, chartW, 6, chartH - 3),
    [snapshot.uploadTrace, upMax],
  );

  const formatSpeed = (mbps: number) =>
    mbps > 0 ? mbps.toFixed(mbps >= 100 ? 0 : 1) : '0';

  return (
    <div
      data-testid="network-speed-card"
      className="tear-glass-v2 relative overflow-hidden rounded-[12px] p-[14px] flex flex-col justify-between min-h-[192px]"
    >
      <span className="text-[13.5px] font-medium tracking-[-0.015em] text-white/[0.88]">
        Internet Speed
      </span>

      <div className="relative z-10 flex flex-col gap-[10px] mt-[8px]">
        {/* Download lane */}
        <div className="flex flex-col gap-[5px]">
          <div className="flex items-baseline justify-between gap-[6px]">
            <span className="inline-flex items-center gap-[5px] text-[12px] font-medium text-white/[0.58]">
              <ArrowDown
                aria-hidden="true"
                className="w-[12px] h-[12px] text-[#60A5FA]"
                strokeWidth={2.3}
              />
              <span>Download</span>
            </span>
            <span
              data-testid="network-download-value"
              className="text-[18px] font-semibold tracking-[-0.025em] text-white tabular-nums leading-none"
            >
              {formatSpeed(snapshot.downloadMbps)}
              <span className="ml-[3px] text-[12px] font-medium text-white/[0.44]">
                Mbps
              </span>
            </span>
          </div>

          <div className="relative h-[40px] w-full rounded-[6px] bg-white/[0.018] border border-white/[0.05] overflow-hidden">
            <svg
              viewBox={`0 0 ${chartW} ${chartH}`}
              preserveAspectRatio="none"
              aria-hidden="true"
              className="w-full h-full block"
            >
              <defs>
                <linearGradient id={`dl-grad-${uid}`} x1="0" y1="0" x2="0" y2="1">
                  <stop offset="0%" stopColor="#60A5FA" stopOpacity="0.24" />
                  <stop offset="100%" stopColor="#3B82F6" stopOpacity="0.01" />
                </linearGradient>
              </defs>
              <line
                x1="0"
                y1={chartH * 0.5}
                x2={chartW}
                y2={chartH * 0.5}
                stroke="rgba(255,255,255,0.045)"
                strokeDasharray="2 3"
                vectorEffect="non-scaling-stroke"
              />
              {downGeo.areaPath && (
                <path d={downGeo.areaPath} fill={`url(#dl-grad-${uid})`} />
              )}
              {downGeo.linePath ? (
                <path
                  d={downGeo.linePath}
                  fill="none"
                  stroke="#60A5FA"
                  strokeWidth="1.65"
                  strokeLinecap="round"
                  vectorEffect="non-scaling-stroke"
                />
              ) : (
                <line
                  x1="0"
                  y1={chartH - 3}
                  x2={chartW}
                  y2={chartH - 3}
                  stroke="rgba(96,165,250,0.22)"
                  strokeWidth="1"
                  strokeDasharray="2 4"
                  vectorEffect="non-scaling-stroke"
                />
              )}
            </svg>
            {snapshot.downloadTrace.length > 0 && (
              <span
                aria-hidden="true"
                style={{
                  left: `${(downGeo.endX / chartW) * 100}%`,
                  top: `${(downGeo.endY / chartH) * 100}%`,
                  boxShadow: '0 0 8px 2px rgba(96,165,250,0.68)',
                }}
                className="pointer-events-none absolute -translate-x-1/2 -translate-y-1/2 w-[4.5px] h-[4.5px] rounded-full bg-white"
              />
            )}
          </div>
        </div>

        {/* Upload lane */}
        <div className="flex flex-col gap-[5px]">
          <div className="flex items-baseline justify-between gap-[6px]">
            <span className="inline-flex items-center gap-[5px] text-[12px] font-medium text-white/[0.58]">
              <ArrowUp
                aria-hidden="true"
                className="w-[12px] h-[12px] text-[#9D8CF0]"
                strokeWidth={2.3}
              />
              <span>Upload</span>
            </span>
            <span
              data-testid="network-upload-value"
              className="text-[18px] font-semibold tracking-[-0.025em] text-white tabular-nums leading-none"
            >
              {formatSpeed(snapshot.uploadMbps)}
              <span className="ml-[3px] text-[12px] font-medium text-white/[0.44]">
                Mbps
              </span>
            </span>
          </div>

          <div className="relative h-[40px] w-full rounded-[6px] bg-white/[0.018] border border-white/[0.05] overflow-hidden">
            <svg
              viewBox={`0 0 ${chartW} ${chartH}`}
              preserveAspectRatio="none"
              aria-hidden="true"
              className="w-full h-full block"
            >
              <defs>
                <linearGradient id={`ul-grad-${uid}`} x1="0" y1="0" x2="0" y2="1">
                  <stop offset="0%" stopColor="#9D8CF0" stopOpacity="0.24" />
                  <stop offset="100%" stopColor="#7C68E2" stopOpacity="0.01" />
                </linearGradient>
              </defs>
              <line
                x1="0"
                y1={chartH * 0.5}
                x2={chartW}
                y2={chartH * 0.5}
                stroke="rgba(255,255,255,0.045)"
                strokeDasharray="2 3"
                vectorEffect="non-scaling-stroke"
              />
              {upGeo.areaPath && (
                <path d={upGeo.areaPath} fill={`url(#ul-grad-${uid})`} />
              )}
              {upGeo.linePath ? (
                <path
                  d={upGeo.linePath}
                  fill="none"
                  stroke="#9D8CF0"
                  strokeWidth="1.65"
                  strokeLinecap="round"
                  vectorEffect="non-scaling-stroke"
                />
              ) : (
                <line
                  x1="0"
                  y1={chartH - 3}
                  x2={chartW}
                  y2={chartH - 3}
                  stroke="rgba(157,140,240,0.22)"
                  strokeWidth="1"
                  strokeDasharray="2 4"
                  vectorEffect="non-scaling-stroke"
                />
              )}
            </svg>
            {snapshot.uploadTrace.length > 0 && (
              <span
                aria-hidden="true"
                style={{
                  left: `${(upGeo.endX / chartW) * 100}%`,
                  top: `${(upGeo.endY / chartH) * 100}%`,
                  boxShadow: '0 0 8px 2px rgba(157,140,240,0.68)',
                }}
                className="pointer-events-none absolute -translate-x-1/2 -translate-y-1/2 w-[4.5px] h-[4.5px] rounded-full bg-white"
              />
            )}
          </div>
        </div>
      </div>
    </div>
  );
}

/**
 * Crisp ordered pixel-dither fill matching Tear's BufferbloatSpectrumBar and FeaturedDitherField.
 */
function LatencyDitherBar({
  rgb,
  phaseOffset,
  active,
  hasVal,
}: {
  rgb: readonly [number, number, number];
  phaseOffset: number;
  active: boolean;
  hasVal: boolean;
}) {
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const activeRef = useRef(active);
  const hasValRef = useRef(hasVal);
  activeRef.current = active;
  hasValRef.current = hasVal;

  const [rBase, gBase, bBase] = rgb;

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
    let mazeCache = new Float32Array(0);

    const resize = () => {
      const parent = canvas.parentElement;
      if (!parent) return;
      width = Math.max(1, Math.round(parent.clientWidth));
      height = Math.max(1, Math.round(parent.clientHeight));
      canvas.width = width;
      canvas.height = height;
      cols = Math.ceil(width / SPECTRUM_PITCH);
      rows = Math.ceil(height / SPECTRUM_PITCH);
      mazeCache = new Float32Array(cols * rows);
      for (let r = 0; r < rows; r++) {
        for (let c = 0; c < cols; c++) {
          mazeCache[r * cols + c] = mazeCell(c, r);
        }
      }
    };

    const draw = (timeSec: number) => {
      ctx.clearRect(0, 0, width, height);
      if (!hasValRef.current) return;

      const speed = activeRef.current ? 1.8 : 0.72;

      for (let r = 0; r < rows; r++) {
        // ny = 0 at top of bar (densest), 1 at bottom (dissolves cleanly into dither)
        const ny = (r + 0.5) / Math.max(1, rows);
        const topWeight = 1 - ny;

        for (let c = 0; c < cols; c++) {
          const nx = (c + 0.5) / Math.max(1, cols);
          const place = mazeCache[r * cols + c];

          const wave =
            0.84 +
            0.16 *
              Math.sin(
                ny * 5.2 - timeSec * speed + nx * 3.4 + phaseOffset,
              );

          const density = clamp01((0.18 + Math.pow(topWeight, 0.78) * 0.80) * wave);
          const lit = Math.min(1, Math.floor(density * 7 + place) / 7);
          if (lit <= 0.08) continue;

          // Slightly brighter near the top crest, deeper toward the base
          const lift = topWeight * 0.24;
          const rr = Math.round(rBase + (255 - rBase) * lift);
          const gg = Math.round(gBase + (255 - gBase) * lift);
          const bb = Math.round(bBase + (255 - bBase) * lift);
          const alpha = lit * (0.28 + topWeight * 0.64);

          ctx.fillStyle = `rgba(${rr}, ${gg}, ${bb}, ${Math.min(0.92, alpha).toFixed(2)})`;
          ctx.fillRect(
            c * SPECTRUM_PITCH,
            r * SPECTRUM_PITCH,
            SPECTRUM_PITCH - 0.4,
            SPECTRUM_PITCH - 0.4,
          );
        }
      }
    };

    resize();
    const ro = new ResizeObserver(() => {
      resize();
      if (reducedMotion) draw(0.4);
    });
    if (canvas.parentElement) ro.observe(canvas.parentElement);

    if (reducedMotion) {
      draw(0.4);
      return () => ro.disconnect();
    }

    const start = performance.now();
    const loop = (now: number) => {
      draw((now - start) / 1000);
      animId = window.requestAnimationFrame(loop);
    };
    animId = window.requestAnimationFrame(loop);

    return () => {
      ro.disconnect();
      window.cancelAnimationFrame(animId);
    };
  }, [rBase, gBase, bBase, phaseOffset]);

  return (
    <canvas
      ref={canvasRef}
      aria-hidden="true"
      className="w-full h-full block [image-rendering:pixelated]"
    />
  );
}

/**
 * Latency telemetry card with wider dark recessed bars filled with Tear's ordered pixel dither.
 */
function LatencyBarsCard({ snapshot }: { snapshot: NetworkTestSnapshot }) {
  const maxBarMs = Math.max(
    45,
    snapshot.unloadedMs,
    snapshot.downloadActiveDeltaMs,
    snapshot.uploadActiveDeltaMs,
  );

  const columns = [
    {
      id: 'unloaded',
      label: 'Unloaded',
      valueText: `${Math.round(snapshot.unloadedMs)}`,
      prefix: '',
      ms: snapshot.unloadedMs,
      rgb: [245, 184, 103] as const,
      tintTop: 'rgba(245, 184, 103, 0.24)',
      tintBottom: 'rgba(245, 184, 103, 0.04)',
      capColor: 'rgba(252, 211, 148, 0.85)',
      phaseOffset: 0.2,
      active: snapshot.phase === 'unloaded',
    },
    {
      id: 'download',
      label: 'Download',
      valueText: `${Math.round(snapshot.downloadActiveDeltaMs)}`,
      prefix: '+',
      ms: snapshot.downloadActiveDeltaMs,
      rgb: [94, 194, 166] as const,
      tintTop: 'rgba(94, 194, 166, 0.24)',
      tintBottom: 'rgba(94, 194, 166, 0.04)',
      capColor: 'rgba(138, 228, 202, 0.85)',
      phaseOffset: 1.9,
      active: snapshot.phase === 'download',
    },
    {
      id: 'upload',
      label: 'Upload',
      valueText: `${Math.round(snapshot.uploadActiveDeltaMs)}`,
      prefix: '+',
      ms: snapshot.uploadActiveDeltaMs,
      rgb: [157, 140, 240] as const,
      tintTop: 'rgba(157, 140, 240, 0.26)',
      tintBottom: 'rgba(157, 140, 240, 0.05)',
      capColor: 'rgba(196, 184, 255, 0.86)',
      phaseOffset: 3.7,
      active: snapshot.phase === 'upload',
    },
  ] as const;

  return (
    <div
      data-testid="network-latency-card"
      className="tear-glass-v2 relative overflow-hidden rounded-[12px] p-[14px] flex flex-col justify-between min-h-[192px]"
    >
      <span className="text-[13.5px] font-medium tracking-[-0.015em] text-white/[0.88]">
        Latency
      </span>

      {/* Wider minimal bars filled with Tear's ordered pixel dither */}
      <div className="relative mt-[10px] flex-1 flex flex-col justify-end">
        <div className="relative z-10 grid grid-cols-3 gap-[8px] items-end h-full">
          {columns.map((col) => {
            const hasVal = col.ms > 0;
            const pct = hasVal
              ? Math.min(100, Math.max(16, (col.ms / maxBarMs) * 100))
              : 8;
            return (
              <div key={col.id} className="flex flex-col items-center gap-[9px]">
                <div className="w-full max-w-[38px] h-[78px] rounded-[7px] bg-white/[0.03] border border-white/[0.055] p-[2px] flex items-end overflow-hidden">
                  <div
                    style={{
                      height: `${pct}%`,
                      background: hasVal
                        ? `linear-gradient(180deg, ${col.tintTop} 0%, ${col.tintBottom} 100%)`
                        : 'rgba(255, 255, 255, 0.06)',
                      transition:
                        'height 360ms cubic-bezier(0.22, 1, 0.36, 1), background 220ms ease',
                    }}
                    className="relative w-full rounded-[5px] overflow-hidden"
                  >
                    {hasVal && (
                      <span
                        aria-hidden="true"
                        style={{ backgroundColor: col.capColor }}
                        className="pointer-events-none absolute inset-x-0 top-0 z-10 h-[1.5px]"
                      />
                    )}
                    <LatencyDitherBar
                      rgb={col.rgb}
                      phaseOffset={col.phaseOffset}
                      active={col.active}
                      hasVal={hasVal}
                    />
                  </div>
                </div>

                <div className="flex flex-col items-center gap-[4px] whitespace-nowrap">
                  <span className="text-[18px] font-semibold tracking-[-0.025em] text-white tabular-nums leading-none">
                    {col.prefix}
                    {col.valueText}
                    <span className="ml-[2px] text-[11.5px] font-medium text-white/[0.44]">
                      ms
                    </span>
                  </span>
                  <span
                    className={`text-[11.5px] leading-none transition-colors ${
                      col.active ? 'text-white/[0.88]' : 'text-white/[0.46]'
                    }`}
                  >
                    {col.label}
                  </span>
                </div>
              </div>
            );
          })}
        </div>
      </div>
    </div>
  );
}

/**
 * Single latency swarm + IQR whisker lane inside the Latency Distribution card.
 */
function DistributionLane({
  label,
  direction,
  samples,
  stats,
  scaleMaxMs,
  color,
  isActive,
}: {
  label: string;
  direction?: 'down' | 'up';
  samples: readonly number[];
  stats: LatencyStats | null;
  scaleMaxMs: number;
  color: string;
  isActive: boolean;
}) {
  const viewW = 280;
  const viewH = 28;
  const xFor = (ms: number) =>
    Math.min(
      viewW - 4,
      Math.max(4, (ms / Math.max(1, scaleMaxMs)) * (viewW - 8) + 4),
    );

  return (
    <div className="py-[12px] flex flex-col gap-[7px]">
      <div className="flex items-center justify-between gap-[8px]">
        <span className="inline-flex items-center gap-[6px] text-[12.5px] font-medium text-white/[0.84]">
          {direction === 'down' && (
            <ArrowDown
              aria-hidden="true"
              className="w-[12px] h-[12px] text-[#5EC2A6]"
              strokeWidth={2.3}
            />
          )}
          {direction === 'up' && (
            <ArrowUp
              aria-hidden="true"
              className="w-[12px] h-[12px] text-[#9D8CF0]"
              strokeWidth={2.3}
            />
          )}
          <span>{label}</span>
        </span>

        <span className="text-[17px] font-semibold tracking-[-0.025em] leading-none tabular-nums">
          {stats ? (
            <span className="text-white">
              {stats.median.toFixed(1)}
              <span className="ml-[2.5px] text-[11.5px] font-medium text-white/[0.44]">
                ms
              </span>
            </span>
          ) : (
            <span className="text-[15px] font-medium text-white/[0.30]">
              {isActive ? '…' : '—'}
            </span>
          )}
        </span>
      </div>

      <div className="relative h-[28px] w-full">
        <svg
          viewBox={`0 0 ${viewW} ${viewH}`}
          preserveAspectRatio="none"
          aria-hidden="true"
          className="w-full h-full block overflow-visible"
        >
          <line
            x1="0"
            y1={viewH / 2}
            x2={viewW}
            y2={viewH / 2}
            stroke="rgba(255,255,255,0.065)"
            strokeWidth="1"
            vectorEffect="non-scaling-stroke"
          />

          {stats && (
            <>
              <line
                x1={xFor(stats.min)}
                y1={viewH / 2}
                x2={xFor(stats.max)}
                y2={viewH / 2}
                stroke={color}
                strokeOpacity="0.38"
                strokeWidth="1.4"
                vectorEffect="non-scaling-stroke"
              />

              <rect
                x={xFor(stats.p25)}
                y={6}
                width={Math.max(4, xFor(stats.p75) - xFor(stats.p25))}
                height={viewH - 12}
                rx="3.5"
                fill={color}
                fillOpacity="0.22"
              />
            </>
          )}

          {samples.map((ms, idx) => {
            const cx = xFor(ms);
            const jitter = (hash2(idx + 3.1, ms * 0.7) - 0.5) * 13;
            const cy = viewH / 2 + jitter;
            return (
              <circle
                key={`${idx}-${ms}`}
                cx={cx}
                cy={cy}
                r="2.15"
                fill={color}
                fillOpacity="0.78"
              />
            );
          })}

          {stats && (
            <line
              x1={xFor(stats.median)}
              y1={3.5}
              x2={xFor(stats.median)}
              y2={viewH - 3.5}
              stroke="#FFFFFF"
              strokeWidth="1.75"
              strokeLinecap="round"
            />
          )}
        </svg>
      </div>
    </div>
  );
}

export function NetworkingView() {
  const [snapshot, setSnapshot] = useState<NetworkTestSnapshot>(
    INITIAL_NETWORK_SNAPSHOT,
  );
  const [networkOptimized, setNetworkOptimized] = useState(false);
  const [optimizeStatus, setOptimizeStatus] = useState<MorphStatus>('idle');
  const [dnsPresetId, setDnsPresetId] = useState<DnsPresetId>('cloudflare');
  const [dnsMenuOpen, setDnsMenuOpen] = useState(false);
  const [showDistDetails, setShowDistDetails] = useState(false);

  const dnsMenuRef = useRef<HTMLDivElement>(null);
  const rafRef = useRef<number>(0);
  const runCounterRef = useRef<number>(0);
  const runningRef = useRef<boolean>(false);

  useEffect(() => {
    if (!dnsMenuOpen) return;
    const handlePointerDown = (event: MouseEvent) => {
      if (
        dnsMenuRef.current &&
        !dnsMenuRef.current.contains(event.target as Node)
      ) {
        setDnsMenuOpen(false);
      }
    };
    const handleKeyDown = (event: KeyboardEvent) => {
      if (event.key === 'Escape') setDnsMenuOpen(false);
    };
    window.addEventListener('mousedown', handlePointerDown);
    window.addEventListener('keydown', handleKeyDown);
    return () => {
      window.removeEventListener('mousedown', handlePointerDown);
      window.removeEventListener('keydown', handleKeyDown);
    };
  }, [dnsMenuOpen]);

  const isRunning =
    snapshot.phase === 'unloaded' ||
    snapshot.phase === 'download' ||
    snapshot.phase === 'upload';

  const activeDns = useMemo(
    () => DNS_PRESETS.find((d) => d.id === dnsPresetId) ?? DNS_PRESETS[1],
    [dnsPresetId],
  );

  const stopTest = useCallback(() => {
    if (rafRef.current) {
      window.cancelAnimationFrame(rafRef.current);
      rafRef.current = 0;
    }
    runningRef.current = false;
  }, []);

  useEffect(() => {
    return () => stopTest();
  }, [stopTest]);

  const startTest = useCallback(
    (overrideOptimized?: boolean) => {
      stopTest();
      const useOptimized = overrideOptimized ?? networkOptimized;
      runCounterRef.current += 1;
      const profile = buildTestRunProfile(
        useOptimized,
        activeDns,
        runCounterRef.current,
      );

      const reducedMotion = window.matchMedia(
        '(prefers-reduced-motion: reduce)',
      ).matches;

      const finishSnapshot = (): NetworkTestSnapshot => {
        const uStats = computeLatencyStats(profile.unloadedSamples);
        const dStats = computeLatencyStats(profile.downloadSamples);
        const ulStats = computeLatencyStats(profile.uploadSamples);
        const unloadedMs = uStats?.median ?? 12;
        const downDelta = Math.max(0, (dStats?.median ?? unloadedMs) - unloadedMs);
        const upDelta = Math.max(0, (ulStats?.median ?? unloadedMs) - unloadedMs);
        const worstDelta = Math.max(downDelta, upDelta);
        const share = clamp01(0.24 + (worstDelta / 85) * 0.54);

        return {
          phase: 'complete',
          progress: 1,
          grade: gradeFromDelta(worstDelta),
          downloadMbps: profile.finalDownloadMbps,
          uploadMbps: profile.finalUploadMbps,
          downloadTrace: profile.downloadTrace,
          uploadTrace: profile.uploadTrace,
          unloadedSamples: profile.unloadedSamples,
          downloadSamples: profile.downloadSamples,
          uploadSamples: profile.uploadSamples,
          unloadedMs,
          downloadActiveDeltaMs: downDelta,
          uploadActiveDeltaMs: upDelta,
          latencyShare: share,
          testedWithOptimized: useOptimized,
          testedAt: Date.now(),
        };
      };

      if (reducedMotion) {
        setSnapshot(finishSnapshot());
        return;
      }

      runningRef.current = true;
      const startTime = performance.now();
      let lastCommit = 0;

      const tick = (now: number) => {
        if (!runningRef.current) return;
        const elapsed = now - startTime;
        const p = Math.min(1, elapsed / TEST_DURATION_MS);

        if (p >= 1) {
          runningRef.current = false;
          rafRef.current = 0;
          setSnapshot(finishSnapshot());
          return;
        }

        if (now - lastCommit >= 32) {
          lastCommit = now;
          let phase: TestPhase = 'unloaded';
          let unloadedCount = 0;
          let downCount = 0;
          let downTraceCount = 0;
          let upCount = 0;
          let upTraceCount = 0;

          if (p < PHASE_UNLOADED_END) {
            phase = 'unloaded';
            const sub = p / PHASE_UNLOADED_END;
            unloadedCount = Math.max(
              1,
              Math.floor(sub * profile.unloadedSamples.length),
            );
          } else if (p < PHASE_DOWNLOAD_END) {
            phase = 'download';
            unloadedCount = profile.unloadedSamples.length;
            const sub =
              (p - PHASE_UNLOADED_END) /
              (PHASE_DOWNLOAD_END - PHASE_UNLOADED_END);
            downCount = Math.max(
              1,
              Math.floor(sub * profile.downloadSamples.length),
            );
            downTraceCount = Math.max(
              1,
              Math.floor(sub * profile.downloadTrace.length),
            );
          } else {
            phase = 'upload';
            unloadedCount = profile.unloadedSamples.length;
            downCount = profile.downloadSamples.length;
            downTraceCount = profile.downloadTrace.length;
            const sub = (p - PHASE_DOWNLOAD_END) / (1 - PHASE_DOWNLOAD_END);
            upCount = Math.max(
              1,
              Math.floor(sub * profile.uploadSamples.length),
            );
            upTraceCount = Math.max(
              1,
              Math.floor(sub * profile.uploadTrace.length),
            );
          }

          const curUnloaded = profile.unloadedSamples.slice(0, unloadedCount);
          const curDownSamples = profile.downloadSamples.slice(0, downCount);
          const curUpSamples = profile.uploadSamples.slice(0, upCount);
          const curDownTrace = profile.downloadTrace.slice(0, downTraceCount);
          const curUpTrace = profile.uploadTrace.slice(0, upTraceCount);

          const uStats = computeLatencyStats(curUnloaded);
          const dStats = computeLatencyStats(curDownSamples);
          const ulStats = computeLatencyStats(curUpSamples);

          const unloadedMs = uStats?.median ?? 0;
          const downDelta =
            dStats && uStats ? Math.max(0, dStats.median - uStats.median) : 0;
          const upDelta =
            ulStats && uStats ? Math.max(0, ulStats.median - uStats.median) : 0;
          const worstDelta = Math.max(downDelta, upDelta);

          const liveShare =
            phase === 'unloaded'
              ? 0.36
              : clamp01(0.24 + (worstDelta / 85) * 0.54);

          setSnapshot({
            phase,
            progress: p,
            grade: phase === 'unloaded' ? null : gradeFromDelta(worstDelta),
            downloadMbps:
              curDownTrace.length > 0
                ? curDownTrace[curDownTrace.length - 1]
                : 0,
            uploadMbps:
              curUpTrace.length > 0 ? curUpTrace[curUpTrace.length - 1] : 0,
            downloadTrace: curDownTrace,
            uploadTrace: curUpTrace,
            unloadedSamples: curUnloaded,
            downloadSamples: curDownSamples,
            uploadSamples: curUpSamples,
            unloadedMs,
            downloadActiveDeltaMs: downDelta,
            uploadActiveDeltaMs: upDelta,
            latencyShare: liveShare,
            testedWithOptimized: useOptimized,
            testedAt: null,
          });
        }

        rafRef.current = window.requestAnimationFrame(tick);
      };

      rafRef.current = window.requestAnimationFrame(tick);
    },
    [activeDns, networkOptimized, stopTest],
  );

  const handleToggleRunTest = () => {
    if (isRunning) {
      stopTest();
      setSnapshot(INITIAL_NETWORK_SNAPSHOT);
      return;
    }
    startTest();
  };

  const handleOptimizeNetwork = () => {
    if (optimizeStatus !== 'idle') return;
    setOptimizeStatus('loading');
    window.setTimeout(() => {
      setNetworkOptimized(true);
      setOptimizeStatus('success');
      setDnsPresetId('cloudflare');
    }, 560);
  };

  const handleResetNetwork = async () => {
    stopTest();
    await new Promise((resolve) => window.setTimeout(resolve, 480));
    setNetworkOptimized(false);
    setOptimizeStatus('idle');
    setDnsPresetId('auto');
    setSnapshot(INITIAL_NETWORK_SNAPSHOT);
  };

  const unloadedStats = useMemo(
    () => computeLatencyStats(snapshot.unloadedSamples),
    [snapshot.unloadedSamples],
  );
  const downloadStats = useMemo(
    () => computeLatencyStats(snapshot.downloadSamples),
    [snapshot.downloadSamples],
  );
  const uploadStats = useMemo(
    () => computeLatencyStats(snapshot.uploadSamples),
    [snapshot.uploadSamples],
  );

  const activities = useMemo(
    () => evaluateConnectionActivities(snapshot),
    [snapshot],
  );

  const scaleMaxMs = useMemo(() => {
    const peak = Math.max(
      60,
      unloadedStats?.max ?? 0,
      downloadStats?.max ?? 0,
      uploadStats?.max ?? 0,
    );
    return Math.ceil(peak / 20) * 20;
  }, [unloadedStats, downloadStats, uploadStats]);

  const gradeColor = gradeAccentColor(snapshot.grade);

  return (
    <TearScrollArea
      testId="networking-view"
      topInset={4}
      bottomInset={10}
      className="px-[18px] pt-0 pb-[18px] flex flex-col gap-[11px]"
    >
      {/* Top 3-Card Telemetry Row — opens directly like HomeView */}
      <section
        aria-label="Bufferbloat summary"
        className="relative z-10 grid grid-cols-1 sm:grid-cols-3 gap-[11px] shrink-0"
      >
        {/* Card 1: Bufferbloat Grade */}
        <div
          data-testid="network-grade-card"
          style={{ ['--enter-delay' as string]: '0ms' }}
          className="tear-glass-v2 tear-enter relative overflow-hidden rounded-[12px] p-[14px] flex flex-col justify-between min-h-[192px]"
        >
          <div className="flex items-start justify-between gap-[8px]">
            <span className="text-[13.5px] font-medium tracking-[-0.015em] text-white/[0.88]">
              Bufferbloat Grade
            </span>
            <span
              data-testid="network-grade-value"
              style={{ color: gradeColor }}
              className="text-[28px] font-semibold tracking-[-0.03em] leading-none tabular-nums"
            >
              {snapshot.grade ?? '—'}
            </span>
          </div>

          <div className="my-auto py-[10px]">
            <BufferbloatSpectrumBar
              latencyShare={snapshot.latencyShare}
              isRunning={isRunning}
            />
          </div>

          <div className="flex items-center gap-[14px] text-[12px] text-white/[0.52]">
            <span className="inline-flex items-center gap-[6px]">
              <span
                aria-hidden="true"
                className="w-[3px] h-[10px] rounded-full bg-[#D946EF]/[0.82]"
              />
              <span>Latency</span>
            </span>
            <span className="inline-flex items-center gap-[6px]">
              <span
                aria-hidden="true"
                className="w-[3px] h-[10px] rounded-full bg-[#5EC2A6]/[0.82]"
              />
              <span>Load</span>
            </span>
          </div>
        </div>

        {/* Card 2: Internet Speed */}
        <div
          style={{ ['--enter-delay' as string]: '45ms' }}
          className="tear-enter min-w-0"
        >
          <SpeedMonitorCard snapshot={snapshot} />
        </div>

        {/* Card 3: Latency */}
        <div
          style={{ ['--enter-delay' as string]: '90ms' }}
          className="tear-enter min-w-0"
        >
          <LatencyBarsCard snapshot={snapshot} />
        </div>
      </section>

      {/* Middle 2-Card Deep Diagnostics Row */}
      <section
        aria-label="Connection diagnostics"
        className="relative z-10 grid grid-cols-1 sm:grid-cols-2 gap-[11px] flex-1 min-h-[258px]"
      >
        {/* Card 4: Your Connection */}
        <div
          data-testid="network-connection-card"
          style={{ ['--enter-delay' as string]: '130ms' }}
          className="tear-glass-v2 tear-enter rounded-[12px] overflow-hidden flex flex-col"
        >
          <div className="h-[44px] px-[14px] flex items-center justify-between gap-[8px] border-b border-white/[0.06] shrink-0">
            <span className="text-[13.5px] font-medium tracking-[-0.015em] text-white/[0.88]">
              Your Connection
            </span>
          </div>

          <div className="px-[14px] pt-[9px] pb-[7px] grid grid-cols-[1fr_52px_84px] items-center text-[11.5px] font-medium text-white/[0.42] border-b border-white/[0.045] shrink-0">
            <span>Activity</span>
            <span className="text-center">Ideal</span>
            <span className="text-right">Currently</span>
          </div>

          <div className="divide-y divide-white/[0.045] flex-1 flex flex-col justify-between">
            {activities.map((item) => (
              <div
                key={item.id}
                className="flex-1 min-h-[38px] px-[14px] grid grid-cols-[1fr_52px_84px] items-center text-[12.5px]"
              >
                <span className="text-white/[0.86] font-medium truncate pr-[6px]">
                  {item.label}
                </span>

                <span className="flex items-center justify-center text-white/[0.44]">
                  <Check
                    aria-label="Supported under ideal conditions"
                    className="w-[13.5px] h-[13.5px] text-white/[0.48]"
                    strokeWidth={2.2}
                  />
                </span>

                <span className="flex items-center justify-end gap-[5px] whitespace-nowrap">
                  {item.rating === 'pending' && (
                    <span className="text-white/[0.30]">
                      {isRunning ? '…' : '—'}
                    </span>
                  )}
                  {item.rating === 'pass' && (
                    <>
                      <Check
                        aria-hidden="true"
                        className="w-[13px] h-[13px] text-[#5EC2A6] shrink-0"
                        strokeWidth={2.4}
                      />
                      <span className="text-[12px] text-[#5EC2A6] font-medium">
                        {item.statusText}
                      </span>
                    </>
                  )}
                  {item.rating === 'warn' && (
                    <>
                      <AlertTriangle
                        aria-hidden="true"
                        className="w-[12.5px] h-[12.5px] text-[#F5B867] shrink-0"
                        strokeWidth={2.2}
                      />
                      <span className="text-[12px] text-[#F5B867] font-medium">
                        {item.statusText}
                      </span>
                    </>
                  )}
                  {item.rating === 'fail' && (
                    <>
                      <X
                        aria-hidden="true"
                        className="w-[13px] h-[13px] text-[#F87171] shrink-0"
                        strokeWidth={2.4}
                      />
                      <span className="text-[12px] text-[#F87171] font-medium">
                        {item.statusText}
                      </span>
                    </>
                  )}
                </span>
              </div>
            ))}
          </div>
        </div>

        {/* Card 5: Latency Distribution */}
        <div
          data-testid="network-distribution-card"
          style={{ ['--enter-delay' as string]: '170ms' }}
          className="tear-glass-v2 tear-enter rounded-[12px] overflow-hidden flex flex-col justify-between"
        >
          <div className="h-[44px] px-[14px] flex items-center justify-between gap-[8px] border-b border-white/[0.06] shrink-0">
            <span className="text-[13.5px] font-medium tracking-[-0.015em] text-white/[0.88]">
              Latency Distribution
            </span>
            <button
              type="button"
              onClick={() => setShowDistDetails((v) => !v)}
              data-testid="network-dist-details-btn"
              className="text-[12px] font-medium text-white/[0.44] hover:text-white/[0.88] cursor-pointer transition-colors whitespace-nowrap"
            >
              {showDistDetails ? 'Plot' : 'Details'}
            </button>
          </div>

          {showDistDetails ? (
            <div className="flex-1 flex flex-col justify-between">
              <div className="px-[14px] pt-[9px] pb-[7px] grid grid-cols-[1.2fr_repeat(3,1fr)] text-[11.5px] font-medium text-white/[0.42] border-b border-white/[0.045]">
                <span>Phase</span>
                <span className="text-right">Min</span>
                <span className="text-right">Median</span>
                <span className="text-right">Max</span>
              </div>

              <div className="divide-y divide-white/[0.045] flex-1 flex flex-col justify-between">
                {[
                  { label: 'Unloaded', color: '#F5B867', stats: unloadedStats },
                  { label: 'Download', color: '#5EC2A6', stats: downloadStats },
                  { label: 'Upload', color: '#9D8CF0', stats: uploadStats },
                ].map((row) => (
                  <div
                    key={row.label}
                    className="flex-1 min-h-[50px] px-[14px] grid grid-cols-[1.2fr_repeat(3,1fr)] items-center text-[13.5px] tabular-nums"
                  >
                    <span className="font-medium text-white/[0.86] inline-flex items-center gap-[7px]">
                      <span
                        aria-hidden="true"
                        style={{ backgroundColor: row.color }}
                        className="w-[3px] h-[11px] rounded-full opacity-85"
                      />
                      <span>{row.label}</span>
                    </span>
                    <span className="text-right text-white/[0.56]">
                      {row.stats ? `${row.stats.min.toFixed(0)} ms` : '—'}
                    </span>
                    <span className="text-right text-white font-semibold">
                      {row.stats ? `${row.stats.median.toFixed(1)} ms` : '—'}
                    </span>
                    <span className="text-right text-white/[0.56]">
                      {row.stats ? `${row.stats.max.toFixed(0)} ms` : '—'}
                    </span>
                  </div>
                ))}
              </div>
            </div>
          ) : (
            <div className="px-[14px] py-[4px] flex-1 flex flex-col justify-evenly divide-y divide-white/[0.045]">
              <DistributionLane
                label="Unloaded"
                samples={snapshot.unloadedSamples}
                stats={unloadedStats}
                scaleMaxMs={scaleMaxMs}
                color="#F5B867"
                isActive={snapshot.phase === 'unloaded'}
              />
              <DistributionLane
                label="Download Active"
                direction="down"
                samples={snapshot.downloadSamples}
                stats={downloadStats}
                scaleMaxMs={scaleMaxMs}
                color="#5EC2A6"
                isActive={snapshot.phase === 'download'}
              />
              <DistributionLane
                label="Upload Active"
                direction="up"
                samples={snapshot.uploadSamples}
                stats={uploadStats}
                scaleMaxMs={scaleMaxMs}
                color="#9D8CF0"
                isActive={snapshot.phase === 'upload'}
              />
            </div>
          )}
        </div>
      </section>

      {/* Bottom Unified Action & Frosted DNS Bar */}
      <section
        aria-label="Network controls"
        style={{ ['--enter-delay' as string]: '210ms' }}
        className="tear-glass-v2 tear-enter relative z-20 rounded-[12px] px-[12px] py-[10px] flex flex-wrap items-center justify-between gap-[8px] shrink-0"
      >
        <div className="flex items-center gap-[7px] shrink-0">
          <MorphStatusButton
            data-testid="network-run-test-btn"
            ambient={isRunning ? 'teal' : undefined}
            onClick={handleToggleRunTest}
            idleIcon={
              isRunning ? (
                <Square
                  aria-hidden="true"
                  className="w-[10px] h-[10px] fill-current shrink-0"
                />
              ) : (
                <Play
                  aria-hidden="true"
                  className="w-[10.5px] h-[10.5px] fill-current shrink-0"
                />
              )
            }
            className={`!h-[31px] !px-[11px] !rounded-[8px] !text-[12px] tabular-nums ${
              isRunning
                ? '!border-white/[0.18] !shadow-[inset_0_1px_0.5px_rgba(255,255,255,0.16),0_4px_14px_rgba(0,0,0,0.45)]'
                : '!shadow-[inset_0_1px_0.5px_rgba(255,255,255,0.14),0_4px_12px_rgba(0,0,0,0.40)]'
            }`}
          >
            {isRunning
              ? `Stop · ${Math.round(snapshot.progress * 100)}%`
              : snapshot.phase === 'complete'
                ? 'Run again'
                : 'Run test'}
          </MorphStatusButton>

          <MorphStatusButton
            data-testid="network-optimize-btn"
            status={optimizeStatus}
            label="Optimize Network"
            loadingLabel="Optimizing…"
            successLabel="Optimized"
            disabled={optimizeStatus === 'success'}
            idleIcon={
              <Zap
                aria-hidden="true"
                className="w-[12px] h-[12px] shrink-0 text-white/[0.82]"
                strokeWidth={2.15}
              />
            }
            successIcon={
              <Check
                aria-hidden="true"
                className="w-[12px] h-[12px] shrink-0 text-[#5EC2A6]"
                strokeWidth={2.45}
              />
            }
            onClick={handleOptimizeNetwork}
            className={`!h-[31px] !px-[11px] !rounded-[8px] !text-[12px] ${
              optimizeStatus === 'success'
                ? '!border-white/[0.11] !text-white/[0.76]'
                : '!shadow-[inset_0_1px_0.5px_rgba(255,255,255,0.14),0_4px_12px_rgba(0,0,0,0.40)]'
            }`}
          />

          <MorphStatusButton
            data-testid="network-reset-btn"
            label="Reset"
            loadingLabel="Resetting…"
            successLabel="Reset"
            resetAfter={1300}
            idleIcon={
              <RotateCcw
                aria-hidden="true"
                className="w-[11.5px] h-[11.5px] shrink-0 text-white/[0.66]"
                strokeWidth={2.15}
              />
            }
            onClick={handleResetNetwork}
            className="!h-[31px] !px-[10px] !rounded-[8px] !text-[12px] !text-white/[0.78] hover:!text-white"
          />
        </div>

        {/* Unified upward-expanding frosted-glass DNS selector */}
        <div ref={dnsMenuRef} className="relative h-[31px] w-[178px] shrink-0">
          <div
            className={`absolute inset-x-0 bottom-0 z-40 rounded-[8px] overflow-hidden bg-[#101010]/[0.70] backdrop-blur-[24px] backdrop-saturate-[160%] border transition-[border-color,box-shadow] duration-200 ${
              dnsMenuOpen
                ? 'border-white/[0.15] shadow-[0_-18px_44px_rgba(0,0,0,0.72)]'
                : 'border-white/[0.11] hover:border-white/[0.18]'
            }`}
          >
            <div
              role="listbox"
              aria-label="DNS resolver"
              data-testid="network-dns-menu"
              style={{
                gridTemplateRows: dnsMenuOpen ? '1fr' : '0fr',
                transition:
                  'grid-template-rows 200ms cubic-bezier(0.22, 1, 0.36, 1)',
              }}
              className="grid"
            >
              <div className="overflow-hidden">
                <div className="py-[4px] flex flex-col">
                  {DNS_PRESETS.map((preset) => {
                    const active = preset.id === dnsPresetId;
                    return (
                      <button
                        key={preset.id}
                        type="button"
                        role="option"
                        aria-selected={active}
                        tabIndex={dnsMenuOpen ? 0 : -1}
                        data-testid={`network-dns-${preset.id}`}
                        onClick={() => {
                          setDnsPresetId(preset.id);
                          setDnsMenuOpen(false);
                        }}
                        className={`w-full h-[32px] px-[10px] flex items-center justify-between gap-[8px] text-[12px] cursor-pointer transition-colors duration-100 ${
                          active
                            ? 'bg-white/[0.06] text-white font-medium'
                            : 'bg-transparent text-white/[0.62] hover:bg-white/[0.035] hover:text-white'
                        }`}
                      >
                        <span className="truncate">
                          {preset.id === 'auto' ? 'Automatic' : preset.provider}
                        </span>
                        <span className="inline-flex items-center gap-[6px] shrink-0">
                          <span className="text-[11px] text-white/[0.40] tabular-nums">
                            {preset.id === 'auto' ? 'ISP' : preset.primary}
                          </span>
                          {active && (
                            <Check
                              aria-hidden="true"
                              strokeWidth={2.5}
                              className="w-[11.5px] h-[11.5px] text-white shrink-0"
                            />
                          )}
                        </span>
                      </button>
                    );
                  })}
                </div>
                <div className="w-full h-px bg-white/[0.06]" />
              </div>
            </div>

            <button
              type="button"
              aria-haspopup="listbox"
              aria-expanded={dnsMenuOpen}
              aria-label="Select DNS resolver"
              data-testid="network-dns-trigger"
              onClick={() => setDnsMenuOpen((open) => !open)}
              className="w-full h-[29px] px-[10px] flex items-center justify-between gap-[7px] bg-gradient-to-b from-white/[0.06] to-white/[0.02] text-[12px] font-medium text-white/[0.88] hover:text-white cursor-pointer transition-colors"
            >
              <span className="inline-flex items-center gap-[6.5px] min-w-0">
                <Globe
                  aria-hidden="true"
                  strokeWidth={2.1}
                  className="w-[12px] h-[12px] text-white/[0.58] shrink-0"
                />
                <span className="truncate">
                  {activeDns.id === 'auto' ? 'Auto DNS' : activeDns.provider}
                </span>
                {activeDns.id !== 'auto' && (
                  <span className="text-[11px] font-normal text-white/[0.42] tabular-nums shrink-0">
                    {activeDns.primary}
                  </span>
                )}
              </span>
              <ChevronUp
                aria-hidden="true"
                strokeWidth={2.35}
                className={`w-[12px] h-[12px] text-white/[0.48] shrink-0 transition-transform duration-200 ${
                  dnsMenuOpen ? 'rotate-180' : ''
                }`}
              />
            </button>
          </div>
        </div>
      </section>
    </TearScrollArea>
  );
}
