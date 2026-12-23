import { useId, useState } from 'react';
import { buildSparklinePaths } from '../telemetry';

export type MetricSeriesKey = 'cpu' | 'gpu' | 'ram';

interface SeriesConfig {
  key: MetricSeriesKey;
  label: string;
  stroke: string;
  glow: string;
  values: readonly number[];
  current: number;
}

interface MultiCurveGraphProps {
  cpuHistory: readonly number[];
  gpuHistory: readonly number[];
  ramHistory: readonly number[];
  cpuUsage: number;
  gpuUsage: number;
  ramUsage: number;
}

const Y_TICKS = [100, 75, 50, 25, 0] as const;

export function MultiCurveGraph({
  cpuHistory,
  gpuHistory,
  ramHistory,
  cpuUsage,
  gpuUsage,
  ramUsage,
}: MultiCurveGraphProps) {
  const uid = useId().replace(/:/g, '');
  const [visible, setVisible] = useState<Record<MetricSeriesKey, boolean>>({
    cpu: true,
    gpu: true,
    ram: true,
  });

  const series: SeriesConfig[] = [
    {
      key: 'cpu',
      label: 'CPU',
      stroke: '#FCD34D',
      glow: '#F59E0B',
      values: cpuHistory,
      current: cpuUsage,
    },
    {
      key: 'ram',
      label: 'RAM',
      stroke: '#5EEAD4',
      glow: '#10B981',
      values: ramHistory,
      current: ramUsage,
    },
    {
      key: 'gpu',
      label: 'GPU',
      stroke: '#60A5FA',
      glow: '#3B82F6',
      values: gpuHistory,
      current: gpuUsage,
    },
  ];

  const toggleSeries = (key: MetricSeriesKey) => {
    setVisible((prev) => {
      const next = { ...prev, [key]: !prev[key] };
      if (!next.cpu && !next.gpu && !next.ram) {
        return prev;
      }
      return next;
    });
  };

  const chartW = 560;
  const chartH = 260;
  const padY = 14;

  return (
    <section
      aria-label="Combined live usage graph"
      data-testid="multi-curve-graph"
      className="tear-glass-card relative flex-1 min-h-[280px] rounded-[13px] overflow-hidden p-[16px] flex flex-col gap-[12px]"
    >
      {/* Soft ambient glass refraction behind the chart */}
      <div
        aria-hidden="true"
        className="pointer-events-none absolute -top-16 left-1/4 w-[240px] h-[160px] rounded-full bg-[#F59E0B]/[0.06] blur-[58px]"
      />
      <div
        aria-hidden="true"
        className="pointer-events-none absolute -bottom-16 right-1/4 w-[240px] h-[160px] rounded-full bg-[#3B82F6]/[0.07] blur-[58px]"
      />

      {/* Top inline interactive series toggles */}
      <div className="relative z-10 flex flex-wrap items-center justify-between gap-2">
        <span className="text-[12.5px] font-medium text-[#B8B8B8]">
          Realtime Load
        </span>

        <div
          role="group"
          aria-label="Toggle graph curves"
          className="flex flex-wrap items-center gap-[6px]"
        >
          {series.map((item) => {
            const isOn = visible[item.key];
            return (
              <button
                key={item.key}
                type="button"
                data-testid={`toggle-series-${item.key}`}
                aria-pressed={isOn}
                onClick={() => toggleSeries(item.key)}
                className={`h-[26px] px-[9px] rounded-[7px] flex items-center gap-[6px] text-[11.5px] font-medium tabular-nums border transition-all duration-150 cursor-pointer whitespace-nowrap ${
                  // Top white glow disabled:
                  // isOn
                  //   ? 'bg-white/[0.07] border-white/[0.1] text-[#EFEFEF] shadow-[inset_0_1px_0_rgba(255,255,255,0.12)]'
                  isOn
                    ? 'bg-white/[0.07] border-white/[0.1] text-[#EFEFEF]'
                    : 'bg-white/[0.015] border-white/[0.04] text-[#666666] hover:text-[#999999]'
                }`}
              >
                <span
                  aria-hidden="true"
                  style={{
                    backgroundColor: isOn ? item.stroke : '#525252',
                    boxShadow: isOn ? `0 0 8px ${item.glow}` : 'none',
                  }}
                  className="w-[10px] h-[2.5px] rounded-full transition-all duration-150"
                />
                <span>{item.label}</span>
                <span className="text-[11px] opacity-75">{item.current}%</span>
              </button>
            );
          })}
        </div>
      </div>

      {/* Main glowing multi-curve SVG viewport */}
      <div className="relative z-10 flex-1 min-h-0 flex items-stretch gap-[10px]">
        <div
          aria-hidden="true"
          className="flex flex-col justify-between py-[8px] text-[11px] font-mono tabular-nums text-[#595959] select-none shrink-0 text-right w-[32px]"
        >
          {Y_TICKS.map((tick) => (
            <span key={tick} className="leading-none">
              {tick}%
            </span>
          ))}
        </div>

        <div className="relative flex-1 min-w-0 isolate pr-[4px]">
          <svg
            viewBox={`0 0 ${chartW} ${chartH}`}
            preserveAspectRatio="none"
            role="img"
            aria-label={`Live CPU (${cpuUsage}%), RAM (${ramUsage}%), and GPU (${gpuUsage}%) usage graph`}
            className="w-full h-full overflow-visible block"
          >
            <defs>
              {series.map((item) => (
                <linearGradient
                  key={item.key}
                  id={`multi-fill-${uid}-${item.key}`}
                  x1="0"
                  y1="0"
                  x2="0"
                  y2="1"
                >
                  <stop offset="0%" stopColor={item.glow} stopOpacity="0.11" />
                  <stop offset="65%" stopColor={item.glow} stopOpacity="0.02" />
                  <stop offset="100%" stopColor={item.glow} stopOpacity="0" />
                </linearGradient>
              ))}
              <filter
                id={`multi-bloom-${uid}`}
                filterUnits="userSpaceOnUse"
                x="-40"
                y="-40"
                width={chartW + 80}
                height={chartH + 80}
              >
                <feGaussianBlur
                  in="SourceGraphic"
                  stdDeviation="5.5"
                  result="outerGlow"
                />
                <feGaussianBlur
                  in="SourceGraphic"
                  stdDeviation="2.1"
                  result="innerGlow"
                />
                <feMerge>
                  <feMergeNode in="outerGlow" />
                  <feMergeNode in="innerGlow" />
                  <feMergeNode in="SourceGraphic" />
                </feMerge>
              </filter>
            </defs>

            {/* Horizontal hairline grid */}
            {Y_TICKS.map((tick) => {
              const y = padY + ((chartH - padY * 2) * (100 - tick)) / 100;
              return (
                <line
                  key={tick}
                  x1="0"
                  y1={y}
                  x2={chartW}
                  y2={y}
                  stroke={
                    tick === 0
                      ? 'rgba(255,255,255,0.09)'
                      : 'rgba(255,255,255,0.045)'
                  }
                  strokeWidth="1"
                  vectorEffect="non-scaling-stroke"
                />
              );
            })}

            {/* Layered glowing spline curves */}
            {series.map((item) => {
              if (!visible[item.key]) return null;
              const { linePath, areaPath } = buildSparklinePaths(
                item.values,
                chartW,
                chartH,
                padY,
              );

              return (
                <g key={item.key} data-testid={`curve-${item.key}`}>
                  {areaPath && (
                    <path
                      d={areaPath}
                      fill={`url(#multi-fill-${uid}-${item.key})`}
                    />
                  )}
                  {linePath && (
                    <>
                      <path
                        d={linePath}
                        fill="none"
                        stroke={item.glow}
                        strokeWidth="5.2"
                        strokeOpacity="0.52"
                        strokeLinecap="round"
                        strokeLinejoin="round"
                        vectorEffect="non-scaling-stroke"
                        filter={`url(#multi-bloom-${uid})`}
                      />
                      <path
                        d={linePath}
                        fill="none"
                        stroke={item.stroke}
                        strokeWidth="2.35"
                        strokeLinecap="round"
                        strokeLinejoin="round"
                        vectorEffect="non-scaling-stroke"
                      />
                    </>
                  )}
                </g>
              );
            })}
          </svg>

          {/* Perfectly circular glowing live endpoint dots */}
          {series.map((item) => {
            if (!visible[item.key] || item.values.length === 0) return null;
            const lastVal = Math.min(
              100,
              Math.max(0, item.values[item.values.length - 1]),
            );
            const topPct =
              ((padY + ((chartH - padY * 2) * (100 - lastVal)) / 100) / chartH) *
              100;
            return (
              <span
                key={`dot-${item.key}`}
                aria-hidden="true"
                style={{
                  top: `${topPct}%`,
                  boxShadow: `0 0 12px 3px ${item.glow}`,
                }}
                className="pointer-events-none absolute right-[4px] -translate-y-1/2 translate-x-1/2 w-[6px] h-[6px] rounded-full bg-white"
              />
            );
          })}
        </div>
      </div>
    </section>
  );
}
