import { useEffect, useId, useLayoutEffect, useMemo, useRef, useState } from 'react';
import {
  HISTORY_LENGTH,
  celsiusToFahrenheit,
  type TelemetrySnapshot,
  type TempUnit,
  type ThermalSensor,
} from '../telemetry';

export type TempFrameHandler = (
  progress: number,
  prev: TelemetrySnapshot,
  curr: TelemetrySnapshot,
  tick: number,
) => void;

interface TemperatureCardProps {
  prev: TelemetrySnapshot;
  curr: TelemetrySnapshot;
  tick: number;
  registerFrameHandler?: (handler: TempFrameHandler | null) => void;
}

type SensorKey = 'cpu-pkg' | 'gpu-core';

const VIEW_WIDTH = 640;
const VIEW_HEIGHT = 300;
const GRID_COLS = 12;
const GRID_ROWS = 6;
const GRID_STEP = VIEW_WIDTH / GRID_COLS;
const STEP_X = VIEW_WIDTH / (HISTORY_LENGTH - 2);

const CPU_STYLE = {
  id: 'cpu-pkg' as SensorKey,
  label: 'CPU',
  stroke: '#F6E6E0',
  fill: '#EFC6B8',
  labelClass: 'text-white/55',
};

const GPU_STYLE = {
  id: 'gpu-core' as SensorKey,
  label: 'GPU',
  stroke: '#F5EEDE',
  fill: '#EBDAB6',
  labelClass: 'text-white/55',
};

function easeInOutQuad(t: number): number {
  return t < 0.5 ? 2 * t * t : 1 - Math.pow(-2 * t + 2, 2) / 2;
}

function formatTempExact(celsius: number, unit: TempUnit): string {
  const val = unit === 'F' ? celsiusToFahrenheit(celsius) : celsius;
  return `${Math.round(val)}°${unit}`;
}

function getCpuGpu(sensors: readonly ThermalSensor[]): Record<SensorKey, ThermalSensor> {
  const cpu = sensors.find((s) => s.id === 'cpu-pkg') ?? sensors[0];
  const gpu = sensors.find((s) => s.id === 'gpu-core') ?? sensors[1] ?? cpu;
  return { 'cpu-pkg': cpu, 'gpu-core': gpu };
}

/**
 * Adds subtle sub-degree organic thermal micro-variation around rounded
 * telemetry snapshots so the curves stay alive instead of flat stair-steps.
 */
function microSample(baseCelsius: number, tick: number, seed: number): number {
  const wave =
    Math.sin(tick * 0.72 + seed) * 0.72 +
    Math.cos(tick * 1.41 + seed * 1.7) * 0.44 +
    Math.sin(tick * 2.13 + seed * 0.6) * 0.22;
  return baseCelsius + wave;
}

function seedHistories(sensors: readonly ThermalSensor[]): Record<SensorKey, number[]> {
  const map = getCpuGpu(sensors);
  const cpuOffsets = [
    -1.6, -0.7, -1.2, 0.3, 1.5, 0.9, -0.3, 0.6, 2.0, 1.1, -0.4, -1.0,
    -0.1, 1.2, 0.8, -0.6, -1.1, 0.4, 1.4, 0.5, -0.3, 0.9, 0.3, 0.0,
  ];
  const gpuOffsets = [
    -1.0, -0.3, 0.8, 0.1, 1.3, 1.8, 0.9, -0.4, -0.9, 0.0, 1.1, 1.4,
    0.5, -0.3, -0.7, 0.3, 1.2, 0.8, -0.1, -0.4, 0.6, 0.9, 0.2, 0.0,
  ];

  const make = (base: number, offsets: number[]) =>
    offsets.map((delta, i) => (i === HISTORY_LENGTH - 1 ? base : base + delta));

  return {
    'cpu-pkg': make(map['cpu-pkg'].celsius, cpuOffsets),
    'gpu-core': make(map['gpu-core'].celsius, gpuOffsets),
  };
}

function buildTempPolyline(
  history: readonly number[],
  totalWidth: number,
  topY: number,
  bottomY: number,
  areaBottomY: number,
  minC: number,
  maxC: number,
): { linePath: string; areaPath: string } {
  if (history.length === 0) return { linePath: '', areaPath: '' };
  const range = Math.max(1, maxC - minC);
  const stepX = history.length > 1 ? totalWidth / (history.length - 1) : 0;
  const spanY = Math.max(1, bottomY - topY);

  const pts = history.map((val, i) => {
    const norm = Math.max(0, Math.min(1, (val - minC) / range));
    const x = Math.round(i * stepX * 10) / 10;
    const y = Math.round((bottomY - norm * spanY) * 10) / 10;
    return { x, y };
  });

  if (pts.length === 1) {
    const p = pts[0];
    return {
      linePath: `M ${p.x} ${p.y} L ${totalWidth} ${p.y}`,
      areaPath: `M ${p.x} ${areaBottomY} L ${p.x} ${p.y} L ${totalWidth} ${p.y} L ${totalWidth} ${areaBottomY} Z`,
    };
  }

  const parts = [`M ${pts[0].x} ${pts[0].y}`];
  for (let i = 1; i < pts.length; i++) {
    parts.push(`L ${pts[i].x} ${pts[i].y}`);
  }
  const linePath = parts.join(' ');
  const last = pts[pts.length - 1];
  const areaPath = `${linePath} L ${last.x} ${areaBottomY} L ${pts[0].x} ${areaBottomY} Z`;
  return { linePath, areaPath };
}

function computeRange(values: readonly number[], padLow: number, padHigh: number, minSpan: number) {
  let lo = Infinity;
  let hi = -Infinity;
  for (const v of values) {
    if (v < lo) lo = v;
    if (v > hi) hi = v;
  }
  let minC = Math.floor(lo - padLow);
  let maxC = Math.ceil(hi + padHigh);
  const span = maxC - minC;
  if (span < minSpan) {
    const extra = (minSpan - span) / 2;
    minC -= extra;
    maxC += extra;
  }
  return { minC, maxC };
}

export function TemperatureCard({
  prev,
  curr,
  tick,
  registerFrameHandler,
}: TemperatureCardProps) {
  const uid = useId().replace(/:/g, '');
  const [unit, setUnit] = useState<TempUnit>('C');
  const [hoveredSensor, setHoveredSensor] = useState<SensorKey | null>(null);

  const historiesRef = useRef<Record<SensorKey, number[]>>(
    seedHistories(prev.sensors),
  );
  const lastTickRef = useRef<number>(tick);

  if (tick !== lastTickRef.current) {
    lastTickRef.current = tick;
    const currMap = getCpuGpu(curr.sensors);
    historiesRef.current = {
      'cpu-pkg': [
        ...historiesRef.current['cpu-pkg'].slice(-(HISTORY_LENGTH - 1)),
        microSample(currMap['cpu-pkg'].celsius, tick, 0.8),
      ],
      'gpu-core': [
        ...historiesRef.current['gpu-core'].slice(-(HISTORY_LENGTH - 1)),
        microSample(currMap['gpu-core'].celsius, tick, 2.9),
      ],
    };
  }

  const gridRef = useRef<SVGGElement>(null);
  const cpuTraceRef = useRef<SVGGElement>(null);
  const gpuTraceRef = useRef<SVGGElement>(null);
  const cpuValueRef = useRef<HTMLSpanElement>(null);
  const gpuValueRef = useRef<HTMLSpanElement>(null);

  const unitRef = useRef(unit);
  unitRef.current = unit;

  const updateReadouts = (
    progress: number,
    snapPrev: TelemetrySnapshot,
    snapCurr: TelemetrySnapshot,
    activeTick: number,
  ) => {
    const traceShift = -progress * STEP_X;
    const gridShift = -(((activeTick + progress) * STEP_X) % GRID_STEP);
    const traceTransform = `translate(${traceShift.toFixed(3)} 0)`;
    const gridTransform = `translate(${gridShift.toFixed(3)} 0)`;

    if (gridRef.current) gridRef.current.setAttribute('transform', gridTransform);
    if (cpuTraceRef.current) cpuTraceRef.current.setAttribute('transform', traceTransform);
    if (gpuTraceRef.current) gpuTraceRef.current.setAttribute('transform', traceTransform);

    const eased = easeInOutQuad(progress);
    const activeUnit = unitRef.current;
    const prevMap = getCpuGpu(snapPrev.sensors);
    const currMap = getCpuGpu(snapCurr.sensors);

    const cpuText = formatTempExact(
      prevMap['cpu-pkg'].celsius +
        (currMap['cpu-pkg'].celsius - prevMap['cpu-pkg'].celsius) * eased,
      activeUnit,
    );
    const gpuText = formatTempExact(
      prevMap['gpu-core'].celsius +
        (currMap['gpu-core'].celsius - prevMap['gpu-core'].celsius) * eased,
      activeUnit,
    );

    if (cpuValueRef.current && cpuValueRef.current.textContent !== cpuText) {
      cpuValueRef.current.textContent = cpuText;
    }
    if (gpuValueRef.current && gpuValueRef.current.textContent !== gpuText) {
      gpuValueRef.current.textContent = gpuText;
    }
  };

  useLayoutEffect(() => {
    updateReadouts(0, prev, curr, tick);
  }, [prev, curr, tick, unit]);

  useEffect(() => {
    if (!registerFrameHandler) return;
    registerFrameHandler(updateReadouts);
    return () => registerFrameHandler(null);
  }, [registerFrameHandler]);

  const totalWidth =
    HISTORY_LENGTH > 1 ? STEP_X * (HISTORY_LENGTH - 1) : VIEW_WIDTH;

  const { cpuPaths, gpuPaths } = useMemo(() => {
    const cpuHist = historiesRef.current['cpu-pkg'];
    const gpuHist = historiesRef.current['gpu-core'];
    const cpuRange = computeRange(cpuHist, 2.8, 2.8, 8);
    const gpuRange = computeRange(gpuHist, 2.8, 2.8, 8);

    // Upper CPU band fades softly down past midpoint; lower GPU band runs cleanly to bottom
    return {
      cpuPaths: buildTempPolyline(
        cpuHist,
        totalWidth,
        68,
        134,
        182,
        cpuRange.minC,
        cpuRange.maxC,
      ),
      gpuPaths: buildTempPolyline(
        gpuHist,
        totalWidth,
        196,
        270,
        VIEW_HEIGHT,
        gpuRange.minC,
        gpuRange.maxC,
      ),
    };
  }, [curr.sensors, tick, totalWidth]);

  const prevMap = getCpuGpu(prev.sensors);
  const cpuDimmed = hoveredSensor === 'gpu-core';
  const gpuDimmed = hoveredSensor === 'cpu-pkg';

  return (
    <div
      data-testid="temperature-monitor"
      onMouseLeave={() => setHoveredSensor(null)}
      className="tear-glass-v2 relative isolate overflow-hidden rounded-[12px] w-full flex-1 min-h-[210px]"
    >
      {/* Seamless single continuous scrolling grid fading smoothly upward */}
      <div className="tear-graph-fade pointer-events-none absolute inset-0 z-0">
        <svg
          viewBox={`0 0 ${VIEW_WIDTH} ${VIEW_HEIGHT}`}
          preserveAspectRatio="none"
          aria-hidden="true"
          className="w-full h-full block"
        >
          <defs>
            {/* Whisper-soft warm frosted tint bridge between upper coral-white and lower amber-white */}
            <linearGradient id={`temp-ambient-${uid}`} x1="0" y1="0.18" x2="0" y2="0.88">
              <stop offset="0%" stopColor={CPU_STYLE.fill} stopOpacity="0.025" />
              <stop offset="50%" stopColor="#EDE0C8" stopOpacity="0.015" />
              <stop offset="100%" stopColor={GPU_STYLE.fill} stopOpacity="0.025" />
            </linearGradient>
          </defs>

          <rect x="0" y="0" width={VIEW_WIDTH} height={VIEW_HEIGHT} fill={`url(#temp-ambient-${uid})`} />

          {/* Unbroken scrolling vertical grid lines */}
          <g ref={gridRef}>
            {Array.from({ length: GRID_COLS + 3 }, (_, i) => {
              const x = (i - 1) * GRID_STEP;
              return (
                <line
                  key={`v-${i}`}
                  x1={x}
                  y1="0"
                  x2={x}
                  y2={VIEW_HEIGHT}
                  stroke="rgba(255,255,255,0.075)"
                  strokeWidth="1"
                  vectorEffect="non-scaling-stroke"
                />
              );
            })}
          </g>

          {/* Subtle continuous horizontal grid lines */}
          {Array.from({ length: GRID_ROWS - 1 }, (_, i) => {
            const y = ((i + 1) / GRID_ROWS) * VIEW_HEIGHT;
            return (
              <line
                key={`h-${i}`}
                x1="0"
                y1={y}
                x2={VIEW_WIDTH}
                y2={y}
                stroke="rgba(255,255,255,0.07)"
                strokeWidth="1"
                vectorEffect="non-scaling-stroke"
              />
            );
          })}
        </svg>
      </div>

      {/* Stacked thermal traces with lighter mask so upper CPU coral line matches lower GPU amber crispness */}
      <div className="tear-temp-trace-fade pointer-events-none absolute inset-0 z-[1]">
        <svg
          viewBox={`0 0 ${VIEW_WIDTH} ${VIEW_HEIGHT}`}
          preserveAspectRatio="none"
          role="img"
          aria-label="Live CPU and GPU temperatures"
          className="w-full h-full block"
        >
          <defs>
            {/* Subtle coral-tinted white upper area fill dissolving invisibly into the center */}
            <linearGradient id={`temp-cpu-fill-${uid}`} x1="0" y1="0" x2="0" y2="1">
              <stop offset="0%" stopColor={CPU_STYLE.fill} stopOpacity="0.13" />
              <stop offset="56%" stopColor={CPU_STYLE.fill} stopOpacity="0.045" />
              <stop offset="100%" stopColor={CPU_STYLE.fill} stopOpacity="0" />
            </linearGradient>

            {/* Subtle amber-tinted white lower area fill fading softly toward the bottom edge */}
            <linearGradient id={`temp-gpu-fill-${uid}`} x1="0" y1="0" x2="0" y2="1">
              <stop offset="0%" stopColor={GPU_STYLE.fill} stopOpacity="0.13" />
              <stop offset="68%" stopColor={GPU_STYLE.fill} stopOpacity="0.05" />
              <stop offset="100%" stopColor={GPU_STYLE.fill} stopOpacity="0.01" />
            </linearGradient>
          </defs>

          {/* Upper CPU trace */}
          <g
            ref={cpuTraceRef}
            style={{
              opacity: cpuDimmed ? 0.42 : 1,
              transition: 'opacity 240ms ease',
            }}
          >
            <path d={cpuPaths.areaPath} fill={`url(#temp-cpu-fill-${uid})`} />
            <path
              d={cpuPaths.linePath}
              fill="none"
              stroke={CPU_STYLE.stroke}
              strokeWidth={hoveredSensor === 'cpu-pkg' ? '1.65' : '1.35'}
              strokeLinejoin="miter"
              vectorEffect="non-scaling-stroke"
            />
          </g>

          {/* Lower GPU trace */}
          <g
            ref={gpuTraceRef}
            style={{
              opacity: gpuDimmed ? 0.42 : 1,
              transition: 'opacity 240ms ease',
            }}
          >
            <path d={gpuPaths.areaPath} fill={`url(#temp-gpu-fill-${uid})`} />
            <path
              d={gpuPaths.linePath}
              fill="none"
              stroke={GPU_STYLE.stroke}
              strokeWidth={hoveredSensor === 'gpu-core' ? '1.65' : '1.35'}
              strokeLinejoin="miter"
              vectorEffect="non-scaling-stroke"
            />
          </g>
        </svg>
      </div>

      {/* Top white glow disabled
      <div
        aria-hidden="true"
        className="pointer-events-none absolute inset-x-[18%] top-0 z-10 h-px bg-gradient-to-r from-transparent via-white/[0.14] to-transparent"
      />
      */}

      {/* Seamless hover zones: upper half focuses CPU, lower half focuses GPU */}
      <div
        data-testid="temp-lane-cpu"
        onMouseEnter={() => setHoveredSensor('cpu-pkg')}
        className="absolute inset-x-0 top-0 h-1/2 z-10 flex items-start justify-between gap-[12px] px-[14px] pt-[13px]"
      >
        <div className="flex items-baseline gap-[7px] whitespace-nowrap">
          <span
            ref={cpuValueRef}
            data-testid="temp-value-cpu"
            className="text-[21px] font-semibold tracking-[-0.02em] leading-none text-white tabular-nums"
          >
            {formatTempExact(prevMap['cpu-pkg'].celsius, unit)}
          </span>
          <span
            className={`text-[11.5px] font-medium leading-none tracking-[0.02em] ${CPU_STYLE.labelClass}`}
          >
            CPU
          </span>
        </div>

        <div
          role="group"
          aria-label="Temperature unit"
          onMouseEnter={() => setHoveredSensor(null)}
          className="flex items-center gap-[8px] shrink-0"
        >
          {(['C', 'F'] as const).map((u) => {
            const active = unit === u;
            return (
              <button
                key={u}
                type="button"
                aria-pressed={active}
                onClick={() => setUnit(u)}
                className={`text-[11px] font-medium leading-none transition-colors cursor-pointer ${
                  active
                    ? 'text-white/[0.88]'
                    : 'text-white/[0.32] hover:text-white/[0.64]'
                }`}
              >
                °{u}
              </button>
            );
          })}
        </div>
      </div>

      <div
        data-testid="temp-lane-gpu"
        onMouseEnter={() => setHoveredSensor('gpu-core')}
        className="absolute inset-x-0 bottom-0 h-1/2 z-10 flex items-start px-[14px] pt-[11px]"
      >
        <div className="flex items-baseline gap-[7px] whitespace-nowrap">
          <span
            ref={gpuValueRef}
            data-testid="temp-value-gpu"
            className="text-[21px] font-semibold tracking-[-0.02em] leading-none text-white tabular-nums"
          >
            {formatTempExact(prevMap['gpu-core'].celsius, unit)}
          </span>
          <span
            className={`text-[11.5px] font-medium leading-none tracking-[0.02em] ${GPU_STYLE.labelClass}`}
          >
            GPU
          </span>
        </div>
      </div>
    </div>
  );
}
