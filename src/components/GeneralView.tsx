import { useEffect, useId, useMemo, useRef, useState } from 'react';
import {
  ArrowUpDown,
  Check,
  ChevronDown,
  Search,
  X,
} from 'lucide-react';
import { TearScrollArea } from './TearScrollArea';
import { TearSwitch } from './TearSwitch';
import { MorphStatusButton } from './MorphStatusButton';
import {
  FeaturedDitherField,
  type FeaturedAccent,
} from './FeaturedDitherField';
import { GLASS_ICON_URLS, type GeneralIconKind } from './generalIcons';

export type SortOption =
  | 'default'
  | 'name-asc'
  | 'name-desc'
  | 'enabled-first'
  | 'disabled-first';

function SortOptionIcon({ id, className }: { id: SortOption; className?: string }) {
  if (id === 'default') {
    return (
      <svg viewBox="0 0 16 16" fill="none" aria-hidden="true" className={className}>
        <line x1="2.5" y1="4.5" x2="13.5" y2="4.5" stroke="currentColor" strokeWidth="1.65" strokeLinecap="round" />
        <line x1="2.5" y1="8" x2="10.5" y2="8" stroke="currentColor" strokeWidth="1.65" strokeLinecap="round" />
        <line x1="2.5" y1="11.5" x2="7.5" y2="11.5" stroke="currentColor" strokeWidth="1.65" strokeLinecap="round" />
      </svg>
    );
  }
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
  if (id === 'enabled-first') {
    return (
      <svg viewBox="0 0 16 16" fill="currentColor" aria-hidden="true" className={className}>
        <path
          fillRule="evenodd"
          clipRule="evenodd"
          d="M5.5 3.5h5a4.5 4.5 0 0 1 0 9h-5a4.5 4.5 0 0 1 0-9Zm5 1.8a2.7 2.7 0 1 0 0 5.4a2.7 2.7 0 0 0 0-5.4Z"
        />
      </svg>
    );
  }
  return (
    <svg viewBox="0 0 16 16" fill="none" aria-hidden="true" className={className}>
      <rect x="1" y="3.5" width="14" height="9" rx="4.5" fill="currentColor" fillOpacity="0.38" />
      <circle cx="5.5" cy="8" r="2.7" fill="currentColor" />
    </svg>
  );
}

const SORT_OPTIONS: ReadonlyArray<{
  id: SortOption;
  label: string;
}> = [
  { id: 'default', label: 'Default' },
  { id: 'name-asc', label: 'A–Z' },
  { id: 'name-desc', label: 'Z–A' },
  { id: 'enabled-first', label: 'Enabled First' },
  { id: 'disabled-first', label: 'Disabled First' },
];

function GlassWrenchIcon({ className }: { className?: string }) {
  const uid = useId();
  const fillId = `${uid}-fill`;
  const rimId = `${uid}-rim`;
  const dotId = `${uid}-dot`;
  const softRimId = `${uid}-soft-rim`;

  return (
    <svg
      xmlns="http://www.w3.org/2000/svg"
      viewBox="0 0 24 24"
      aria-hidden="true"
      className={className}
      style={{
        filter:
          'drop-shadow(0 3px 8px rgba(0, 0, 0, 0.42)) drop-shadow(0 0 6px rgba(255, 255, 255, 0.06))',
      }}
    >
      <defs>
        <filter id={softRimId} x="-15%" y="-15%" width="130%" height="130%">
          <feGaussianBlur stdDeviation="0.35" />
        </filter>
        <linearGradient
          id={fillId}
          x1="5.742"
          x2="16.354"
          y1="7.646"
          y2="18.258"
          gradientUnits="userSpaceOnUse"
        >
          <stop offset="0" stopColor="#fff" stopOpacity=".52" />
          <stop offset="1" stopColor="#fff" stopOpacity=".24" />
        </linearGradient>
        <linearGradient
          id={rimId}
          x1="5.742"
          x2="16.354"
          y1="7.646"
          y2="18.258"
          gradientUnits="userSpaceOnUse"
        >
          <stop offset="0" stopColor="#fff" stopOpacity=".46" />
          <stop offset=".493" stopColor="#fff" stopOpacity="0" />
          <stop offset=".997" stopColor="#fff" stopOpacity=".22" />
        </linearGradient>
        <linearGradient
          id={dotId}
          x1="4.439"
          x2="6.561"
          y1="17.439"
          y2="19.561"
          gradientUnits="userSpaceOnUse"
        >
          <stop offset="0" stopColor="#fff" stopOpacity=".56" />
          <stop offset=".519" stopColor="#fff" stopOpacity=".36" />
          <stop offset="1" stopColor="#fff" stopOpacity=".44" />
        </linearGradient>
      </defs>
      <path
        fill={`url(#${fillId})`}
        d="M21.797,7.777c-0.172-0.718-1.079-0.959-1.601-0.437c-1.255,1.255-2.653,2.653-2.928,2.928 c-1.036,1.036-2.757,0.973-3.709-0.192c-0.828-1.012-0.651-2.52,0.274-3.445l2.826-2.826c0.522-0.522,0.282-1.43-0.436-1.602 c-1.046-0.251-2.177-0.281-3.349-0.027C9.963,2.808,7.643,5.192,7.122,8.125c-0.234,1.318-0.121,2.587,0.259,3.734l-4.392,4.379 c-1.318,1.318-1.318,3.455,0,4.773c1.318,1.318,3.455,1.318,4.773,0l4.398-4.385c1.142,0.375,2.404,0.484,3.714,0.251 c2.934-0.521,5.318-2.84,5.949-5.752C22.078,9.953,22.047,8.823,21.797,7.777z"
      />
      <path
        fill={`url(#${rimId})`}
        filter={`url(#${softRimId})`}
        d="M14.5,2.5L14.5,2.5 c0.541,0,1.081,0.064,1.607,0.19c0.221,0.053,0.294,0.233,0.315,0.308c0.047,0.165,0.003,0.335-0.116,0.455l-2.826,2.826 c-1.133,1.133-1.268,2.94-0.307,4.115c0.576,0.704,1.424,1.107,2.328,1.107c0.801,0,1.555-0.312,2.121-0.879l0.565-0.565 l2.363-2.363c0.111-0.111,0.236-0.134,0.322-0.134c0.179,0,0.384,0.103,0.439,0.334c0.245,1.022,0.253,2.074,0.025,3.127 c-0.591,2.725-2.821,4.882-5.548,5.366c-0.427,0.076-0.859,0.114-1.284,0.114c-0.747,0-1.483-0.117-2.187-0.348l-0.292-0.096 l-0.217,0.217l-4.399,4.385C6.865,21.201,6.143,21.5,5.375,21.5c-0.768,0-1.49-0.299-2.033-0.842 C2.799,20.115,2.5,19.393,2.5,18.625c0-0.768,0.299-1.49,0.842-2.032l4.392-4.379l0.219-0.218l-0.097-0.293 C7.484,10.58,7.403,9.406,7.615,8.213c0.484-2.727,2.64-4.957,5.366-5.548C13.485,2.556,13.996,2.5,14.5,2.5 M14.5,2 c-0.53,0-1.073,0.057-1.626,0.176C9.963,2.808,7.643,5.192,7.122,8.125c-0.234,1.318-0.121,2.587,0.259,3.734l-4.392,4.379 c-1.318,1.318-1.318,3.455,0,4.773C3.648,21.67,4.511,22,5.375,22c0.864,0,1.727-0.33,2.387-0.989l4.398-4.385 C12.897,16.868,13.685,17,14.503,17c0.449,0,0.907-0.039,1.371-0.122c2.934-0.521,5.318-2.84,5.949-5.752 c0.254-1.172,0.224-2.303-0.027-3.349c-0.109-0.454-0.512-0.718-0.925-0.718c-0.24,0-0.484,0.089-0.676,0.281 c-1.255,1.255-2.653,2.653-2.928,2.928C16.78,10.756,16.14,11,15.5,11c-0.719,0-1.437-0.308-1.941-0.924 c-0.828-1.012-0.651-2.52,0.274-3.445l2.826-2.826c0.522-0.522,0.282-1.43-0.436-1.602C15.67,2.071,15.094,2,14.5,2L14.5,2z"
      />
      <circle cx="5.5" cy="18.5" r="1.5" fill={`url(#${dotId})`} />
    </svg>
  );
}

function GeneralCardIcon({
  icon,
  className,
}: {
  icon: GeneralIconKind;
  className?: string;
}) {
  if (icon === 'wrench') {
    return <GlassWrenchIcon className={className} />;
  }

  return (
    <img
      src={GLASS_ICON_URLS[icon]}
      alt=""
      aria-hidden="true"
      draggable={false}
      style={{
        filter:
          'drop-shadow(0 3px 8px rgba(0, 0, 0, 0.42)) drop-shadow(0 0 6px rgba(255, 255, 255, 0.05))',
      }}
      className={`${className ?? ''} object-contain opacity-[0.86] select-none`}
    />
  );
}

type CardAction = 'switch' | 'apply';

interface GeneralCardItem {
  id: string;
  order: number;
  title: string;
  description: string;
  icon: GeneralIconKind;
  accent?: FeaturedAccent;
  action: CardAction;
  warning?: string;
  enabled: boolean;
}

const GENERAL_TWEAK_SPECS: ReadonlyArray<{
  id: string;
  title: string;
  description: string;
  icon?: GeneralIconKind;
  accent?: FeaturedAccent;
  action?: CardAction;
  warning?: string;
}> = [
  {
    id: 'power-plan',
    title: 'Power Plan',
    icon: 'lightning',
    accent: 'blue',
    description:
      'Optimizes Windows power settings for better performance while keeping system stability.',
  },
  {
    id: 'nvidia-profile',
    title: 'NVIDIA Profile',
    icon: 'gpu',
    accent: 'green',
    action: 'apply',
    description:
      'Applies tuned NVIDIA driver settings for lower latency and steadier frame pacing.',
  },
  {
    id: 'process-count',
    title: 'Process Count',
    icon: 'cpu',
    description:
      'Consolidates Windows service hosts to cut down background process overhead.',
  },
  {
    id: 'win32-priority',
    title: 'Win32 Priority',
    icon: 'cpu',
    description:
      'Favors foreground apps in the Windows scheduler for snappier responsiveness.',
  },
  {
    id: 'cloud-sync',
    title: 'Cloud Sync',
    icon: 'cloud',
    description:
      'Disables Windows settings sync across devices to stop background sync dips.',
  },
  {
    id: 'delivery-optimization',
    title: 'Delivery Optimization',
    icon: 'refresh',
    description:
      'Limits Windows updates to direct Microsoft downloads with peer-to-peer turned off.',
  },
  {
    id: 'system-experiments',
    title: 'System Experiments',
    icon: 'gear',
    description:
      'Prevents Windows from silently enabling background feature trials and experiments.',
  },
  {
    id: 'feedback-tasks',
    title: 'Feedback Tasks',
    icon: 'document',
    description:
      'Disables scheduled Windows feedback tasks and background survey downloads.',
  },
  {
    id: 'hibernation',
    title: 'Hibernation',
    icon: 'sleep',
    description:
      'Turns off hibernation and removes hiberfil.sys to free disk space and avoid wake lag.',
  },
  {
    id: 'media-tracking',
    title: 'Media Tracking',
    icon: 'play',
    description:
      'Disables Windows Media Player usage tracking and local media telemetry.',
  },
  {
    id: 'system-nudges',
    title: 'System Nudges',
    icon: 'bell',
    description:
      'Turns off account prompts, tips, Spotlight suggestions, and background nagging tasks.',
  },
  {
    id: 'proximity-discovery',
    title: 'Proximity Discovery',
    icon: 'gps',
    description:
      'Blocks automatic nearby device discovery and background idle network chatter.',
  },
  {
    id: 'raw-mouse-input',
    title: 'Raw Mouse Input',
    icon: 'mouse',
    description:
      'Applies flat 1:1 pointer curves with zero acceleration for consistent mouse input.',
  },
  {
    id: 'defender-reporting',
    title: 'Defender Reporting',
    icon: 'shield',
    warning: 'Reduces Windows Defender sample submission and real-time reporting.',
    description:
      'Disables Defender sample submission and reporting to reduce background disk I/O.',
  },
  {
    id: 'local-search-box',
    title: 'Local Search Box',
    icon: 'search',
    description:
      'Turns off dynamic search box highlights, suggestions, and Bing web results.',
  },
  {
    id: 'cloud-search',
    title: 'Cloud Search',
    icon: 'cloud',
    description:
      'Keeps Start menu searches strictly local without Microsoft account cloud lookups.',
  },
  {
    id: 'security-alerts',
    title: 'Security Alerts',
    icon: 'shield',
    description:
      'Suppresses Defender, firewall, and lock-screen toast alerts so nothing steals focus.',
  },
  {
    id: 'silent-app-installs',
    title: 'Silent App Installs',
    icon: 'folder',
    description:
      'Stops Windows from automatically downloading suggested and OEM-promoted apps.',
  },
  {
    id: 'sqm-telemetry',
    title: 'SQM Telemetry',
    icon: 'clock',
    description:
      'Disables scheduled Software Quality Metrics tasks that periodically wake CPU and disk.',
  },
  {
    id: 'sticky-keys',
    title: 'Sticky Keys',
    icon: 'keyboard',
    description:
      'Disables accidental Sticky Keys shortcuts and focus-stealing popups.',
  },
  {
    id: 'windows-telemetry',
    title: 'Windows Telemetry',
    icon: 'gps',
    description:
      'Sets Windows diagnostic telemetry to minimum and hides feedback prompts.',
  },
  {
    id: 'ssd-trim',
    title: 'SSD TRIM',
    icon: 'ssd',
    description:
      'Ensures SSD TRIM stays enabled to sustain write speed and drive longevity.',
  },
  {
    id: 'troubleshooter-scans',
    title: 'Troubleshooter Scans',
    icon: 'search',
    description:
      'Disables periodic background diagnostic and recommended troubleshooting scans.',
  },
  {
    id: 'usage-insights',
    title: 'Usage Insights',
    icon: 'document',
    description:
      'Stops Windows from processing background usage and quality insight maintenance tasks.',
  },
  {
    id: 'usb-power-saving',
    title: 'USB Power Saving',
    icon: 'lightning',
    description:
      'Disables USB selective suspend so mice, keyboards, and audio never sleep or hitch.',
  },
  {
    id: 'voice-activation',
    title: 'Voice Activation',
    icon: 'mic',
    description:
      'Turns off background voice hotword listening and input personalization training.',
  },
  {
    id: 'whql-drivers',
    title: 'WHQL Drivers Only',
    icon: 'gear',
    description:
      'Restricts Windows to certified WHQL driver paths for better system stability.',
  },
  {
    id: 'windows-ai-tasks',
    title: 'Windows AI Tasks',
    icon: 'clock',
    description:
      'Disables Recall, Click to Do caching, and background Windows AI scheduled tasks.',
  },
  {
    id: 'windows-updates',
    title: 'Windows Updates',
    icon: 'refresh',
    description:
      'Defers feature upgrades and stops automatic background update downloads.',
  },
  {
    id: 'winsat-benchmark',
    title: 'WinSAT Benchmark',
    icon: 'clock',
    description:
      'Disables the idle Windows system assessment benchmark to avoid sudden CPU or GPU load.',
  },
];

const GENERAL_ITEMS: readonly GeneralCardItem[] = GENERAL_TWEAK_SPECS.map(
  (item, index) => ({
    ...item,
    icon: item.icon ?? 'wrench',
    action: item.action ?? 'switch',
    order: index,
    enabled: false,
  }),
);

interface GeneralToolbarProps {
  query: string;
  onQueryChange: (next: string) => void;
  sort: SortOption;
  onSortChange: (next: SortOption) => void;
}

/**
 * Neutral Tear-themed 34px search input and a single unified sort control
 * whose menu extends smoothly out of the same bordered container.
 */
export function GeneralToolbar({
  query,
  onQueryChange,
  sort,
  onSortChange,
}: GeneralToolbarProps) {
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
    SORT_OPTIONS.find((opt) => opt.id === sort)?.label ?? 'Default';

  return (
    <div
      data-testid="general-toolbar"
      onPointerDown={(e) => e.stopPropagation()}
      className="tear-enter flex items-center gap-[8px] pl-[18px] pr-[10px] flex-1 min-w-0"
    >
      {/* 34px neutral frosted-glass search field */}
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
          placeholder="Search…"
          aria-label="Search general settings"
          data-testid="general-search-input"
          // Top white glow disabled:
          // className="w-full h-[34px] pl-[33px] pr-[30px] rounded-[9px] bg-[#0C0C0C] border border-white/[0.08] shadow-[inset_0_1px_0_rgba(255,255,255,0.08)] text-[12.5px] font-medium text-white placeholder:text-white/[0.36] placeholder:font-normal outline-none transition-[border-color,box-shadow] duration-150 hover:border-white/[0.13] focus:border-white/[0.20] focus:shadow-[inset_0_1px_0_rgba(255,255,255,0.11)]"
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

      {/* Layout spacer preserving exact 34px height while the single box extends downward */}
      <div ref={sortMenuRef} className="relative h-[34px] w-[160px] shrink-0">
        <div
          className={`absolute inset-x-0 top-0 z-40 rounded-[9px] overflow-hidden bg-[#101010]/[0.62] backdrop-blur-[24px] backdrop-saturate-[160%] border transition-[border-color,box-shadow] duration-200 ${
            // Top white glow disabled:
            // sortOpen
            //   ? 'shadow-[inset_0_1px_0_rgba(255,255,255,0.08),0_18px_38px_rgba(0,0,0,0.72)]'
            //   : 'hover:border-white/[0.13] shadow-[inset_0_1px_0_rgba(255,255,255,0.08)]'
            sortOpen
              ? 'border-white/[0.13] shadow-[0_20px_44px_rgba(0,0,0,0.68)]'
              : 'border-white/[0.09] hover:border-white/[0.14]'
          }`}
        >
          {/* Top trigger row */}
          <button
            type="button"
            aria-haspopup="listbox"
            aria-expanded={sortOpen}
            aria-label="Sort general settings"
            data-testid="general-sort-button"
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

          {/* Seamless expanding extension inside the exact same border & surface */}
          <div
            role="listbox"
            aria-label="Sort options"
            data-testid="general-sort-menu"
            style={{
              gridTemplateRows: sortOpen ? '1fr' : '0fr',
              transition: 'grid-template-rows 200ms cubic-bezier(0.22, 1, 0.36, 1)',
            }}
            className="grid"
          >
            <div className="overflow-hidden">
              <div className="w-full h-px bg-white/[0.06]" />
              <div className="py-[4px] flex flex-col">
                {SORT_OPTIONS.map((opt) => {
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
                          ? 'bg-white/[0.04] text-white font-medium'
                          : 'bg-transparent text-white/[0.56] hover:bg-white/[0.035] hover:text-white'
                      }`}
                    >
                      <span className="inline-flex items-center gap-[9px] min-w-0">
                        <SortOptionIcon
                          id={opt.id}
                          className={`w-[15px] h-[15px] shrink-0 transition-colors duration-100 ${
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
    </div>
  );
}

interface GeneralViewProps {
  query: string;
  sort: SortOption;
}

export function GeneralView({ query, sort }: GeneralViewProps) {
  const [enabledById, setEnabledById] = useState<Record<string, boolean>>({});
  const [sweepById, setSweepById] = useState<Record<string, number>>({});

  const toggleItem = (id: string, next: boolean) => {
    setEnabledById((prev) => ({ ...prev, [id]: next }));
  };

  const triggerSweep = (id: string) => {
    setSweepById((prev) => ({ ...prev, [id]: (prev[id] ?? 0) + 1 }));
  };

  const visibleItems = useMemo(() => {
    const trimmed = query.trim().toLowerCase();
    const hydrated = GENERAL_ITEMS.map((item) => ({
      ...item,
      enabled: enabledById[item.id] ?? item.enabled,
    }));
    const filtered = trimmed
      ? hydrated.filter(
          (item) =>
            item.title.toLowerCase().includes(trimmed) ||
            item.description.toLowerCase().includes(trimmed),
        )
      : hydrated;

    if (sort === 'name-asc') {
      filtered.sort((a, b) => a.title.localeCompare(b.title));
    } else if (sort === 'name-desc') {
      filtered.sort((a, b) => b.title.localeCompare(a.title));
    } else if (sort === 'enabled-first') {
      filtered.sort((a, b) => Number(b.enabled) - Number(a.enabled) || a.order - b.order);
    } else if (sort === 'disabled-first') {
      filtered.sort((a, b) => Number(a.enabled) - Number(b.enabled) || a.order - b.order);
    } else {
      filtered.sort((a, b) => a.order - b.order);
    }

    return filtered;
  }, [query, sort, enabledById]);

  return (
    <TearScrollArea
      testId="general-view"
      topInset={54}
      bottomInset={10}
      className="px-[18px] flex flex-col"
    >
      <section
        aria-label="General cards"
        className="relative z-10 grid grid-cols-1 sm:grid-cols-2 gap-[11px] pt-[62px] pb-[18px] shrink-0"
      >
        {visibleItems.map((item, index) => (
          <div
            key={item.id}
            data-testid={item.id}
            style={{ ['--enter-delay' as string]: `${Math.min(index, 7) * 35}ms` }}
            className="tear-glass-v2 tear-enter relative isolate overflow-hidden rounded-[12px] h-[168px] flex flex-col"
          >
            {item.accent && (
              <FeaturedDitherField
                accent={item.accent}
                active={item.enabled}
                sweepTrigger={sweepById[item.id] ?? 0}
              />
            )}

            {/* Top white glow disabled
            <div
              aria-hidden="true"
              className="pointer-events-none absolute inset-x-[18%] top-0 z-10 h-px bg-gradient-to-r from-transparent via-white/[0.14] to-transparent"
            />
            */}
            <div className="pointer-events-none px-[16px] pt-[13px] relative z-10 shrink-0">
              <div className="flex items-center gap-[10px] pb-[11px] min-w-0">
                <GeneralCardIcon
                  icon={item.icon}
                  className="w-[24px] h-[24px] shrink-0"
                />
                <h3 className="text-[14px] font-semibold tracking-[-0.015em] leading-none text-white/[0.92] truncate">
                  {item.title}
                </h3>
              </div>
              <div aria-hidden="true" className="w-full h-px bg-white/[0.07]" />
            </div>
            <p className="pointer-events-none relative z-10 px-[16px] pt-[11px] pb-[48px] text-[12px] leading-[1.52] text-white/[0.56] line-clamp-3 select-none">
              {item.description}
            </p>
            {item.warning && (
              <div
                title={item.warning}
                aria-label={item.warning}
                data-testid={`${item.id}-warning`}
                className="group/warn absolute bottom-[16px] left-[16px] z-10 flex items-center justify-center"
              >
                <span
                  aria-hidden="true"
                  className="pointer-events-none absolute -inset-[6px] rounded-full bg-[radial-gradient(circle,rgba(239,68,68,0.34)_0%,rgba(220,38,38,0.12)_50%,transparent_75%)] blur-[3px] opacity-90 transition-opacity duration-150 group-hover/warn:opacity-100"
                />
                <img
                  src={GLASS_ICON_URLS.warning}
                  alt=""
                  aria-hidden="true"
                  draggable={false}
                  style={{
                    filter:
                      'brightness(0.76) sepia(1) hue-rotate(-44deg) saturate(2.6) brightness(1.02) drop-shadow(0 0 6px rgba(239, 68, 68, 0.36)) drop-shadow(0 2px 5px rgba(0, 0, 0, 0.48))',
                  }}
                  className="relative w-[20px] h-[20px] object-contain opacity-[0.88] transition-opacity duration-150 group-hover/warn:opacity-100 select-none"
                />
              </div>
            )}
            <div className="absolute bottom-[15px] right-[15px] z-10">
              {item.action === 'apply' ? (
                <MorphStatusButton
                  data-testid={`${item.id}-apply`}
                  label={item.enabled ? 'Reapply' : 'Apply'}
                  loadingLabel="Applying…"
                  successLabel="Applied"
                  resetAfter={1800}
                  onClick={async () => {
                    triggerSweep(item.id);
                    await new Promise((resolve) => window.setTimeout(resolve, 650));
                    toggleItem(item.id, true);
                  }}
                  className="!bg-[#151515] hover:!bg-[#1D1D1D] !border-white/[0.14] hover:!border-white/[0.24] shadow-[0_4px_14px_rgba(0,0,0,0.62)]"
                />
              ) : (
                <TearSwitch
                  checked={item.enabled}
                  onChange={(next) => {
                    if (next && item.accent) triggerSweep(item.id);
                    toggleItem(item.id, next);
                  }}
                  ariaLabel={`Toggle ${item.title}`}
                  testId={`${item.id}-switch`}
                />
              )}
            </div>
          </div>
        ))}
      </section>

      {visibleItems.length === 0 && (
        <div className="pt-[28px] pb-[28px] text-center text-[12px] text-white/[0.38]">
          No results for &ldquo;{query.trim()}&rdquo;
        </div>
      )}
    </TearScrollArea>
  );
}
