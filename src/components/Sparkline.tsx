import { useId } from 'react';
import { buildPolylinePaths } from '../telemetry';

interface SparklineProps {
  values: readonly number[];
  stroke: string;
  fillColor: string;
  label: string;
  traceRef?: (el: SVGGElement | null) => void;
  gridRef?: (el: SVGGElement | null) => void;
}

export const SPARKLINE_VIEW_WIDTH = 220;
export const SPARKLINE_VIEW_HEIGHT = 142;
export const SPARKLINE_GRID_COLS = 8;
export const SPARKLINE_GRID_STEP = SPARKLINE_VIEW_WIDTH / SPARKLINE_GRID_COLS;
const GRID_ROWS = 5;

export function Sparkline({
  values,
  stroke,
  fillColor,
  label,
  traceRef,
  gridRef,
}: SparklineProps) {
  const uid = useId().replace(/:/g, '');
  const visibleSteps = Math.max(1, values.length - 2);
  const stepX = SPARKLINE_VIEW_WIDTH / visibleSteps;
  const totalWidth = values.length > 1 ? stepX * (values.length - 1) : SPARKLINE_VIEW_WIDTH;

  const { linePath, areaPath } = buildPolylinePaths(
    values,
    totalWidth,
    SPARKLINE_VIEW_HEIGHT,
    0,
  );

  return (
    <div className="tear-graph-fade pointer-events-none absolute inset-0 z-0 w-full h-full">
      <svg
        viewBox={`0 0 ${SPARKLINE_VIEW_WIDTH} ${SPARKLINE_VIEW_HEIGHT}`}
        preserveAspectRatio="none"
        role="img"
        aria-label={label}
        className="w-full h-full block"
      >
        <defs>
          <linearGradient id={`grid-fill-${uid}`} x1="0" y1="0" x2="0" y2="1">
            <stop offset="0%" stopColor={fillColor} stopOpacity="0.2" />
            <stop offset="100%" stopColor={fillColor} stopOpacity="0.08" />
          </linearGradient>
        </defs>

        {/* Scrolling vertical grid lines */}
        <g ref={gridRef}>
          {Array.from({ length: SPARKLINE_GRID_COLS + 3 }, (_, i) => {
            const x = (i - 1) * SPARKLINE_GRID_STEP;
            return (
              <line
                key={`v-${i}`}
                x1={x}
                y1="0"
                x2={x}
                y2={SPARKLINE_VIEW_HEIGHT}
                stroke="rgba(255,255,255,0.085)"
                strokeWidth="1"
                vectorEffect="non-scaling-stroke"
              />
            );
          })}
        </g>

        {/* Subtle horizontal grid lines */}
        {Array.from({ length: GRID_ROWS - 1 }, (_, i) => {
          const y = ((i + 1) / GRID_ROWS) * SPARKLINE_VIEW_HEIGHT;
          return (
            <line
              key={`h-${i}`}
              x1="0"
              y1={y}
              x2={SPARKLINE_VIEW_WIDTH}
              y2={y}
              stroke="rgba(255,255,255,0.085)"
              strokeWidth="1"
              vectorEffect="non-scaling-stroke"
            />
          );
        })}

        {/* Smoothly scrolling area fill + crisp linear trace */}
        <g ref={traceRef}>
          {areaPath && <path d={areaPath} fill={`url(#grid-fill-${uid})`} />}
          {linePath && (
            <path
              d={linePath}
              fill="none"
              stroke={stroke}
              strokeWidth="1.35"
              strokeLinejoin="miter"
              vectorEffect="non-scaling-stroke"
            />
          )}
        </g>
      </svg>
    </div>
  );
}
