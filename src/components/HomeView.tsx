import { useEffect, useLayoutEffect, useRef, useState } from 'react';
import {
  HISTORY_LENGTH,
  createInitialTelemetry,
  stepTelemetry,
  type TelemetrySnapshot,
} from '../telemetry';
import {
  SPARKLINE_GRID_STEP,
  SPARKLINE_VIEW_WIDTH,
  Sparkline,
} from './Sparkline';
import { DiskCard } from './DiskCard';
import { OptimizeCard } from './OptimizeCard';
import {
  TemperatureCard,
  type TempFrameHandler,
} from './TemperatureCard';
import { TearScrollArea } from './TearScrollArea';

const STEP_DURATION_MS = 1600;
const STEP_X = SPARKLINE_VIEW_WIDTH / (HISTORY_LENGTH - 2);

interface TelemetryCycle {
  prev: TelemetrySnapshot;
  curr: TelemetrySnapshot;
  tick: number;
}

function easeInOutQuad(t: number): number {
  return t < 0.5 ? 2 * t * t : 1 - Math.pow(-2 * t + 2, 2) / 2;
}

interface HomeViewProps {
  onOptimize?: (originRect: DOMRect) => void;
}

export function HomeView({ onOptimize }: HomeViewProps) {
  const [cycle, setCycle] = useState<TelemetryCycle>(() => {
    const initial = createInitialTelemetry();
    return {
      prev: initial,
      curr: stepTelemetry(initial),
      tick: 0,
    };
  });

  const traceRefs = useRef<(SVGGElement | null)[]>([]);
  const gridRefs = useRef<(SVGGElement | null)[]>([]);
  const valueRefs = useRef<(HTMLSpanElement | null)[]>([]);
  const tempFrameRef = useRef<TempFrameHandler | null>(null);
  const cycleRef = useRef(cycle);
  cycleRef.current = cycle;

  const applyFrame = (progress: number, activeCycle: TelemetryCycle) => {
    const traceShift = -progress * STEP_X;
    const gridShift = -(
      ((activeCycle.tick + progress) * STEP_X) %
      SPARKLINE_GRID_STEP
    );

    const traceTransform = `translate(${traceShift.toFixed(3)} 0)`;
    const gridTransform = `translate(${gridShift.toFixed(3)} 0)`;

    for (const el of traceRefs.current) {
      if (el) el.setAttribute('transform', traceTransform);
    }
    for (const el of gridRefs.current) {
      if (el) el.setAttribute('transform', gridTransform);
    }

    const eased = easeInOutQuad(progress);
    const cpuVal = Math.round(
      activeCycle.prev.cpuUsage +
        (activeCycle.curr.cpuUsage - activeCycle.prev.cpuUsage) * eased,
    );
    const gpuVal = Math.round(
      activeCycle.prev.gpuUsage +
        (activeCycle.curr.gpuUsage - activeCycle.prev.gpuUsage) * eased,
    );
    const ramVal = (
      activeCycle.prev.ramUsedGb +
      (activeCycle.curr.ramUsedGb - activeCycle.prev.ramUsedGb) * eased
    ).toFixed(1);

    const nextTexts = [`${cpuVal}%`, `${gpuVal}%`, `${ramVal} GB`];
    for (let i = 0; i < nextTexts.length; i++) {
      const span = valueRefs.current[i];
      if (span && span.textContent !== nextTexts[i]) {
        span.textContent = nextTexts[i];
      }
    }

    tempFrameRef.current?.(
      progress,
      activeCycle.prev,
      activeCycle.curr,
      activeCycle.tick,
    );
  };

  // Snap transforms cleanly right as the shifted history array commits
  useLayoutEffect(() => {
    applyFrame(0, cycle);
  }, [cycle]);

  useEffect(() => {
    const reducedMotion = window.matchMedia(
      '(prefers-reduced-motion: reduce)',
    ).matches;

    if (reducedMotion) {
      const timer = window.setInterval(() => {
        setCycle((c) => ({
          prev: c.curr,
          curr: stepTelemetry(c.curr),
          tick: c.tick + 1,
        }));
      }, STEP_DURATION_MS);
      return () => window.clearInterval(timer);
    }

    let rafId = 0;
    let startTime = performance.now();

    const loop = (now: number) => {
      const elapsed = now - startTime;
      if (elapsed >= STEP_DURATION_MS) {
        startTime = now - (elapsed % STEP_DURATION_MS);
        const current = cycleRef.current;
        const next: TelemetryCycle = {
          prev: current.curr,
          curr: stepTelemetry(current.curr),
          tick: current.tick + 1,
        };
        setCycle(next);
      } else {
        applyFrame(elapsed / STEP_DURATION_MS, cycleRef.current);
      }
      rafId = window.requestAnimationFrame(loop);
    };

    rafId = window.requestAnimationFrame(loop);
    return () => window.cancelAnimationFrame(rafId);
  }, []);

  const cards = [
    {
      id: 'cpu',
      label: 'CPU',
      initialValue: `${cycle.prev.cpuUsage}%`,
      history: cycle.curr.cpuHistory,
      stroke: '#60A5FA',
      fill: '#3B82F6',
      graphLabel: `CPU usage graph, currently ${cycle.prev.cpuUsage}%`,
      testId: 'glass-card-1',
    },
    {
      id: 'gpu',
      label: 'GPU',
      initialValue: `${cycle.prev.gpuUsage}%`,
      history: cycle.curr.gpuHistory,
      stroke: '#5EC2A6',
      fill: '#34A88B',
      graphLabel: `GPU usage graph, currently ${cycle.prev.gpuUsage}%`,
      testId: 'glass-card-2',
    },
    {
      id: 'ram',
      label: 'RAM',
      initialValue: `${cycle.prev.ramUsedGb.toFixed(1)} GB`,
      history: cycle.curr.ramHistory,
      stroke: '#9D8CF0',
      fill: '#7C68E2',
      graphLabel: `RAM usage graph, currently ${cycle.prev.ramUsedGb.toFixed(1)} GB`,
      testId: 'glass-card-3',
    },
  ] as const;

  return (
    <TearScrollArea
      testId="home-view"
      topInset={4}
      bottomInset={10}
      className="px-[18px] pt-0 pb-[18px] flex flex-col"
    >
      {/* 3 subtle dark glass cards with inline value/label header and smoothly scrolling grid graph */}
      <section
        aria-label="Home cards"
        className="relative z-10 grid grid-cols-1 sm:grid-cols-3 gap-[11px] shrink-0"
      >
        {cards.map((card, index) => (
          <div
            key={card.id}
            data-testid={card.testId}
            style={{ ['--enter-delay' as string]: `${index * 45}ms` }}
            className="group tear-glass-v2 tear-enter relative overflow-hidden rounded-[12px] h-[142px]"
          >
            <Sparkline
              values={card.history}
              stroke={card.stroke}
              fillColor={card.fill}
              label={card.graphLabel}
              traceRef={(el) => {
                traceRefs.current[index] = el;
              }}
              gridRef={(el) => {
                gridRefs.current[index] = el;
              }}
            />
            {/* Top white glow disabled
            <div
              aria-hidden="true"
              className="pointer-events-none absolute inset-x-[18%] top-0 z-10 h-px bg-gradient-to-r from-transparent via-white/[0.14] to-transparent"
            />
            */}
            <div className="relative z-10 flex items-baseline gap-[8px] px-[14px] pt-[13px] whitespace-nowrap">
              <span
                ref={(el) => {
                  valueRefs.current[index] = el;
                }}
                data-testid={`metric-value-${card.id}`}
                className="text-[21px] font-semibold tracking-[-0.02em] leading-none text-white tabular-nums"
              >
                {card.initialValue}
              </span>
              <span className="text-[12px] font-medium leading-none text-white/55 transition-colors duration-200 group-hover:text-white/65">
                {card.label}
              </span>
            </div>
          </div>
        ))}
      </section>

      {/* Live multi-sensor temperature monitor filling the center space */}
      <section
        aria-label="Temperature monitor"
        style={{ ['--enter-delay' as string]: '135ms' }}
        className="tear-enter relative z-10 flex-1 min-h-[210px] py-[12px] flex flex-col"
      >
        <TemperatureCard
          prev={cycle.prev}
          curr={cycle.curr}
          tick={cycle.tick}
          registerFrameHandler={(handler) => {
            tempFrameRef.current = handler;
          }}
        />
      </section>

      <section
        aria-label="System actions"
        className="relative z-10 grid grid-cols-1 sm:grid-cols-2 gap-[11px] shrink-0"
      >
        <div
          style={{ ['--enter-delay' as string]: '185ms' }}
          className="tear-enter min-w-0"
        >
          <OptimizeCard onOptimize={onOptimize} />
        </div>
        <div
          style={{ ['--enter-delay' as string]: '230ms' }}
          className="tear-enter min-w-0"
        >
          <DiskCard />
        </div>
      </section>
    </TearScrollArea>
  );
}
