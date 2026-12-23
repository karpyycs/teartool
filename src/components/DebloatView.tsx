import {
  useEffect,
  useMemo,
  useRef,
  useState,
  type MouseEvent as ReactMouseEvent,
} from 'react';
import {
  ArrowUpDown,
  Check,
  ChevronDown,
  RotateCw,
  Search,
  Trash2,
  Wand2,
  X,
} from 'lucide-react';
import { MorphStatusButton } from './MorphStatusButton';
import { TearScrollArea } from './TearScrollArea';
import {
  formatAppSize,
  type AppCategory,
  type InstalledApp,
} from './debloatApps';

export type DebloatSortOption =
  | 'name-asc'
  | 'name-desc'
  | 'size-desc'
  | 'size-asc'
  | 'date-desc';

const DEBLOAT_SORT_OPTIONS: ReadonlyArray<{
  id: DebloatSortOption;
  label: string;
}> = [
  { id: 'name-asc', label: 'Name A–Z' },
  { id: 'name-desc', label: 'Name Z–A' },
  { id: 'size-desc', label: 'Largest First' },
  { id: 'size-asc', label: 'Smallest First' },
  { id: 'date-desc', label: 'Newest First' },
];

function DebloatSortIcon({
  id,
  className,
}: {
  id: DebloatSortOption;
  className?: string;
}) {
  if (id === 'name-asc') {
    return (
      <svg viewBox="0 0 16 16" fill="none" aria-hidden="true" className={className}>
        <path d="M4.25 3.5v9M2 10.25 4.25 12.5 6.5 10.25" stroke="currentColor" strokeWidth="1.55" strokeLinecap="round" strokeLinejoin="round" />
        <line x1="8.75" y1="4.5" x2="11" y2="4.5" stroke="currentColor" strokeWidth="1.65" strokeLinecap="round" />
        <line x1="8.75" y1="8" x2="12.5" y2="8" stroke="currentColor" strokeWidth="1.65" strokeLinecap="round" />
        <line x1="8.75" y1="11.5" x2="14" y2="11.5" stroke="currentColor" strokeWidth="1.65" strokeLinecap="round" />
      </svg>
    );
  }
  if (id === 'name-desc') {
    return (
      <svg viewBox="0 0 16 16" fill="none" aria-hidden="true" className={className}>
        <path d="M4.25 12.5v-9M2 5.75 4.25 3.5 6.5 5.75" stroke="currentColor" strokeWidth="1.55" strokeLinecap="round" strokeLinejoin="round" />
        <line x1="8.75" y1="4.5" x2="14" y2="4.5" stroke="currentColor" strokeWidth="1.65" strokeLinecap="round" />
        <line x1="8.75" y1="8" x2="12.5" y2="8" stroke="currentColor" strokeWidth="1.65" strokeLinecap="round" />
        <line x1="8.75" y1="11.5" x2="11" y2="11.5" stroke="currentColor" strokeWidth="1.65" strokeLinecap="round" />
      </svg>
    );
  }
  if (id === 'size-desc') {
    return (
      <svg viewBox="0 0 16 16" fill="none" aria-hidden="true" className={className}>
        <line x1="2.5" y1="4.5" x2="13.5" y2="4.5" stroke="currentColor" strokeWidth="1.65" strokeLinecap="round" />
        <line x1="2.5" y1="8" x2="10.5" y2="8" stroke="currentColor" strokeWidth="1.65" strokeLinecap="round" />
        <line x1="2.5" y1="11.5" x2="7.5" y2="11.5" stroke="currentColor" strokeWidth="1.65" strokeLinecap="round" />
      </svg>
    );
  }
  if (id === 'size-asc') {
    return (
      <svg viewBox="0 0 16 16" fill="none" aria-hidden="true" className={className}>
        <line x1="2.5" y1="4.5" x2="7.5" y2="4.5" stroke="currentColor" strokeWidth="1.65" strokeLinecap="round" />
        <line x1="2.5" y1="8" x2="10.5" y2="8" stroke="currentColor" strokeWidth="1.65" strokeLinecap="round" />
        <line x1="2.5" y1="11.5" x2="13.5" y2="11.5" stroke="currentColor" strokeWidth="1.65" strokeLinecap="round" />
      </svg>
    );
  }
  return (
    <svg viewBox="0 0 16 16" fill="none" aria-hidden="true" className={className}>
      <circle cx="8" cy="8" r="5.5" stroke="currentColor" strokeWidth="1.5" />
      <path d="M8 5.2v3l2 1.2" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round" />
    </svg>
  );
}

function AppRowIcon({
  app,
  selected = false,
}: {
  app: InstalledApp;
  selected?: boolean;
}) {
  const glyphContent = (() => {
    switch (app.glyph) {
      case '7z':
        return (
          <span className="text-[10.5px] font-bold tracking-[-0.04em] text-white/[0.92]">
            7z
          </span>
        );
      case 'brave':
        return (
          <svg viewBox="0 0 20 20" fill="none" aria-hidden="true" className="w-[15px] h-[15px]">
            <path
              d="M10 2.6 15.6 5.1 14.5 13.1 10 17.4 5.5 13.1 4.4 5.1 10 2.6Z"
              fill={app.tint}
              fillOpacity="0.22"
              stroke={app.tint}
              strokeWidth="1.4"
              strokeLinejoin="round"
            />
            <path
              d="M7.6 8.3 10 9.6l2.4-1.3-.6 3.7L10 13.5 8.2 12l-.6-3.7Z"
              fill={app.tint}
            />
          </svg>
        );
      case 'cs2':
        return (
          <span
            style={{ color: app.tint }}
            className="text-[10px] font-bold tracking-[-0.03em]"
          >
            CS2
          </span>
        );
      case 'git':
        return (
          <svg viewBox="0 0 20 20" fill="none" aria-hidden="true" className="w-[15px] h-[15px]">
            <circle cx="6.5" cy="5.5" r="1.8" stroke={app.tint} strokeWidth="1.5" />
            <circle cx="13.5" cy="8.5" r="1.8" stroke={app.tint} strokeWidth="1.5" />
            <circle cx="6.5" cy="14.5" r="1.8" stroke={app.tint} strokeWidth="1.5" />
            <path d="M6.5 7.3v5.4M8.3 6.2l3.4 1.6" stroke={app.tint} strokeWidth="1.5" strokeLinecap="round" />
          </svg>
        );
      case 'obs':
        return (
          <svg viewBox="0 0 20 20" fill="none" aria-hidden="true" className="w-[15px] h-[15px]">
            <circle cx="10" cy="10" r="6.2" stroke="currentColor" strokeOpacity="0.72" strokeWidth="1.4" />
            <path d="M10 5.5a3.5 3.5 0 0 1 2.9 5.4M12.9 10.9a3.5 3.5 0 0 1-5.8 0M7.1 10.9a3.5 3.5 0 0 1 2.9-5.4" stroke="currentColor" strokeOpacity="0.88" strokeWidth="1.35" strokeLinecap="round" />
          </svg>
        );
      case 'discord':
        return (
          <svg viewBox="0 0 20 20" fill="none" aria-hidden="true" className="w-[15px] h-[15px]">
            <path
              d="M5.2 6.2c1.4-.9 3.1-1.2 4.8-1.2s3.4.3 4.8 1.2c.9 2.2 1.3 4.6 1 7.1-1.3 1-2.8 1.6-4.4 1.9l-.8-1.3c-.4.1-.8.1-1.2 0l-.8 1.3c-1.6-.3-3.1-.9-4.4-1.9-.3-2.5.1-4.9 1-7.1Z"
              fill={app.tint}
              fillOpacity="0.22"
              stroke={app.tint}
              strokeWidth="1.3"
              strokeLinejoin="round"
            />
            <circle cx="8" cy="10.2" r="1" fill={app.tint} />
            <circle cx="12" cy="10.2" r="1" fill={app.tint} />
          </svg>
        );
      case 'spotify':
        return (
          <svg viewBox="0 0 20 20" fill="none" aria-hidden="true" className="w-[15px] h-[15px]">
            <circle cx="10" cy="10" r="6.4" fill={app.tint} fillOpacity="0.16" stroke={app.tint} strokeWidth="1.3" />
            <path d="M6.8 8.3c2.1-.6 4.6-.4 6.5.6M7.4 10.7c1.7-.4 3.6-.3 5.1.5M8 13c1.3-.3 2.7-.2 3.8.4" stroke={app.tint} strokeWidth="1.3" strokeLinecap="round" />
          </svg>
        );
      case 'steam':
        return (
          <svg viewBox="0 0 20 20" fill="none" aria-hidden="true" className="w-[15px] h-[15px]">
            <circle cx="12.5" cy="7.5" r="2.7" stroke={app.tint} strokeWidth="1.4" />
            <circle cx="7.2" cy="13" r="2.1" stroke={app.tint} strokeWidth="1.4" />
            <path d="M9 11.7 10.8 9.6" stroke={app.tint} strokeWidth="1.5" strokeLinecap="round" />
          </svg>
        );
      case 'onedrive':
        return (
          <svg viewBox="0 0 20 20" fill="none" aria-hidden="true" className="w-[15px] h-[15px]">
            <path
              d="M6.4 14.2h7.6a2.6 2.6 0 0 0 .5-5.1A4 4 0 0 0 6.9 8.2a3 3 0 0 0-.5 6Z"
              fill={app.tint}
              fillOpacity="0.22"
              stroke={app.tint}
              strokeWidth="1.35"
              strokeLinejoin="round"
            />
          </svg>
        );
      case 'xbox':
        return (
          <svg viewBox="0 0 20 20" fill="none" aria-hidden="true" className="w-[15px] h-[15px]">
            <circle cx="10" cy="10" r="6.2" fill={app.tint} fillOpacity="0.16" stroke={app.tint} strokeWidth="1.35" />
            <path d="M6.6 6.8c2.2 1.8 4.6 4.2 6.8 6.8M13.4 6.8c-2.2 1.8-4.6 4.2-6.8 6.8" stroke={app.tint} strokeWidth="1.35" strokeLinecap="round" />
          </svg>
        );
      case 'copilot':
        return (
          <svg viewBox="0 0 20 20" fill="none" aria-hidden="true" className="w-[15px] h-[15px]">
            <rect x="4.2" y="6.2" width="11.6" height="7.6" rx="3.8" fill={app.tint} fillOpacity="0.18" stroke={app.tint} strokeWidth="1.35" />
            <path d="M8.1 9.1v1.8M11.9 9.1v1.8" stroke={app.tint} strokeWidth="1.5" strokeLinecap="round" />
          </svg>
        );
      case 'clipchamp':
        return (
          <svg viewBox="0 0 20 20" fill="none" aria-hidden="true" className="w-[15px] h-[15px]">
            <rect x="4.5" y="5.5" width="11" height="9" rx="2.2" fill={app.tint} fillOpacity="0.18" stroke={app.tint} strokeWidth="1.35" />
            <path d="M8.8 8.2 12.2 10l-3.4 1.8V8.2Z" fill={app.tint} />
          </svg>
        );
      case 'weather':
        return (
          <svg viewBox="0 0 20 20" fill="none" aria-hidden="true" className="w-[15px] h-[15px]">
            <circle cx="10" cy="10" r="3" fill={app.tint} fillOpacity="0.28" stroke={app.tint} strokeWidth="1.35" />
            <path d="M10 4.2v1.3M10 14.5v1.3M4.2 10h1.3M14.5 10h1.3M6 6l.9.9M13.1 13.1l.9.9M14 6l-.9.9M6.9 13.1l-.9.9" stroke={app.tint} strokeWidth="1.3" strokeLinecap="round" />
          </svg>
        );
      case 'teams':
        return (
          <span
            style={{ color: app.tint }}
            className="text-[11px] font-bold leading-none"
          >
            T
          </span>
        );
      case 'solitaire':
        return (
          <svg viewBox="0 0 20 20" fill="none" aria-hidden="true" className="w-[14px] h-[14px]">
            <path
              d="M10 3.8 14.8 10 10 16.2 5.2 10 10 3.8Z"
              fill={app.tint}
              fillOpacity="0.24"
              stroke={app.tint}
              strokeWidth="1.35"
              strokeLinejoin="round"
            />
          </svg>
        );
      case 'mail':
        return (
          <svg viewBox="0 0 20 20" fill="none" aria-hidden="true" className="w-[15px] h-[15px]">
            <rect x="4.2" y="5.8" width="11.6" height="8.4" rx="1.8" fill={app.tint} fillOpacity="0.16" stroke={app.tint} strokeWidth="1.3" />
            <path d="M5 7 10 10.6 15 7" stroke={app.tint} strokeWidth="1.3" strokeLinecap="round" strokeLinejoin="round" />
          </svg>
        );
      case 'news':
        return (
          <svg viewBox="0 0 20 20" fill="none" aria-hidden="true" className="w-[15px] h-[15px]">
            <rect x="4.5" y="4.8" width="11" height="10.4" rx="1.8" fill={app.tint} fillOpacity="0.16" stroke={app.tint} strokeWidth="1.3" />
            <path d="M7.2 8h5.6M7.2 10.5h5.6M7.2 13h3.4" stroke={app.tint} strokeWidth="1.3" strokeLinecap="round" />
          </svg>
        );
      case 'phone':
        return (
          <svg viewBox="0 0 20 20" fill="none" aria-hidden="true" className="w-[15px] h-[15px]">
            <rect x="6.3" y="3.8" width="7.4" height="12.4" rx="1.8" fill={app.tint} fillOpacity="0.16" stroke={app.tint} strokeWidth="1.3" />
            <line x1="9" y1="13.8" x2="11" y2="13.8" stroke={app.tint} strokeWidth="1.4" strokeLinecap="round" />
          </svg>
        );
      default:
        return (
          <span
            style={{ color: app.tint }}
            className="text-[11.5px] font-semibold leading-none opacity-85"
          >
            {app.monogram ?? app.name.charAt(0).toUpperCase()}
          </span>
        );
    }
  })();

  return (
    <div
      aria-hidden="true"
      className={`w-[28px] h-[28px] rounded-[7px] flex items-center justify-center shrink-0 select-none transition-[background-color,border-color] duration-150 ${
        selected
          ? 'bg-white/[0.08] border border-white/[0.14]'
          : 'bg-white/[0.045] border border-white/[0.075] group-hover:border-white/[0.11]'
      }`}
    >
      {glyphContent}
    </div>
  );
}

function TearCheckbox({
  checked,
  indeterminate = false,
  onChange,
  ariaLabel,
  testId,
}: {
  checked: boolean;
  indeterminate?: boolean;
  onChange: (e: ReactMouseEvent<HTMLButtonElement>) => void;
  ariaLabel: string;
  testId?: string;
}) {
  const active = checked || indeterminate;
  return (
    <button
      type="button"
      role="checkbox"
      aria-checked={indeterminate ? 'mixed' : checked}
      aria-label={ariaLabel}
      data-testid={testId}
      onClick={(e) => {
        e.stopPropagation();
        onChange(e);
      }}
      className={`relative w-[16px] h-[16px] rounded-[5px] flex items-center justify-center shrink-0 cursor-pointer backdrop-blur-[10px] transition-[background,border-color,box-shadow,transform] duration-150 ease-[cubic-bezier(0.22,1,0.36,1)] active:scale-[0.90] focus-visible:outline-1 focus-visible:outline-white/40 focus-visible:outline-offset-2 ${
        active
          ? 'bg-gradient-to-br from-white/[0.28] via-white/[0.13] to-white/[0.06] border border-white/[0.28] text-white shadow-[inset_0_1px_1px_rgba(255,255,255,0.34),inset_0_-1px_1px_rgba(0,0,0,0.30),0_2px_8px_rgba(0,0,0,0.45)]'
          : 'bg-gradient-to-br from-white/[0.055] to-white/[0.015] border border-white/[0.13] group-hover:from-white/[0.09] group-hover:border-white/[0.23] hover:from-white/[0.11] hover:border-white/[0.28] shadow-[inset_0_1px_0.5px_rgba(255,255,255,0.09),inset_0_-1px_1px_rgba(0,0,0,0.48)] text-transparent'
      }`}
    >
      {indeterminate ? (
        <svg
          viewBox="0 0 12 12"
          fill="none"
          aria-hidden="true"
          style={{ filter: 'drop-shadow(0 1px 2px rgba(0,0,0,0.45))' }}
          className="w-[10px] h-[10px]"
        >
          <path
            d="M2.8 6h6.4"
            stroke="currentColor"
            strokeWidth="2.15"
            strokeLinecap="round"
          />
        </svg>
      ) : (
        <svg
          viewBox="0 0 12 12"
          fill="none"
          aria-hidden="true"
          style={{ filter: 'drop-shadow(0 1px 2px rgba(0,0,0,0.45))' }}
          className={`w-[10.5px] h-[10.5px] transition-[transform,opacity] duration-150 ease-[cubic-bezier(0.22,1,0.36,1)] ${
            checked ? 'scale-100 opacity-100' : 'scale-75 opacity-0'
          }`}
        >
          <path
            d="M2.2 6.3 4.8 8.9 9.8 3.4"
            stroke="currentColor"
            strokeWidth="2.2"
            strokeLinecap="round"
            strokeLinejoin="round"
          />
        </svg>
      )}
    </button>
  );
}

interface DebloatToolbarProps {
  query: string;
  onQueryChange: (next: string) => void;
  sort: DebloatSortOption;
  onSortChange: (next: DebloatSortOption) => void;
  refreshing: boolean;
  onRefresh: () => void;
}

/**
 * Floating frosted-glass toolbar matching GeneralToolbar inside TearWindow's titlebar.
 */
export function DebloatToolbar({
  query,
  onQueryChange,
  sort,
  onSortChange,
  refreshing,
  onRefresh,
}: DebloatToolbarProps) {
  const [sortOpen, setSortOpen] = useState(false);
  const sortMenuRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!sortOpen) return;
    const handlePointerDown = (event: MouseEvent) => {
      if (
        sortMenuRef.current &&
        !sortMenuRef.current.contains(event.target as Node)
      ) {
        setSortOpen(false);
      }
    };
    const handleKeyDown = (event: KeyboardEvent) => {
      if (event.key === 'Escape') setSortOpen(false);
    };
    window.addEventListener('mousedown', handlePointerDown);
    window.addEventListener('keydown', handleKeyDown);
    return () => {
      window.removeEventListener('mousedown', handlePointerDown);
      window.removeEventListener('keydown', handleKeyDown);
    };
  }, [sortOpen]);

  const activeSortLabel =
    DEBLOAT_SORT_OPTIONS.find((opt) => opt.id === sort)?.label ?? 'Name A–Z';

  return (
    <div
      data-testid="debloat-toolbar"
      onPointerDown={(e) => e.stopPropagation()}
      className="tear-enter flex items-center gap-[8px] pl-[18px] pr-[10px] flex-1 min-w-0"
    >
      {/* 34px frosted-glass search field */}
      <div className="relative flex-1 min-w-0">
        <Search
          aria-hidden="true"
          strokeWidth={2.35}
          className="pointer-events-none absolute left-[11px] top-1/2 -translate-y-1/2 w-[14px] h-[14px] text-white/[0.58]"
        />
        <input
          type="text"
          value={query}
          onChange={(e) => onQueryChange(e.target.value)}
          placeholder="Search apps…"
          aria-label="Search installed apps"
          data-testid="debloat-search-input"
          className="w-full h-[34px] pl-[33px] pr-[30px] rounded-[9px] bg-[#101010]/[0.62] backdrop-blur-[24px] backdrop-saturate-[160%] border border-white/[0.09] text-[12.5px] font-medium text-white placeholder:text-white/[0.38] placeholder:font-normal outline-none transition-[border-color,box-shadow] duration-150 hover:border-white/[0.14] focus:border-white/[0.22]"
        />
        {query && (
          <button
            type="button"
            onClick={() => onQueryChange('')}
            aria-label="Clear search"
            className="absolute right-[6px] top-1/2 -translate-y-1/2 w-[20px] h-[20px] rounded-[5px] flex items-center justify-center text-white/[0.55] hover:text-white hover:bg-white/[0.10] cursor-pointer transition-colors"
          >
            <X className="w-[12px] h-[12px]" strokeWidth={2.45} />
          </button>
        )}
      </div>

      {/* Unified expanding frosted-glass Sort menu */}
      <div ref={sortMenuRef} className="relative h-[34px] w-[148px] shrink-0">
        <div
          className={`absolute inset-x-0 top-0 z-40 rounded-[9px] overflow-hidden bg-[#101010]/[0.62] backdrop-blur-[24px] backdrop-saturate-[160%] border transition-[border-color,box-shadow] duration-200 ${
            sortOpen
              ? 'border-white/[0.13] shadow-[0_20px_44px_rgba(0,0,0,0.68)]'
              : 'border-white/[0.09] hover:border-white/[0.14]'
          }`}
        >
          <button
            type="button"
            aria-haspopup="listbox"
            aria-expanded={sortOpen}
            aria-label="Sort installed apps"
            data-testid="debloat-sort-button"
            onClick={() => setSortOpen((open) => !open)}
            className="w-full h-[32px] px-[11px] flex items-center justify-between gap-[8px] bg-transparent text-[12.5px] font-medium text-white/[0.84] hover:text-white cursor-pointer transition-colors"
          >
            <span className="inline-flex items-center gap-[7px] min-w-0">
              <ArrowUpDown
                aria-hidden="true"
                strokeWidth={2.3}
                className="w-[13.5px] h-[13.5px] text-white/[0.64] shrink-0"
              />
              <span className="whitespace-nowrap truncate">{activeSortLabel}</span>
            </span>
            <ChevronDown
              aria-hidden="true"
              strokeWidth={2.45}
              className={`w-[12.5px] h-[12.5px] text-white/[0.52] shrink-0 transition-transform duration-200 ${
                sortOpen ? 'rotate-180' : ''
              }`}
            />
          </button>

          <div
            role="listbox"
            aria-label="Sort options"
            data-testid="debloat-sort-menu"
            style={{
              gridTemplateRows: sortOpen ? '1fr' : '0fr',
              transition:
                'grid-template-rows 200ms cubic-bezier(0.22, 1, 0.36, 1)',
            }}
            className="grid"
          >
            <div className="overflow-hidden">
              <div className="w-full h-px bg-white/[0.06]" />
              <div className="py-[4px] flex flex-col">
                {DEBLOAT_SORT_OPTIONS.map((opt) => {
                  const active = opt.id === sort;
                  return (
                    <button
                      key={opt.id}
                      type="button"
                      role="option"
                      aria-selected={active}
                      tabIndex={sortOpen ? 0 : -1}
                      onClick={() => {
                        onSortChange(opt.id);
                        setSortOpen(false);
                      }}
                      className={`group w-full h-[31px] px-[11px] flex items-center justify-between gap-[8px] text-[12px] cursor-pointer transition-colors duration-100 ${
                        active
                          ? 'bg-white/[0.05] text-white font-medium'
                          : 'bg-transparent text-white/[0.56] hover:bg-white/[0.035] hover:text-white'
                      }`}
                    >
                      <span className="inline-flex items-center gap-[9px] min-w-0">
                        <DebloatSortIcon
                          id={opt.id}
                          className={`w-[14.5px] h-[14.5px] shrink-0 transition-colors duration-100 ${
                            active
                              ? 'text-white'
                              : 'text-white/[0.46] group-hover:text-white'
                          }`}
                        />
                        <span className="whitespace-nowrap truncate">
                          {opt.label}
                        </span>
                      </span>
                      {active && (
                        <Check
                          aria-hidden="true"
                          strokeWidth={2.6}
                          className="w-[12px] h-[12px] text-white shrink-0"
                        />
                      )}
                    </button>
                  );
                })}
              </div>
            </div>
          </div>
        </div>
      </div>

      {/* Compact frosted Refresh button */}
      <button
        type="button"
        onClick={onRefresh}
        disabled={refreshing}
        aria-label="Refresh installed apps"
        title="Refresh list"
        data-testid="debloat-refresh-button"
        className="w-[34px] h-[34px] shrink-0 rounded-[9px] bg-[#101010]/[0.62] backdrop-blur-[24px] backdrop-saturate-[160%] border border-white/[0.09] hover:border-white/[0.15] text-white/[0.66] hover:text-white flex items-center justify-center cursor-pointer transition-[border-color,color,transform] duration-150 active:scale-[0.95] disabled:cursor-default focus-visible:outline-1 focus-visible:outline-white/35"
      >
        <RotateCw
          aria-hidden="true"
          strokeWidth={2.2}
          className={`w-[13.5px] h-[13.5px] ${refreshing ? 'animate-spin' : ''}`}
        />
      </button>
    </div>
  );
}

interface DebloatViewProps {
  apps: readonly InstalledApp[];
  query: string;
  sort: DebloatSortOption;
  refreshing: boolean;
  onSortChange: (next: DebloatSortOption) => void;
  onClearQuery: () => void;
  onUninstallApps: (ids: readonly string[]) => void;
  onRestoreApps: () => void;
}

export function DebloatView({
  apps,
  query,
  sort,
  refreshing,
  onSortChange,
  onClearQuery,
  onUninstallApps,
  onRestoreApps,
}: DebloatViewProps) {
  const [category, setCategory] = useState<AppCategory>('desktop');
  const [selectedIds, setSelectedIds] = useState<Set<string>>(() => new Set());
  const [autoDebloatLabel, setAutoDebloatLabel] = useState('Selected');
  const lastClickedIndexRef = useRef<number | null>(null);

  const desktopCount = useMemo(
    () => apps.filter((a) => a.category === 'desktop').length,
    [apps],
  );
  const storeCount = useMemo(
    () => apps.filter((a) => a.category === 'store').length,
    [apps],
  );

  // Drop any stale selections if an app was removed
  useEffect(() => {
    const validIds = new Set(apps.map((a) => a.id));
    setSelectedIds((prev) => {
      let changed = false;
      const next = new Set<string>();
      for (const id of prev) {
        if (validIds.has(id)) {
          next.add(id);
        } else {
          changed = true;
        }
      }
      return changed ? next : prev;
    });
  }, [apps]);

  const visibleApps = useMemo(() => {
    const trimmed = query.trim().toLowerCase();
    const list = apps.filter((app) => {
      if (app.category !== category) return false;
      if (!trimmed) return true;
      return (
        app.name.toLowerCase().includes(trimmed) ||
        app.version.toLowerCase().includes(trimmed)
      );
    });

    const sorted = [...list];
    if (sort === 'name-asc') {
      sorted.sort((a, b) => a.name.localeCompare(b.name));
    } else if (sort === 'name-desc') {
      sorted.sort((a, b) => b.name.localeCompare(a.name));
    } else if (sort === 'size-desc') {
      sorted.sort(
        (a, b) =>
          (b.sizeMb ?? -1) - (a.sizeMb ?? -1) || a.name.localeCompare(b.name),
      );
    } else if (sort === 'size-asc') {
      sorted.sort(
        (a, b) =>
          (a.sizeMb ?? Number.POSITIVE_INFINITY) -
            (b.sizeMb ?? Number.POSITIVE_INFINITY) ||
          a.name.localeCompare(b.name),
      );
    } else if (sort === 'date-desc') {
      sorted.sort((a, b) => {
        const da = a.installedOn ?? '';
        const db = b.installedOn ?? '';
        return db.localeCompare(da) || a.name.localeCompare(b.name);
      });
    }
    return sorted;
  }, [apps, category, query, sort]);

  const selectedInCategory = useMemo(
    () => apps.filter((a) => a.category === category && selectedIds.has(a.id)),
    [apps, category, selectedIds],
  );

  const selectedVisibleCount = useMemo(
    () => visibleApps.filter((a) => selectedIds.has(a.id)).length,
    [visibleApps, selectedIds],
  );

  const allVisibleSelected =
    visibleApps.length > 0 && selectedVisibleCount === visibleApps.length;
  const someVisibleSelected =
    selectedVisibleCount > 0 && selectedVisibleCount < visibleApps.length;

  const selectedTotalMb = useMemo(
    () =>
      selectedInCategory.reduce(
        (sum, app) => sum + (app.sizeMb ?? 0),
        0,
      ),
    [selectedInCategory],
  );

  const toggleRow = (index: number, shiftKey: boolean) => {
    const target = visibleApps[index];
    if (!target) return;

    setSelectedIds((prev) => {
      const next = new Set(prev);
      if (shiftKey && lastClickedIndexRef.current !== null) {
        const start = Math.min(lastClickedIndexRef.current, index);
        const end = Math.max(lastClickedIndexRef.current, index);
        const shouldSelect = !prev.has(target.id);
        for (let i = start; i <= end; i++) {
          const item = visibleApps[i];
          if (!item) continue;
          if (shouldSelect) next.add(item.id);
          else next.delete(item.id);
        }
      } else {
        if (next.has(target.id)) next.delete(target.id);
        else next.add(target.id);
      }
      return next;
    });
    lastClickedIndexRef.current = index;
  };

  const toggleAllVisible = () => {
    setSelectedIds((prev) => {
      const next = new Set(prev);
      if (allVisibleSelected) {
        for (const app of visibleApps) next.delete(app.id);
      } else {
        for (const app of visibleApps) next.add(app.id);
      }
      return next;
    });
  };

  const clearCategorySelection = () => {
    setSelectedIds((prev) => {
      const next = new Set(prev);
      for (const app of selectedInCategory) next.delete(app.id);
      return next;
    });
  };

  const handleAutoDebloat = async () => {
    await new Promise((resolve) => window.setTimeout(resolve, 420));

    // Prefer safe bloatware in current tab; if none left here, check the other tab
    let targetCategory: AppCategory = category;
    let bloatApps = apps.filter(
      (a) => a.category === category && a.recommendedBloat,
    );

    if (bloatApps.length === 0) {
      const otherCategory: AppCategory =
        category === 'desktop' ? 'store' : 'desktop';
      const otherBloat = apps.filter(
        (a) => a.category === otherCategory && a.recommendedBloat,
      );
      if (otherBloat.length > 0) {
        targetCategory = otherCategory;
        bloatApps = otherBloat;
      }
    }

    if (bloatApps.length === 0) {
      setAutoDebloatLabel('All Clean');
      return;
    }

    if (targetCategory !== category) {
      setCategory(targetCategory);
      lastClickedIndexRef.current = null;
    }

    setSelectedIds((prev) => {
      const next = new Set(prev);
      for (const app of bloatApps) next.add(app.id);
      return next;
    });
    setAutoDebloatLabel(`${bloatApps.length} Selected`);
  };

  const handleUninstallSelected = async () => {
    if (selectedInCategory.length === 0) return;
    const idsToRemove = selectedInCategory.map((a) => a.id);
    await new Promise((resolve) => window.setTimeout(resolve, 520));
    onUninstallApps(idsToRemove);
    lastClickedIndexRef.current = null;
  };

  const handleColumnSort = (column: 'name' | 'size' | 'date') => {
    if (column === 'name') {
      onSortChange(sort === 'name-asc' ? 'name-desc' : 'name-asc');
    } else if (column === 'size') {
      onSortChange(sort === 'size-desc' ? 'size-asc' : 'size-desc');
    } else {
      onSortChange('date-desc');
    }
  };

  return (
    <TearScrollArea
      testId="debloat-view"
      topInset={54}
      bottomInset={10}
      className="px-[18px] flex flex-col"
    >
      {/* Controls row beneath floating titlebar */}
      <div className="tear-enter relative z-10 pt-[62px] pb-[11px] flex items-center justify-between gap-[10px] shrink-0">
        {/* Liquid-sliding segmented switch for Desktop apps / Store apps */}
        <div
          role="tablist"
          aria-label="Application source"
          className="relative inline-grid grid-cols-2 p-[3px] rounded-[9px] bg-[#0D0D0D] border border-white/[0.08] shrink-0"
        >
          <span
            aria-hidden="true"
            style={{
              transform:
                category === 'desktop'
                  ? 'translate3d(0, 0, 0)'
                  : 'translate3d(100%, 0, 0)',
              transition:
                'transform 240ms cubic-bezier(0.22, 1, 0.36, 1)',
            }}
            className="pointer-events-none absolute top-[3px] bottom-[3px] left-[3px] w-[calc(50%-3px)] rounded-[6.5px] bg-white/[0.09] border border-white/[0.08] will-change-transform"
          />
          <button
            type="button"
            role="tab"
            aria-selected={category === 'desktop'}
            data-testid="debloat-tab-desktop"
            onClick={() => {
              setCategory('desktop');
              lastClickedIndexRef.current = null;
            }}
            className={`relative z-10 h-[26px] px-[12px] rounded-[6.5px] inline-flex items-center justify-center gap-[6px] text-[12px] font-medium whitespace-nowrap cursor-pointer transition-colors duration-150 ${
              category === 'desktop'
                ? 'text-white/[0.94]'
                : 'text-white/[0.48] hover:text-white/[0.78]'
            }`}
          >
            <span>Desktop apps</span>
            <span className="text-[11px] font-normal text-white/[0.34] tabular-nums">
              {desktopCount}
            </span>
          </button>
          <button
            type="button"
            role="tab"
            aria-selected={category === 'store'}
            data-testid="debloat-tab-store"
            onClick={() => {
              setCategory('store');
              lastClickedIndexRef.current = null;
            }}
            className={`relative z-10 h-[26px] px-[12px] rounded-[6.5px] inline-flex items-center justify-center gap-[6px] text-[12px] font-medium whitespace-nowrap cursor-pointer transition-colors duration-150 ${
              category === 'store'
                ? 'text-white/[0.94]'
                : 'text-white/[0.48] hover:text-white/[0.78]'
            }`}
          >
            <span>Store apps</span>
            <span className="text-[11px] font-normal text-white/[0.34] tabular-nums">
              {storeCount}
            </span>
          </button>
        </div>

        {/* Unlocked Tear-native actions: Auto Debloat & Uninstall */}
        <div className="flex items-center gap-[8px] shrink-0">
          <MorphStatusButton
            data-testid="debloat-auto-button"
            label="Auto Debloat"
            loadingLabel="Scanning…"
            successLabel={autoDebloatLabel}
            resetAfter={1600}
            idleIcon={
              <Wand2
                aria-hidden="true"
                className="w-[12px] h-[12px] shrink-0 text-white/[0.76]"
                strokeWidth={2.15}
              />
            }
            onClick={handleAutoDebloat}
            className="!h-[32px] !px-[12px] !rounded-[8px] !text-[12px] !shadow-[inset_0_1px_0.5px_rgba(255,255,255,0.14),0_4px_12px_rgba(0,0,0,0.40)]"
          />

          <MorphStatusButton
            data-testid="debloat-uninstall-button"
            ambient={selectedInCategory.length > 0 ? 'red' : undefined}
            label={
              selectedInCategory.length > 0 ? (
                <span className="inline-flex items-center gap-[6px]">
                  <span>Uninstall</span>
                  <span className="text-[11px] font-medium text-white/[0.60] tabular-nums">
                    {selectedInCategory.length}
                  </span>
                </span>
              ) : (
                'Uninstall'
              )
            }
            loadingLabel="Removing…"
            successLabel="Removed"
            resetAfter={1400}
            disabled={selectedInCategory.length === 0}
            idleIcon={
              <Trash2
                aria-hidden="true"
                className={`w-[12px] h-[12px] shrink-0 transition-colors duration-150 ${
                  selectedInCategory.length > 0
                    ? 'text-white/[0.84]'
                    : 'text-white/[0.34]'
                }`}
                strokeWidth={2.15}
              />
            }
            onClick={handleUninstallSelected}
            className={`!h-[32px] !px-[12px] !rounded-[8px] !text-[12px] tabular-nums ${
              selectedInCategory.length > 0
                ? '!border-white/[0.16] hover:!border-white/[0.26] !shadow-[inset_0_1px_0.5px_rgba(255,255,255,0.16),0_4px_14px_rgba(0,0,0,0.45)]'
                : '!bg-white/[0.025] !bg-none !border-white/[0.07] !text-white/[0.32] !shadow-none'
            }`}
          />
        </div>
      </div>

      {/* Main Frosted Glass Installed Apps Table */}
      <section
        aria-label="Installed applications"
        style={{ ['--enter-delay' as string]: '45ms' }}
        className="tear-glass-v2 tear-enter relative z-10 rounded-[12px] overflow-hidden mb-[18px] shrink-0"
      >
        {/* Table Column Header */}
        <div className="h-[38px] px-[14px] flex items-center gap-[12px] border-b border-white/[0.07] bg-white/[0.015] select-none">
          <TearCheckbox
            checked={allVisibleSelected}
            indeterminate={someVisibleSelected}
            onChange={toggleAllVisible}
            ariaLabel={
              allVisibleSelected
                ? 'Deselect all visible apps'
                : 'Select all visible apps'
            }
            testId="debloat-select-all"
          />

          <div className="flex items-center gap-[8px] flex-1 min-w-0">
            <button
              type="button"
              onClick={() => handleColumnSort('name')}
              className="text-[11.5px] font-medium text-white/[0.52] hover:text-white/[0.85] cursor-pointer transition-colors whitespace-nowrap"
            >
              Name
            </button>
            {selectedInCategory.length > 0 && (
              <div className="flex items-center gap-[6px] text-[11px] text-white/[0.42] tabular-nums truncate">
                <span aria-hidden="true" className="text-white/[0.20]">
                  ·
                </span>
                <span className="font-medium text-white/[0.78]">
                  {selectedInCategory.length} selected
                </span>
                {selectedTotalMb > 0 && (
                  <>
                    <span aria-hidden="true" className="text-white/[0.20]">
                      ·
                    </span>
                    <span className="text-white/[0.48]">
                      {formatAppSize(selectedTotalMb)}
                    </span>
                  </>
                )}
                <span aria-hidden="true" className="text-white/[0.20]">
                  ·
                </span>
                <button
                  type="button"
                  onClick={clearCategorySelection}
                  className="text-white/[0.46] hover:text-white/[0.90] cursor-pointer transition-colors"
                >
                  Clear
                </button>
              </div>
            )}
          </div>

          <button
            type="button"
            onClick={() => handleColumnSort('size')}
            className="w-[84px] text-right text-[11.5px] font-medium text-white/[0.52] hover:text-white/[0.85] cursor-pointer transition-colors shrink-0 whitespace-nowrap"
          >
            Size
          </button>

          <button
            type="button"
            onClick={() => handleColumnSort('date')}
            className="w-[86px] text-right text-[11.5px] font-medium text-white/[0.52] hover:text-white/[0.85] cursor-pointer transition-colors shrink-0 whitespace-nowrap"
          >
            Installed On
          </button>
        </div>

        {/* App Rows */}
        <div
          className={`divide-y divide-white/[0.045] transition-opacity duration-200 ${
            refreshing ? 'opacity-45' : 'opacity-100'
          }`}
        >
          {visibleApps.map((app, index) => {
            const selected = selectedIds.has(app.id);
            return (
              <div
                key={app.id}
                data-testid={`debloat-row-${app.id}`}
                data-selected={selected ? 'true' : 'false'}
                onClick={(e) => toggleRow(index, e.shiftKey)}
                className={`group h-[52px] px-[14px] flex items-center gap-[12px] cursor-pointer select-none transition-colors duration-150 ${
                  selected
                    ? 'bg-white/[0.048] hover:bg-white/[0.068]'
                    : 'bg-transparent hover:bg-white/[0.025]'
                }`}
              >
                <TearCheckbox
                  checked={selected}
                  onChange={(e) => toggleRow(index, e.shiftKey)}
                  ariaLabel={`Select ${app.name}`}
                  testId={`debloat-check-${app.id}`}
                />

                <AppRowIcon app={app} selected={selected} />

                <div className="flex-1 min-w-0 flex flex-col justify-center gap-[2px]">
                  <span
                    className={`text-[13px] font-medium tracking-[-0.01em] leading-[1.2] truncate transition-colors duration-150 ${
                      selected ? 'text-white' : 'text-white/[0.90]'
                    }`}
                  >
                    {app.name}
                  </span>
                  <span className="text-[11px] leading-[1.2] text-white/[0.38] tabular-nums truncate">
                    {app.version}
                    {app.recommendedBloat && (
                      <>
                        <span aria-hidden="true" className="mx-[5px] text-white/[0.20]">
                          ·
                        </span>
                        <span className="text-white/[0.56]">
                          Safe to remove
                        </span>
                      </>
                    )}
                  </span>
                </div>

                <span
                  className={`w-[84px] text-right text-[12px] tabular-nums shrink-0 whitespace-nowrap transition-colors duration-150 ${
                    selected ? 'text-white/[0.76]' : 'text-white/[0.56]'
                  }`}
                >
                  {formatAppSize(app.sizeMb)}
                </span>

                <span className="w-[86px] text-right text-[12px] text-white/[0.40] tabular-nums shrink-0 whitespace-nowrap">
                  {app.installedOn ?? 'Unknown'}
                </span>
              </div>
            );
          })}

          {visibleApps.length === 0 && (
            <div className="py-[46px] px-[20px] flex flex-col items-center justify-center gap-[10px] text-center">
              <p className="text-[12.5px] text-white/[0.46]">
                {query.trim()
                  ? `No ${category === 'desktop' ? 'desktop' : 'store'} apps matching "${query.trim()}"`
                  : `All ${category === 'desktop' ? 'desktop' : 'store'} apps have been removed.`}
              </p>
              {query.trim() ? (
                <button
                  type="button"
                  onClick={onClearQuery}
                  className="h-[28px] px-[12px] rounded-[7px] bg-white/[0.06] hover:bg-white/[0.11] border border-white/[0.10] text-[11.5px] font-medium text-white/[0.82] cursor-pointer transition-colors"
                >
                  Clear search
                </button>
              ) : (
                <button
                  type="button"
                  onClick={onRestoreApps}
                  className="h-[28px] px-[12px] rounded-[7px] bg-white/[0.06] hover:bg-white/[0.11] border border-white/[0.10] text-[11.5px] font-medium text-white/[0.82] cursor-pointer transition-colors"
                >
                  Restore list
                </button>
              )}
            </div>
          )}
        </div>
      </section>
    </TearScrollArea>
  );
}
