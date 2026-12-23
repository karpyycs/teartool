import { useEffect, useRef, useState, type CSSProperties } from 'react';
import {
  Globe,
  Home,
  PackageMinus,
  Server,
  SlidersHorizontal,
  type LucideIcon,
} from 'lucide-react';
import {
  NAV_ITEMS,
  NAV_ITEM_GAP,
  NAV_ITEM_HEIGHT,
  computeLiquidIndicatorMetrics,
  type NavSectionId,
} from '../navigation';

const NAV_ICONS: Record<NavSectionId, LucideIcon> = {
  home: Home,
  general: SlidersHorizontal,
  debloating: PackageMinus,
  networking: Globe,
  services: Server,
};

interface SidebarNavProps {
  activeSection: NavSectionId;
  onSelect: (section: NavSectionId) => void;
}

type MotionMode = 'idle' | 'travel' | 'tap';

export function SidebarNav({ activeSection, onSelect }: SidebarNavProps) {
  const prevSectionRef = useRef<NavSectionId>(activeSection);
  const [motionState, setMotionState] = useState<{
    metrics: ReturnType<typeof computeLiquidIndicatorMetrics>;
    pulseId: number;
    mode: MotionMode;
  }>(() => ({
    metrics: computeLiquidIndicatorMetrics(activeSection, activeSection),
    pulseId: 0,
    mode: 'idle',
  }));

  useEffect(() => {
    const prev = prevSectionRef.current;
    if (prev === activeSection) return;

    const nextMetrics = computeLiquidIndicatorMetrics(prev, activeSection);
    prevSectionRef.current = activeSection;

    setMotionState((current) => ({
      metrics: nextMetrics,
      pulseId: current.pulseId + 1,
      mode: 'travel',
    }));
  }, [activeSection]);

  const handleButtonClick = (id: NavSectionId) => {
    if (id === activeSection) {
      setMotionState((current) => ({
        ...current,
        pulseId: current.pulseId + 1,
        mode: 'tap',
      }));
      return;
    }
    onSelect(id);
  };

  const { metrics, pulseId, mode } = motionState;

  const trackStyle: CSSProperties = {
    height: `${NAV_ITEM_HEIGHT}px`,
    transform: `translate3d(0, ${metrics.offsetY}px, 0)`,
    transition:
      metrics.durationMs > 0
        ? `transform ${metrics.durationMs}ms cubic-bezier(0.24, 1.16, 0.36, 1)`
        : 'none',
  };

  const pillStyle = {
    '--liquid-stretch-y': String(metrics.stretchY),
    '--liquid-duration': `${Math.max(metrics.durationMs, 300)}ms`,
  } as CSSProperties;

  const pillAnimationClass =
    mode === 'travel'
      ? 'tear-liquid-morph'
      : mode === 'tap'
        ? 'tear-liquid-tap'
        : '';

  return (
    <nav
      aria-label="Primary"
      className="w-full px-[10px] pt-[10px] pb-[14px]"
    >
      <div
        className="relative flex flex-col"
        style={{ gap: `${NAV_ITEM_GAP}px` }}
      >
        {/* Sliding selector pill (original matte look + travel & re-select tap physics) */}
        <div
          aria-hidden="true"
          data-testid="nav-liquid-indicator"
          data-motion-mode={mode}
          data-pulse-id={pulseId}
          style={trackStyle}
          className="tear-liquid-track pointer-events-none absolute inset-x-0 top-0 z-0 will-change-transform"
        >
          <div
            key={pulseId}
            style={pillStyle}
            // Top white glow disabled:
            // className={`w-full h-full rounded-[7px] bg-white/[0.09] border border-white/[0.07] shadow-[inset_0_1px_0_rgba(255,255,255,0.08)] ${pillAnimationClass}`}
            className={`w-full h-full rounded-[7px] bg-white/[0.09] border border-white/[0.07] ${pillAnimationClass}`}
          />
        </div>

        {NAV_ITEMS.map((item) => {
          const Icon = NAV_ICONS[item.id];
          const isActive = item.id === activeSection;

          return (
            <button
              key={item.id}
              type="button"
              data-testid={`nav-${item.id}`}
              aria-current={isActive ? 'page' : undefined}
              onClick={() => handleButtonClick(item.id)}
              style={{ height: `${NAV_ITEM_HEIGHT}px` }}
              className={`group relative z-10 w-full px-[11px] rounded-[7px] flex items-center gap-[10px] text-[13px] font-medium leading-none whitespace-nowrap select-none cursor-pointer transition-[color,background-color,transform] duration-150 active:scale-[0.985] focus-visible:outline-1 focus-visible:outline-white/35 focus-visible:-outline-offset-1 ${
                isActive
                  ? 'text-[#F2F2F2]'
                  : 'text-[#8F8F8F] hover:bg-white/[0.045] hover:text-[#D4D4D4] active:bg-white/[0.07]'
              }`}
            >
              <Icon
                aria-hidden="true"
                size={16}
                strokeWidth={2.25}
                className={`shrink-0 transition-colors duration-150 ${
                  isActive
                    ? 'text-[#F2F2F2]'
                    : 'text-[#737373] group-hover:text-[#BDBDBD]'
                }`}
              />
              <span className="truncate">{item.label}</span>
            </button>
          );
        })}
      </div>
    </nav>
  );
}
