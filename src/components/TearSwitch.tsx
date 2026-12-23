import { useState } from 'react';

interface TearSwitchProps {
  checked: boolean;
  onChange: (next: boolean) => void;
  ariaLabel?: string;
  testId?: string;
}

/**
 * Darker graphite-toned frosted smoke pill switcher combining a faint cool-blue
 * edge sliver when disabled with a diffused inner ambient blue wash clipped
 * inside the track that glides smoothly to the right side when enabled.
 */
export function TearSwitch({
  checked,
  onChange,
  ariaLabel = 'Toggle option',
  testId,
}: TearSwitchProps) {
  const [toggleCount, setToggleCount] = useState(0);

  return (
    <button
      type="button"
      role="switch"
      aria-checked={checked}
      aria-label={ariaLabel}
      data-testid={testId}
      onClick={(e) => {
        e.stopPropagation();
        setToggleCount((count) => count + 1);
        onChange(!checked);
      }}
      className={`group/sw relative inline-flex items-center shrink-0 w-[40px] h-[22px] p-[2px] rounded-full overflow-hidden cursor-pointer select-none transition-[background-color,box-shadow] duration-200 ease-[cubic-bezier(0.22,1,0.36,1)] focus-visible:outline-1 focus-visible:outline-white/35 focus-visible:outline-offset-2 ${
        checked
          ? 'bg-[#222222] hover:bg-[#2B2B2B] shadow-[inset_0_0_0_1px_rgba(255,255,255,0.19),inset_0_1px_2px_rgba(0,0,0,0.40)]'
          : 'bg-[#141414] hover:bg-[#191919] shadow-[inset_0_0_0_1px_rgba(255,255,255,0.10),inset_1.5px_0_4px_rgba(147,197,253,0.15),inset_0_1px_2px_rgba(0,0,0,0.48)]'
      }`}
    >
      {/* Clipped strictly inside the 1px rim so ambient color lives inside the track, not on the enabled outline */}
      <span
        aria-hidden="true"
        className="pointer-events-none absolute inset-[1px] rounded-full overflow-hidden"
      >
        <span
          style={{
            transform: checked
              ? 'translate3d(8px, 0, 0)'
              : 'translate3d(-12px, 0, 0)',
            transition:
              'transform 240ms cubic-bezier(0.22, 1, 0.36, 1), opacity 240ms cubic-bezier(0.22, 1, 0.36, 1)',
            background:
              'radial-gradient(ellipse at 50% 50%, rgba(96, 165, 250, 0.48) 0%, rgba(59, 130, 246, 0.20) 54%, transparent 82%)',
          }}
          className={`block absolute left-0 top-1/2 -translate-y-1/2 w-[38px] h-[26px] rounded-full blur-[7px] will-change-transform ${
            checked ? 'opacity-[0.35]' : 'opacity-[0.11]'
          }`}
        />
      </span>

      <span
        aria-hidden="true"
        style={{
          transform: checked ? 'translate3d(18px, 0, 0)' : 'translate3d(0, 0, 0)',
          transition: 'transform 200ms cubic-bezier(0.22, 1, 0.36, 1)',
        }}
        className="relative z-10 block w-[18px] h-[18px] will-change-transform"
      >
        <span
          key={toggleCount}
          className={`block w-full h-full rounded-full transition-[background-color,box-shadow] duration-200 ease-[cubic-bezier(0.22,1,0.36,1)] ${
            toggleCount > 0 ? 'tear-switch-glide' : ''
          } ${
            checked
              ? 'bg-[#E5E5E5] group-hover/sw:bg-[#EFEFEF] shadow-[0_0_5px_rgba(255,255,255,0.14),0_1px_3px_rgba(0,0,0,0.45)]'
              : 'bg-[#7E7E7E] group-hover/sw:bg-[#9B9B9B] shadow-[0_1px_3px_rgba(0,0,0,0.45)]'
          }`}
        />
      </span>
    </button>
  );
}
