import {
  forwardRef,
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
  type ButtonHTMLAttributes,
  type MouseEvent,
  type ReactNode,
} from 'react';
import { Check, X } from 'lucide-react';

export type MorphStatus = 'idle' | 'loading' | 'success' | 'error';

export interface MorphStatusButtonProps
  extends Omit<ButtonHTMLAttributes<HTMLButtonElement>, 'onClick'> {
  children?: ReactNode;
  label?: ReactNode;
  loadingLabel?: ReactNode;
  successLabel?: ReactNode;
  errorLabel?: ReactNode;
  idleIcon?: ReactNode;
  loadingIcon?: ReactNode;
  successIcon?: ReactNode;
  errorIcon?: ReactNode;
  status?: MorphStatus;
  resetAfter?: number;
  ambient?: 'red' | 'teal';
  onClick?: (e: MouseEvent<HTMLButtonElement>) => void | Promise<unknown>;
}

const EXIT_MS = 150;

// 288-degree rounded arc spinner matching the GPUI paint_spinner geometry
function SpinnerArc() {
  return (
    <svg
      viewBox="0 0 24 24"
      fill="none"
      aria-hidden="true"
      className="w-[12px] h-[12px] shrink-0 animate-spin"
    >
      <path
        d="M21 12a9 9 0 1 1-6.219-8.56"
        stroke="currentColor"
        strokeWidth="2.5"
        strokeLinecap="round"
        strokeLinejoin="round"
      />
    </svg>
  );
}

export const MorphStatusButton = forwardRef<
  HTMLButtonElement,
  MorphStatusButtonProps
>(function MorphStatusButton(
  {
    children,
    label = 'Save changes',
    loadingLabel = 'Working…',
    successLabel = 'Done',
    errorLabel = 'It broke. Your fault.',
    idleIcon,
    loadingIcon,
    successIcon,
    errorIcon,
    status: controlledStatus,
    resetAfter = 1800,
    ambient,
    onClick,
    disabled,
    className = '',
    type = 'button',
    ...rest
  },
  ref,
) {
  const [internalStatus, setInternalStatus] = useState<MorphStatus>('idle');
  const resetTimerRef = useRef<number | null>(null);
  const swapTimerRef = useRef<number | null>(null);
  const measureRef = useRef<HTMLSpanElement>(null);
  const [contentWidth, setContentWidth] = useState<number | null>(null);
  const mountedRef = useRef(true);

  const isControlled = controlledStatus !== undefined;
  const targetStatus: MorphStatus = isControlled
    ? controlledStatus
    : internalStatus;

  const [shownStatus, setShownStatus] = useState<MorphStatus>(targetStatus);
  const [phase, setPhase] = useState<'in' | 'exiting' | 'entering'>('in');

  useEffect(() => {
    mountedRef.current = true;
    return () => {
      mountedRef.current = false;
      if (resetTimerRef.current !== null) {
        window.clearTimeout(resetTimerRef.current);
      }
      if (swapTimerRef.current !== null) {
        window.clearTimeout(swapTimerRef.current);
      }
    };
  }, []);

  useEffect(() => {
    if (targetStatus === shownStatus) {
      if (phase === 'exiting') {
        if (swapTimerRef.current !== null) {
          window.clearTimeout(swapTimerRef.current);
          swapTimerRef.current = null;
        }
        setPhase('in');
      }
      return;
    }

    const reducedMotion = window.matchMedia(
      '(prefers-reduced-motion: reduce)',
    ).matches;
    if (reducedMotion) {
      setShownStatus(targetStatus);
      setPhase('in');
      return;
    }

    setPhase('exiting');
    if (swapTimerRef.current !== null) {
      window.clearTimeout(swapTimerRef.current);
    }
    swapTimerRef.current = window.setTimeout(() => {
      if (!mountedRef.current) return;
      setShownStatus(targetStatus);
      setPhase('entering');
      window.requestAnimationFrame(() => {
        window.requestAnimationFrame(() => {
          if (!mountedRef.current) return;
          setPhase('in');
        });
      });
    }, EXIT_MS);
  }, [targetStatus, shownStatus, phase]);

  // Measure target state content width so the button hugs its label snugly and morphs width smoothly
  useLayoutEffect(() => {
    const node = measureRef.current;
    if (!node) return;
    const w = Math.ceil(node.getBoundingClientRect().width);
    if (w > 0) setContentWidth(w);
  }, [targetStatus, children, label, loadingLabel, successLabel, errorLabel]);

  const scheduleReset = () => {
    if (resetAfter <= 0 || isControlled) return;
    if (resetTimerRef.current !== null) {
      window.clearTimeout(resetTimerRef.current);
    }
    resetTimerRef.current = window.setTimeout(() => {
      if (mountedRef.current) {
        setInternalStatus('idle');
      }
    }, resetAfter);
  };

  const handleClick = (e: MouseEvent<HTMLButtonElement>) => {
    if (targetStatus === 'loading' || disabled) return;
    if (!onClick) return;

    const result = onClick(e);
    if (
      !isControlled &&
      result &&
      typeof (result as Promise<unknown>).then === 'function'
    ) {
      if (resetTimerRef.current !== null) {
        window.clearTimeout(resetTimerRef.current);
        resetTimerRef.current = null;
      }
      setInternalStatus('loading');
      (result as Promise<unknown>).then(
        () => {
          if (!mountedRef.current) return;
          setInternalStatus('success');
          scheduleReset();
        },
        () => {
          if (!mountedRef.current) return;
          setInternalStatus('error');
          scheduleReset();
        },
      );
    }
  };

  const idleContent = children ?? label;

  const labelFor = (status: MorphStatus): ReactNode => {
    switch (status) {
      case 'idle':
        return idleContent;
      case 'loading':
        return loadingLabel;
      case 'success':
        return successLabel;
      case 'error':
        return errorLabel;
    }
  };

  const iconFor = (status: MorphStatus): ReactNode => {
    switch (status) {
      case 'idle':
        return idleIcon ?? null;
      case 'loading':
        return loadingIcon ?? <SpinnerArc />;
      case 'success':
        return (
          successIcon ?? (
            <Check
              aria-hidden="true"
              className="w-[12px] h-[12px] shrink-0"
              strokeWidth={2.5}
            />
          )
        );
      case 'error':
        return (
          errorIcon ?? (
            <X
              aria-hidden="true"
              className="w-[12px] h-[12px] shrink-0"
              strokeWidth={2.5}
            />
          )
        );
    }
  };

  const isLoading = targetStatus === 'loading';
  const isError = targetStatus === 'error';
  const isSuccess = targetStatus === 'success';
  const isDisabled = disabled || isLoading;

  // 50/50 blend of Matte Glass (#1) and Liquid Rim (#4)
  // Top white glow disabled (original preserved below):
  // const surfaceClass = isError
  //   ? 'bg-[#DC2626]/[0.16] backdrop-blur-[17px] backdrop-saturate-[135%] border border-[#F87171]/[0.30] text-[#FCA5A5] shadow-[inset_0_1px_0_rgba(255,255,255,0.08)] morph-shake'
  //   : isLoading
  //     ? 'bg-gradient-to-b from-white/[0.06] to-white/[0.03] backdrop-blur-[17px] backdrop-saturate-[135%] border border-white/[0.105] text-white/[0.69] shadow-[inset_0_1px_0_rgba(255,255,255,0.075)]'
  //     : isSuccess
  //       ? 'bg-gradient-to-b from-white/[0.07] to-white/[0.035] backdrop-blur-[17px] backdrop-saturate-[135%] border border-white/[0.12] text-white/[0.85] shadow-[inset_0_1px_0_rgba(255,255,255,0.09),inset_0_-1px_0_rgba(255,255,255,0.02)]'
  //       : 'bg-gradient-to-b from-white/[0.085] via-white/[0.05] to-white/[0.04] backdrop-blur-[17px] backdrop-saturate-[135%] border border-white/[0.13] text-white/[0.91] shadow-[inset_0_1px_0_rgba(255,255,255,0.11),inset_0_-1px_0_rgba(255,255,255,0.025),0_3px_10px_-4px_rgba(0,0,0,0.34)] hover:from-white/[0.135] hover:via-white/[0.09] hover:to-white/[0.075] hover:border-white/[0.205] hover:text-white active:scale-[0.97]';
  const surfaceClass = isError
    ? 'bg-[#DC2626]/[0.16] backdrop-blur-[17px] backdrop-saturate-[135%] border border-[#F87171]/[0.30] text-[#FCA5A5] morph-shake'
    : isLoading
      ? 'bg-gradient-to-b from-white/[0.06] to-white/[0.03] backdrop-blur-[17px] backdrop-saturate-[135%] border border-white/[0.105] text-white/[0.69]'
      : isSuccess
        ? 'bg-gradient-to-b from-white/[0.07] to-white/[0.035] backdrop-blur-[17px] backdrop-saturate-[135%] border border-white/[0.12] text-white/[0.85] shadow-[inset_0_-1px_0_rgba(255,255,255,0.02)]'
        : 'bg-gradient-to-b from-white/[0.085] via-white/[0.05] to-white/[0.04] backdrop-blur-[17px] backdrop-saturate-[135%] border border-white/[0.13] text-white/[0.91] shadow-[inset_0_-1px_0_rgba(255,255,255,0.025),0_3px_10px_-4px_rgba(0,0,0,0.34)] hover:from-white/[0.135] hover:via-white/[0.09] hover:to-white/[0.075] hover:border-white/[0.205] hover:text-white active:scale-[0.97]';

  const labelTransform =
    phase === 'exiting'
      ? '-translate-y-[8px] opacity-0'
      : phase === 'entering'
        ? 'translate-y-[8px] opacity-0'
        : 'translate-y-0 opacity-100';

  const labelTransition =
    phase === 'entering'
      ? 'transition-none'
      : 'transition-[transform,opacity] duration-[150ms] ease-in-out';

  const iconTransform =
    phase === 'exiting'
      ? 'scale-[0.4] opacity-0'
      : phase === 'entering'
        ? 'scale-[0.4] opacity-0'
        : 'scale-100 opacity-100';

  const iconTransition =
    phase === 'entering'
      ? 'transition-none'
      : 'transition-[transform,opacity] duration-[260ms] ease-[cubic-bezier(0.34,1.56,0.64,1)]';

  const shownIcon = iconFor(shownStatus);
  const targetIcon = iconFor(targetStatus);

  return (
    <button
      ref={ref}
      type={type}
      disabled={isDisabled}
      aria-busy={isLoading}
      data-status={targetStatus}
      onClick={handleClick}
      className={`relative inline-flex items-center justify-center shrink-0 h-[26px] px-[10.5px] rounded-[8px] text-[11.5px] font-medium tracking-[-0.01em] leading-none overflow-hidden select-none whitespace-nowrap transition-[background,border-color,color,box-shadow,transform] duration-[240ms] ease-[cubic-bezier(0.22,1,0.36,1)] cursor-pointer disabled:cursor-default focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-white/40 focus-visible:ring-offset-1 focus-visible:ring-offset-[#0a0a0a] ${surfaceClass} ${className}`}
      {...rest}
    >
      {/* Optional full-surface living inner ambient wash clipped inside the neutral glass rim */}
      {ambient && !isError && (
        <span
          aria-hidden="true"
          className={`pointer-events-none absolute inset-[1px] rounded-[7px] overflow-hidden ${
            ambient === 'red' ? 'bg-[#EF4444]/[0.11]' : 'bg-[#38BDF8]/[0.09]'
          }`}
        >
          <span
            style={{
              background:
                ambient === 'red'
                  ? 'radial-gradient(ellipse 68% 72% at 50% 50%, rgba(244, 63, 94, 0.48) 0%, rgba(220, 38, 38, 0.18) 54%, transparent 78%)'
                  : 'radial-gradient(ellipse 68% 72% at 50% 50%, rgba(96, 165, 250, 0.42) 0%, rgba(56, 189, 248, 0.16) 54%, transparent 78%)',
            }}
            className="tear-ambient-drift-a block absolute -inset-x-[18%] -inset-y-[45%] blur-[8px]"
          />
          <span
            style={{
              background:
                ambient === 'red'
                  ? 'radial-gradient(ellipse 64% 70% at 50% 50%, rgba(239, 68, 68, 0.42) 0%, rgba(185, 28, 28, 0.16) 56%, transparent 80%)'
                  : 'radial-gradient(ellipse 64% 70% at 50% 50%, rgba(94, 194, 166, 0.40) 0%, rgba(52, 168, 139, 0.15) 56%, transparent 80%)',
            }}
            className="tear-ambient-drift-b block absolute -inset-x-[16%] -inset-y-[42%] blur-[9px]"
          />
        </span>
      )}

      {/* Hidden off-flow sizer for the target state so button width morphs cleanly with zero dead padding */}
      <span
        ref={measureRef}
        aria-hidden="true"
        className="pointer-events-none invisible absolute inline-flex items-center gap-[5px] whitespace-nowrap"
      >
        {targetIcon && <span className="w-[12px] h-[12px] shrink-0" />}
        <span>{labelFor(targetStatus)}</span>
      </span>

      {/* Smoothly animated width wrapper */}
      <span
        style={contentWidth !== null ? { width: `${contentWidth}px` } : undefined}
        className="relative z-10 inline-flex items-center justify-center gap-[5px] transition-[width] duration-[260ms] ease-[cubic-bezier(0.22,1,0.36,1)]"
      >
        {shownIcon && (
          <span
            className={`inline-flex items-center justify-center shrink-0 ${iconTransition} ${iconTransform}`}
          >
            {shownIcon}
          </span>
        )}
        <span className={`inline-block ${labelTransition} ${labelTransform}`}>
          {labelFor(shownStatus)}
        </span>
      </span>
    </button>
  );
});
