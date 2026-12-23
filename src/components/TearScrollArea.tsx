import {
  useCallback,
  useEffect,
  useRef,
  useState,
  type PointerEvent as ReactPointerEvent,
  type ReactNode,
} from 'react';

interface TearScrollAreaProps {
  children: ReactNode;
  className?: string;
  topInset?: number;
  bottomInset?: number;
  testId?: string;
}

const MIN_THUMB_HEIGHT = 28;
const IDLE_HIDE_DELAY_MS = 850;
const WHEEL_LINE_HEIGHT_PX = 36;
const WHEEL_MULTIPLIER = 1.06;
// Frame-rate-independent exponential damping rates (per second)
const MOUSE_DAMPING = 11.5;
const TRACKPAD_DAMPING = 22;
const RAIL_CLICK_DAMPING = 12;

function hasScrollableAncestor(
  target: EventTarget | null,
  boundary: HTMLElement,
  deltaY: number,
): boolean {
  let node = target instanceof HTMLElement ? target : null;
  while (node && node !== boundary) {
    const style = window.getComputedStyle(node);
    const overflowY = style.overflowY;
    if (
      (overflowY === 'auto' || overflowY === 'scroll') &&
      node.scrollHeight > node.clientHeight + 1
    ) {
      const canScrollDown =
        deltaY > 0 && node.scrollTop + node.clientHeight < node.scrollHeight - 1;
      const canScrollUp = deltaY < 0 && node.scrollTop > 1;
      if (canScrollDown || canScrollUp) {
        return true;
      }
    }
    node = node.parentElement;
  }
  return false;
}

/**
 * High-refresh smooth-scrolling viewport paired with a macOS/Raycast-style
 * floating overlay scrollbar. Uses frame-rate-independent exponential wheel
 * inertia (adapting automatically between notched mouse wheels and precision
 * trackpads) and caches layout metrics to avoid reflows during scroll.
 */
export function TearScrollArea({
  children,
  className = '',
  topInset = 6,
  bottomInset = 8,
  testId,
}: TearScrollAreaProps) {
  const viewportRef = useRef<HTMLDivElement>(null);
  const thumbRef = useRef<HTMLDivElement>(null);
  const railRef = useRef<HTMLDivElement>(null);
  const hideTimerRef = useRef<number | null>(null);
  const measureRafRef = useRef<number | null>(null);
  const isScrollingRef = useRef(false);

  // Smooth scroll animation refs
  const animRafRef = useRef<number | null>(null);
  const isAnimatingRef = useRef(false);
  const currentScrollRef = useRef(0);
  const targetScrollRef = useRef(0);
  const lastAppliedScrollRef = useRef(0);
  const lastFrameTimeRef = useRef(0);
  const dampingRef = useRef(MOUSE_DAMPING);

  const metricsRef = useRef({
    hasOverflow: false,
    maxScroll: 0,
    maxThumbTop: 0,
    thumbHeight: MIN_THUMB_HEIGHT,
  });

  const [hasOverflow, setHasOverflow] = useState(false);
  const [isScrolling, setIsScrolling] = useState(false);
  const [isPaneHovered, setIsPaneHovered] = useState(false);
  const [isRailHovered, setIsRailHovered] = useState(false);
  const [isDragging, setIsDragging] = useState(false);

  const markScrolling = useCallback(() => {
    if (!isScrollingRef.current) {
      isScrollingRef.current = true;
      setIsScrolling(true);
    }
    if (hideTimerRef.current !== null) {
      window.clearTimeout(hideTimerRef.current);
    }
    hideTimerRef.current = window.setTimeout(() => {
      isScrollingRef.current = false;
      setIsScrolling(false);
    }, IDLE_HIDE_DELAY_MS);
  }, []);

  /**
   * Pure GPU transform update — performs zero layout reads during scroll.
   */
  const syncThumbPosition = useCallback((scrollTop: number) => {
    const thumb = thumbRef.current;
    const { hasOverflow: overflow, maxScroll, maxThumbTop } = metricsRef.current;
    if (!thumb || !overflow || maxScroll <= 0) return;

    const ratio = Math.min(1, Math.max(0, scrollTop / maxScroll));
    const thumbTop = ratio * maxThumbTop;
    thumb.style.transform = `translate3d(0, ${thumbTop.toFixed(2)}px, 0)`;
  }, []);

  /**
   * Re-measures scrollHeight/clientHeight only when viewport or children resize.
   */
  const measureMetrics = useCallback(() => {
    const viewport = viewportRef.current;
    if (!viewport) return;

    const { scrollHeight, clientHeight, scrollTop } = viewport;
    const overflow = scrollHeight > clientHeight + 1;
    const maxScroll = Math.max(0, scrollHeight - clientHeight);
    const trackHeight = Math.max(0, clientHeight - topInset - bottomInset);

    let thumbHeight = MIN_THUMB_HEIGHT;
    let maxThumbTop = 0;

    if (overflow && trackHeight > 0) {
      const rawThumbHeight = (clientHeight / scrollHeight) * trackHeight;
      thumbHeight = Math.min(
        trackHeight,
        Math.max(MIN_THUMB_HEIGHT, rawThumbHeight),
      );
      maxThumbTop = Math.max(0, trackHeight - thumbHeight);
    }

    metricsRef.current = {
      hasOverflow: overflow,
      maxScroll,
      maxThumbTop,
      thumbHeight,
    };

    // Keep smooth scroll targets clamped if content shrank
    if (targetScrollRef.current > maxScroll) {
      targetScrollRef.current = maxScroll;
    }
    if (!isAnimatingRef.current) {
      currentScrollRef.current = scrollTop;
      targetScrollRef.current = scrollTop;
    } else if (currentScrollRef.current > maxScroll) {
      currentScrollRef.current = maxScroll;
    }

    setHasOverflow((prev) => (prev === overflow ? prev : overflow));

    const thumb = thumbRef.current;
    if (thumb && overflow) {
      thumb.style.height = `${thumbHeight.toFixed(1)}px`;
      const ratio = maxScroll > 0 ? Math.min(1, Math.max(0, scrollTop / maxScroll)) : 0;
      thumb.style.transform = `translate3d(0, ${(ratio * maxThumbTop).toFixed(2)}px, 0)`;
    }
  }, [topInset, bottomInset]);

  const stopAnimation = useCallback(() => {
    if (animRafRef.current !== null) {
      window.cancelAnimationFrame(animRafRef.current);
      animRafRef.current = null;
    }
    isAnimatingRef.current = false;
  }, []);

  const startAnimation = useCallback(() => {
    if (isAnimatingRef.current) return;
    isAnimatingRef.current = true;
    lastFrameTimeRef.current = performance.now();

    const step = (now: number) => {
      const viewport = viewportRef.current;
      if (!viewport) {
        stopAnimation();
        return;
      }

      const dt = Math.min(0.05, Math.max(0.001, (now - lastFrameTimeRef.current) / 1000));
      lastFrameTimeRef.current = now;

      const { maxScroll } = metricsRef.current;
      const target = Math.min(maxScroll, Math.max(0, targetScrollRef.current));
      targetScrollRef.current = target;

      const diff = target - currentScrollRef.current;
      if (Math.abs(diff) < 0.35) {
        currentScrollRef.current = target;
        viewport.scrollTop = target;
        lastAppliedScrollRef.current = viewport.scrollTop;
        syncThumbPosition(target);
        stopAnimation();
        return;
      }

      const factor = 1 - Math.exp(-dampingRef.current * dt);
      const next = currentScrollRef.current + diff * factor;
      currentScrollRef.current = next;
      viewport.scrollTop = next;
      lastAppliedScrollRef.current = viewport.scrollTop;
      syncThumbPosition(next);

      animRafRef.current = window.requestAnimationFrame(step);
    };

    animRafRef.current = window.requestAnimationFrame(step);
  }, [stopAnimation, syncThumbPosition]);

  useEffect(() => {
    const viewport = viewportRef.current;
    if (!viewport) return;

    const scheduleMeasure = () => {
      if (measureRafRef.current !== null) return;
      measureRafRef.current = window.requestAnimationFrame(() => {
        measureRafRef.current = null;
        measureMetrics();
      });
    };

    measureMetrics();
    scheduleMeasure();

    const resizeObserver = new ResizeObserver(scheduleMeasure);
    resizeObserver.observe(viewport);
    for (const child of Array.from(viewport.children)) {
      resizeObserver.observe(child);
    }

    const mutationObserver = new MutationObserver(() => {
      for (const child of Array.from(viewport.children)) {
        resizeObserver.observe(child);
      }
      scheduleMeasure();
    });
    mutationObserver.observe(viewport, { childList: true, subtree: true });

    const reducedMotionQuery = window.matchMedia('(prefers-reduced-motion: reduce)');

    const handleWheel = (event: WheelEvent) => {
      if (event.ctrlKey || event.metaKey || reducedMotionQuery.matches) return;
      if (Math.abs(event.deltaX) > Math.abs(event.deltaY)) return;
      if (event.deltaY === 0) return;

      const { hasOverflow: overflow, maxScroll } = metricsRef.current;
      if (!overflow || maxScroll <= 0) return;

      if (hasScrollableAncestor(event.target, viewport, event.deltaY)) return;

      event.preventDefault();

      let deltaPx = event.deltaY;
      if (event.deltaMode === 1) {
        deltaPx *= WHEEL_LINE_HEIGHT_PX;
      } else if (event.deltaMode === 2) {
        deltaPx *= viewport.clientHeight * 0.85;
      }

      const isTrackpad = event.deltaMode === 0 && Math.abs(deltaPx) < 42;
      dampingRef.current = isTrackpad ? TRACKPAD_DAMPING : MOUSE_DAMPING;

      if (!isAnimatingRef.current) {
        const liveTop = viewport.scrollTop;
        currentScrollRef.current = liveTop;
        targetScrollRef.current = liveTop;
      }

      const scaledDelta = isTrackpad ? deltaPx : deltaPx * WHEEL_MULTIPLIER;
      const nextTarget = Math.min(
        maxScroll,
        Math.max(0, targetScrollRef.current + scaledDelta),
      );

      if (Math.abs(nextTarget - currentScrollRef.current) < 0.2) {
        return;
      }

      targetScrollRef.current = nextTarget;
      markScrolling();
      startAnimation();
    };

    viewport.addEventListener('wheel', handleWheel, { passive: false });

    return () => {
      viewport.removeEventListener('wheel', handleWheel);
      stopAnimation();
      if (measureRafRef.current !== null) {
        window.cancelAnimationFrame(measureRafRef.current);
      }
      resizeObserver.disconnect();
      mutationObserver.disconnect();
      if (hideTimerRef.current !== null) {
        window.clearTimeout(hideTimerRef.current);
      }
    };
  }, [markScrolling, measureMetrics, startAnimation, stopAnimation]);

  useEffect(() => {
    if (hasOverflow) {
      measureMetrics();
    }
  }, [hasOverflow, measureMetrics]);

  const handleScroll = () => {
    const viewport = viewportRef.current;
    if (!viewport) return;

    const actualTop = viewport.scrollTop;
    if (isAnimatingRef.current) {
      // If something external (keyboard, touch, programmatic jump) moved scrollTop
      // away from our interpolated loop, yield control cleanly.
      if (Math.abs(actualTop - lastAppliedScrollRef.current) > 4) {
        stopAnimation();
        currentScrollRef.current = actualTop;
        targetScrollRef.current = actualTop;
        syncThumbPosition(actualTop);
      }
    } else {
      currentScrollRef.current = actualTop;
      targetScrollRef.current = actualTop;
      syncThumbPosition(actualTop);
    }

    markScrolling();
  };

  const handleThumbPointerDown = (event: ReactPointerEvent<HTMLDivElement>) => {
    if (event.button !== 0) return;
    const viewport = viewportRef.current;
    if (!viewport) return;

    event.preventDefault();
    event.stopPropagation();
    stopAnimation();

    const startY = event.clientY;
    const startScrollTop = viewport.scrollTop;
    setIsDragging(true);

    const handleMove = (moveEvent: PointerEvent) => {
      const { maxScroll, maxThumbTop } = metricsRef.current;
      if (maxThumbTop <= 0) return;
      const deltaY = moveEvent.clientY - startY;
      const nextTop = Math.min(
        maxScroll,
        Math.max(0, startScrollTop + (deltaY / maxThumbTop) * maxScroll),
      );
      currentScrollRef.current = nextTop;
      targetScrollRef.current = nextTop;
      viewport.scrollTop = nextTop;
      syncThumbPosition(nextTop);
    };

    const handleUp = () => {
      setIsDragging(false);
      window.removeEventListener('pointermove', handleMove);
      window.removeEventListener('pointerup', handleUp);
      window.removeEventListener('pointercancel', handleUp);
    };

    window.addEventListener('pointermove', handleMove);
    window.addEventListener('pointerup', handleUp);
    window.addEventListener('pointercancel', handleUp);
  };

  const handleRailPointerDown = (event: ReactPointerEvent<HTMLDivElement>) => {
    if (event.button !== 0) return;
    if (event.target === thumbRef.current) return;
    const viewport = viewportRef.current;
    const rail = railRef.current;
    if (!viewport || !rail) return;

    event.preventDefault();
    event.stopPropagation();

    const railRect = rail.getBoundingClientRect();
    const { maxScroll, maxThumbTop, thumbHeight } = metricsRef.current;
    if (maxThumbTop <= 0) return;

    const clickOffset = event.clientY - railRect.top - thumbHeight / 2;
    const ratio = Math.min(1, Math.max(0, clickOffset / maxThumbTop));

    if (!isAnimatingRef.current) {
      currentScrollRef.current = viewport.scrollTop;
    }
    dampingRef.current = RAIL_CLICK_DAMPING;
    targetScrollRef.current = ratio * maxScroll;
    markScrolling();
    startAnimation();
  };

  const isVisible = isDragging || isRailHovered || isScrolling || isPaneHovered;
  const isExpanded = isDragging || isRailHovered;

  const thumbColorClass = isDragging
    ? 'bg-white/[0.46]'
    : isRailHovered
      ? 'bg-white/[0.34]'
      : isScrolling
        ? 'bg-white/[0.24]'
        : 'bg-white/[0.13]';

  return (
    <div
      onPointerEnter={() => setIsPaneHovered(true)}
      onPointerLeave={() => setIsPaneHovered(false)}
      className="relative w-full h-full min-h-0"
    >
      <div
        ref={viewportRef}
        data-testid={testId}
        onScroll={handleScroll}
        className={`tear-scroll-hidden relative w-full h-full overflow-y-auto ${className}`}
      >
        {children}
      </div>

      {hasOverflow && (
        <div
          ref={railRef}
          aria-hidden="true"
          data-testid="tear-overlay-scrollbar"
          onPointerEnter={() => setIsRailHovered(true)}
          onPointerLeave={() => setIsRailHovered(false)}
          onPointerDown={handleRailPointerDown}
          style={{
            top: `${topInset}px`,
            bottom: `${bottomInset}px`,
          }}
          className={`absolute right-[3px] z-20 w-[12px] select-none transition-opacity duration-200 ${
            isVisible ? 'opacity-100' : 'opacity-0 pointer-events-none'
          }`}
        >
          <div
            ref={thumbRef}
            onPointerDown={handleThumbPointerDown}
            className={`ml-auto mr-[2px] rounded-full cursor-pointer transition-[width,background-color] duration-150 will-change-transform ${
              isExpanded ? 'w-[5.5px]' : isScrolling ? 'w-[4px]' : 'w-[3px]'
            } ${thumbColorClass}`}
          />
        </div>
      )}
    </div>
  );
}
