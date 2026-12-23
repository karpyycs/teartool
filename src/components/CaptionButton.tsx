import type { MouseEvent } from 'react';

interface CaptionButtonProps {
  id: string;
  glyph: string;
  label: string;
  variant?: 'default' | 'close';
  disabled?: boolean;
  onPress?: () => void;
}

export function CaptionButton({
  id,
  glyph,
  label,
  variant = 'default',
  disabled = false,
  onPress,
}: CaptionButtonProps) {
  const isInteractive = !disabled && Boolean(onPress);

  const colorClasses = !isInteractive
    ? 'text-[#525252] cursor-default'
    : variant === 'close'
      ? 'text-[#E5E5E5] hover:bg-[#C42B1C] active:bg-[#C42B1C]/70 cursor-pointer'
      : 'text-[#E5E5E5] hover:bg-white/10 active:bg-white/[0.18] cursor-pointer';

  const handleMouseDown = (event: MouseEvent<HTMLButtonElement>) => {
    // Prevent titlebar window drag from starting when clicking caption controls
    event.stopPropagation();
  };

  return (
    <button
      type="button"
      data-testid={id}
      aria-label={label}
      disabled={!isInteractive}
      onMouseDown={handleMouseDown}
      onClick={isInteractive ? onPress : undefined}
      className={`w-[46px] h-[36px] shrink-0 flex items-center justify-center text-[13px] leading-none select-none transition-colors duration-100 focus-visible:outline-1 focus-visible:outline-white/40 focus-visible:-outline-offset-2 ${colorClasses}`}
    >
      <span aria-hidden="true">{glyph}</span>
    </button>
  );
}
