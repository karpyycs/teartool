import { useEffect, useRef, useState } from 'react';
import { BrushCleaning } from 'lucide-react';
import { MorphStatusButton } from './MorphStatusButton';

interface StorageSegment {
  id: string;
  label: string;
  gb: number;
  barClass: string;
}

const TOTAL_DISK_GB = 954;

const INITIAL_SEGMENTS: StorageSegment[] = [
  {
    id: 'system',
    label: 'SYSTEM',
    gb: 696,
    barClass: 'bg-white/[0.24]',
  },
  {
    id: 'files',
    label: 'FILES',
    gb: 78,
    barClass: 'bg-[#60A5FA]/[0.68]',
  },
  {
    id: 'apps',
    label: 'APPS',
    gb: 82,
    barClass: 'bg-[#5EC2A6]/[0.68]',
  },
  {
    id: 'cache',
    label: 'CACHE',
    gb: 72,
    barClass: 'bg-[#9D8CF0]/[0.68]',
  },
];

function easeOutCubic(t: number): number {
  return 1 - Math.pow(1 - t, 3);
}

export function DiskCard() {
  const [segments, setSegments] = useState<StorageSegment[]>(INITIAL_SEGMENTS);
  const [hoveredId, setHoveredId] = useState<string | null>(null);
  const [cleanState, setCleanState] = useState<'idle' | 'cleaning' | 'done'>(
    'idle',
  );

  const targetUsedGb = segments.reduce((sum, seg) => sum + seg.gb, 0);
  const [displayedUsedGb, setDisplayedUsedGb] = useState(targetUsedGb);
  const displayedRef = useRef(targetUsedGb);

  useEffect(() => {
    const startVal = displayedRef.current;
    const endVal = targetUsedGb;
    if (startVal === endVal) return;

    const reducedMotion = window.matchMedia(
      '(prefers-reduced-motion: reduce)',
    ).matches;
    if (reducedMotion) {
      displayedRef.current = endVal;
      setDisplayedUsedGb(endVal);
      return;
    }

    let rafId = 0;
    const duration = 520;
    const startTime = performance.now();

    const step = (now: number) => {
      const progress = Math.min(1, (now - startTime) / duration);
      const next = Math.round(
        startVal + (endVal - startVal) * easeOutCubic(progress),
      );
      if (next !== displayedRef.current) {
        displayedRef.current = next;
        setDisplayedUsedGb(next);
      }
      if (progress < 1) {
        rafId = window.requestAnimationFrame(step);
      }
    };

    rafId = window.requestAnimationFrame(step);
    return () => window.cancelAnimationFrame(rafId);
  }, [targetUsedGb]);

  const hoveredSegment = hoveredId
    ? segments.find((seg) => seg.id === hoveredId) ?? null
    : null;

  const handleCleanUp = () => {
    if (cleanState !== 'idle') return;
    setCleanState('cleaning');
    return new Promise<void>((resolve) => {
      window.setTimeout(() => {
        setSegments((prev) =>
          prev.map((seg) =>
            seg.id === 'cache' ? { ...seg, gb: Math.max(16, seg.gb - 56) } : seg,
          ),
        );
        setCleanState('done');
        resolve();
      }, 650);
    });
  };

  return (
    <div
      data-testid="disk-card"
      className="tear-glass-v2 relative overflow-hidden rounded-[12px] w-full h-[126px] px-[16px] py-[15px] flex flex-col justify-between"
    >
      {/* Top white glow disabled
      <div
        aria-hidden="true"
        className="pointer-events-none absolute inset-x-[18%] top-0 z-10 h-px bg-gradient-to-r from-transparent via-white/[0.14] to-transparent"
      />
      */}

      {/* Header + subtitle aligned identically with OptimizeCard */}
      <div className="flex flex-col gap-[5px] min-w-0">
        <div className="flex items-center justify-between gap-[10px]">
          <div className="flex items-baseline gap-[7px] whitespace-nowrap min-w-0">
            <span
              data-testid="disk-used-value"
              className="text-[19px] font-semibold tracking-[-0.025em] leading-[1.15] text-white tabular-nums"
            >
              {hoveredSegment
                ? `${hoveredSegment.gb} GB`
                : `${displayedUsedGb} GB`}
            </span>
            <span className="text-[11px] font-medium tracking-[0.04em] leading-none text-white/[0.48] uppercase">
              {hoveredSegment ? hoveredSegment.label : 'STORAGE'}
            </span>
          </div>

          <MorphStatusButton
            data-testid="disk-cleanup-btn"
            idleIcon={
              <BrushCleaning
                aria-hidden="true"
                className="w-[12px] h-[12px] shrink-0"
                strokeWidth={2}
              />
            }
            loadingLabel="Cleaning…"
            successLabel="Cleaned"
            errorLabel="Failed"
            resetAfter={0}
            disabled={cleanState === 'done'}
            onClick={handleCleanUp}
          >
            Clean up
          </MorphStatusButton>
        </div>
        <p className="text-[12px] font-normal tracking-[-0.005em] leading-[1.35] text-white/[0.48] truncate">
          Disk Drive Cleanup
        </p>
      </div>

      {/* Thicker flat segmented storage bar aligned with OptimizeCard's 34px button */}
      <div
        role="img"
        aria-label={`Storage usage: ${targetUsedGb} GB of ${TOTAL_DISK_GB} GB used`}
        onMouseLeave={() => setHoveredId(null)}
        className="w-full h-[34px] rounded-[8px] bg-white/[0.05] overflow-hidden flex gap-[2px]"
      >
        {segments.map((seg, idx) => {
          const pct = (seg.gb / TOTAL_DISK_GB) * 100;
          const isDimmed = hoveredId !== null && hoveredId !== seg.id;
          const capClass =
            idx === 0
              ? 'rounded-l-[8px] rounded-r-[2px]'
              : idx === segments.length - 1
                ? 'rounded-r-[8px] rounded-l-[2px]'
                : 'rounded-[2px]';
          return (
            <div
              key={seg.id}
              onMouseEnter={() => setHoveredId(seg.id)}
              title={`${seg.label}: ${seg.gb} GB`}
              className={`h-full transition-[width,opacity] duration-500 ease-out ${
                seg.barClass
              } ${capClass} ${isDimmed ? 'opacity-30' : 'opacity-100'}`}
              style={{ width: `${pct}%` }}
            />
          );
        })}
      </div>
    </div>
  );
}
