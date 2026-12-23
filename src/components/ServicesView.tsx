import { useEffect, useMemo, useRef, useState } from 'react';
import {
  AppWindow,
  Check,
  ChevronDown,
  ChevronRight,
  Cpu,
  Filter,
  Layers,
  RotateCcw,
  Search,
  Share2,
  X,
} from 'lucide-react';
import { FeaturedDitherField } from './FeaturedDitherField';
import { GLASS_ICON_URLS } from './generalIcons';
import {
  DEFENDER_SERVICE,
  SERVICE_CATEGORIES,
  type ServiceCategoryId,
  type ServiceSubgroup,
} from './serviceItems';
import { TearScrollArea } from './TearScrollArea';
import { TearSwitch } from './TearSwitch';

export type ServicesFilterOption = 'all' | 'disabled' | 'partial' | 'active';

const FILTER_OPTIONS: ReadonlyArray<{
  id: ServicesFilterOption;
  label: string;
}> = [
  { id: 'all', label: 'All Services' },
  { id: 'disabled', label: 'Disabled' },
  { id: 'partial', label: 'Partial' },
  { id: 'active', label: 'Active' },
];

function CategoryIcon({
  id,
  className,
}: {
  id: ServiceCategoryId;
  className?: string;
}) {
  switch (id) {
    case 'user-features':
      return <Layers aria-hidden="true" strokeWidth={1.95} className={className} />;
    case 'connectivity':
      return <Share2 aria-hidden="true" strokeWidth={1.95} className={className} />;
    case 'hardware-display':
      return <Cpu aria-hidden="true" strokeWidth={1.95} className={className} />;
    case 'windows-services':
      return <AppWindow aria-hidden="true" strokeWidth={1.95} className={className} />;
  }
}

/**
 * Tear's translucent frosted-glass 16x16 checkbox matching DebloatView.
 */
function ServiceUnitCheckbox({
  checked,
  ariaLabel,
  onToggle,
}: {
  checked: boolean;
  ariaLabel: string;
  onToggle: () => void;
}) {
  return (
    <button
      type="button"
      role="checkbox"
      aria-checked={checked}
      aria-label={ariaLabel}
      onClick={(e) => {
        e.stopPropagation();
        onToggle();
      }}
      className={`relative w-[16px] h-[16px] rounded-[5px] flex items-center justify-center shrink-0 cursor-pointer backdrop-blur-[10px] transition-[background,border-color,box-shadow,transform] duration-150 ease-[cubic-bezier(0.22,1,0.36,1)] active:scale-[0.90] focus-visible:outline-1 focus-visible:outline-white/40 focus-visible:outline-offset-2 ${
        checked
          ? 'bg-gradient-to-br from-white/[0.28] via-white/[0.13] to-white/[0.06] border border-white/[0.28] text-white shadow-[inset_0_1px_1px_rgba(255,255,255,0.34),inset_0_-1px_1px_rgba(0,0,0,0.30),0_2px_8px_rgba(0,0,0,0.45)]'
          : 'bg-gradient-to-br from-white/[0.055] to-white/[0.015] border border-white/[0.13] hover:from-white/[0.10] hover:border-white/[0.24] shadow-[inset_0_1px_0.5px_rgba(255,255,255,0.09),inset_0_-1px_1px_rgba(0,0,0,0.48)] text-transparent'
      }`}
    >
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
    </button>
  );
}

interface ServicesToolbarProps {
  query: string;
  onQueryChange: (next: string) => void;
  filter: ServicesFilterOption;
  onFilterChange: (next: ServicesFilterOption) => void;
  canReset: boolean;
  onReset: () => void;
}

/**
 * Floating frosted-glass toolbar matching GeneralToolbar & DebloatToolbar inside TearWindow's titlebar.
 */
export function ServicesToolbar({
  query,
  onQueryChange,
  filter,
  onFilterChange,
  canReset,
  onReset,
}: ServicesToolbarProps) {
  const [filterOpen, setFilterOpen] = useState(false);
  const filterMenuRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!filterOpen) return;
    const handlePointerDown = (event: MouseEvent) => {
      if (
        filterMenuRef.current &&
        !filterMenuRef.current.contains(event.target as Node)
      ) {
        setFilterOpen(false);
      }
    };
    const handleKeyDown = (event: KeyboardEvent) => {
      if (event.key === 'Escape') setFilterOpen(false);
    };
    window.addEventListener('mousedown', handlePointerDown);
    window.addEventListener('keydown', handleKeyDown);
    return () => {
      window.removeEventListener('mousedown', handlePointerDown);
      window.removeEventListener('keydown', handleKeyDown);
    };
  }, [filterOpen]);

  const activeFilterLabel =
    FILTER_OPTIONS.find((opt) => opt.id === filter)?.label ?? 'All Services';

  return (
    <div
      data-testid="services-toolbar"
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
          placeholder="Filter services…"
          aria-label="Filter services"
          data-testid="services-search-input"
          className="w-full h-[34px] pl-[33px] pr-[30px] rounded-[9px] bg-[#101010]/[0.62] backdrop-blur-[24px] backdrop-saturate-[160%] border border-white/[0.09] text-[12.5px] font-medium text-white placeholder:text-white/[0.38] placeholder:font-normal outline-none transition-[border-color,box-shadow] duration-150 hover:border-white/[0.14] focus:border-white/[0.22]"
        />
        {query && (
          <button
            type="button"
            onClick={() => onQueryChange('')}
            aria-label="Clear filter"
            className="absolute right-[6px] top-1/2 -translate-y-1/2 w-[20px] h-[20px] rounded-[5px] flex items-center justify-center text-white/[0.55] hover:text-white hover:bg-white/[0.10] cursor-pointer transition-colors"
          >
            <X className="w-[12px] h-[12px]" strokeWidth={2.45} />
          </button>
        )}
      </div>

      {/* Unified expanding frosted-glass Filter dropdown */}
      <div ref={filterMenuRef} className="relative h-[34px] w-[142px] shrink-0">
        <div
          className={`absolute inset-x-0 top-0 z-40 rounded-[9px] overflow-hidden bg-[#101010]/[0.62] backdrop-blur-[24px] backdrop-saturate-[160%] border transition-[border-color,box-shadow] duration-200 ${
            filterOpen
              ? 'border-white/[0.13] shadow-[0_20px_44px_rgba(0,0,0,0.68)]'
              : 'border-white/[0.09] hover:border-white/[0.14]'
          }`}
        >
          <button
            type="button"
            aria-haspopup="listbox"
            aria-expanded={filterOpen}
            aria-label="Filter services by state"
            data-testid="services-filter-button"
            onClick={() => setFilterOpen((open) => !open)}
            className="w-full h-[32px] px-[11px] flex items-center justify-between gap-[8px] bg-transparent text-[12.5px] font-medium text-white/[0.84] hover:text-white cursor-pointer transition-colors"
          >
            <span className="inline-flex items-center gap-[7px] min-w-0">
              <Filter
                aria-hidden="true"
                strokeWidth={2.2}
                className="w-[12.5px] h-[12.5px] text-white/[0.62] shrink-0"
              />
              <span className="whitespace-nowrap truncate">
                {activeFilterLabel}
              </span>
            </span>
            <ChevronDown
              aria-hidden="true"
              strokeWidth={2.45}
              className={`w-[12.5px] h-[12.5px] text-white/[0.52] shrink-0 transition-transform duration-200 ${
                filterOpen ? 'rotate-180' : ''
              }`}
            />
          </button>

          <div
            role="listbox"
            aria-label="Service state filter"
            data-testid="services-filter-menu"
            style={{
              gridTemplateRows: filterOpen ? '1fr' : '0fr',
              transition:
                'grid-template-rows 200ms cubic-bezier(0.22, 1, 0.36, 1)',
            }}
            className="grid"
          >
            <div className="overflow-hidden">
              <div className="w-full h-px bg-white/[0.06]" />
              <div className="py-[4px] flex flex-col">
                {FILTER_OPTIONS.map((opt) => {
                  const active = opt.id === filter;
                  return (
                    <button
                      key={opt.id}
                      type="button"
                      role="option"
                      aria-selected={active}
                      tabIndex={filterOpen ? 0 : -1}
                      onClick={() => {
                        onFilterChange(opt.id);
                        setFilterOpen(false);
                      }}
                      className={`w-full h-[31px] px-[11px] flex items-center justify-between gap-[8px] text-[12px] cursor-pointer transition-colors duration-100 ${
                        active
                          ? 'bg-white/[0.05] text-white font-medium'
                          : 'bg-transparent text-white/[0.56] hover:bg-white/[0.035] hover:text-white'
                      }`}
                    >
                      <span className="whitespace-nowrap truncate">
                        {opt.label}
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

      {/* Compact frosted Reset defaults button */}
      <button
        type="button"
        onClick={onReset}
        disabled={!canReset}
        aria-label="Restore default services"
        title="Restore defaults"
        data-testid="services-reset-button"
        className="w-[34px] h-[34px] shrink-0 rounded-[9px] bg-[#101010]/[0.62] backdrop-blur-[24px] backdrop-saturate-[160%] border border-white/[0.09] hover:border-white/[0.15] text-white/[0.66] hover:text-white disabled:text-white/[0.24] disabled:hover:border-white/[0.09] flex items-center justify-center cursor-pointer disabled:cursor-default transition-[border-color,color,transform] duration-150 active:scale-[0.95] focus-visible:outline-1 focus-visible:outline-white/35"
      >
        <RotateCcw aria-hidden="true" strokeWidth={2.2} className="w-[13px] h-[13px]" />
      </button>
    </div>
  );
}

type SubgroupState = 'unavailable' | 'disabled' | 'partial' | 'active';

function getSubgroupState(
  sub: ServiceSubgroup,
  disabledUnits: Record<string, boolean>,
): { state: SubgroupState; disabledCount: number; totalCount: number } {
  if (sub.unavailableReason || sub.units.length === 0) {
    return { state: 'unavailable', disabledCount: 0, totalCount: 0 };
  }
  const totalCount = sub.units.length;
  let disabledCount = 0;
  for (const unit of sub.units) {
    if (disabledUnits[unit.id]) disabledCount += 1;
  }
  if (disabledCount === totalCount) {
    return { state: 'disabled', disabledCount, totalCount };
  }
  if (disabledCount > 0) {
    return { state: 'partial', disabledCount, totalCount };
  }
  return { state: 'active', disabledCount: 0, totalCount };
}

interface ServicesViewProps {
  query: string;
  filter: ServicesFilterOption;
  defenderDisabled: boolean;
  disabledUnits: Record<string, boolean>;
  onToggleDefender: (next: boolean) => void;
  onToggleUnit: (unitId: string, next: boolean) => void;
  onToggleSubgroup: (subgroupId: string, next: boolean) => void;
  onToggleCategory: (categoryId: ServiceCategoryId, next: boolean) => void;
  onClearFilter: () => void;
}

export function ServicesView({
  query,
  filter,
  defenderDisabled,
  disabledUnits,
  onToggleDefender,
  onToggleUnit,
  onToggleSubgroup,
  onToggleCategory,
  onClearFilter,
}: ServicesViewProps) {
  const [expandedIds, setExpandedIds] = useState<Record<string, boolean>>({});
  const [defenderSweep, setDefenderSweep] = useState(0);

  const toggleExpand = (subgroupId: string) => {
    setExpandedIds((prev) => ({ ...prev, [subgroupId]: !prev[subgroupId] }));
  };

  const trimmedQuery = query.trim().toLowerCase();

  const showDefender = useMemo(() => {
    const matchesFilter =
      filter === 'all' ||
      (filter === 'disabled' && defenderDisabled) ||
      (filter === 'active' && !defenderDisabled);
    if (!matchesFilter) return false;
    if (!trimmedQuery) return true;
    return (
      DEFENDER_SERVICE.title.toLowerCase().includes(trimmedQuery) ||
      DEFENDER_SERVICE.description.toLowerCase().includes(trimmedQuery)
    );
  }, [defenderDisabled, filter, trimmedQuery]);

  const visibleCategories = useMemo(() => {
    return SERVICE_CATEGORIES.map((category) => {
      const catMatchesQuery =
        !trimmedQuery || category.title.toLowerCase().includes(trimmedQuery);

      const subgroups = category.subgroups.filter((sub) => {
        const { state } = getSubgroupState(sub, disabledUnits);

        if (filter !== 'all') {
          if (state === 'unavailable') return false;
          if (state !== filter) return false;
        }

        if (catMatchesQuery) return true;
        return (
          sub.title.toLowerCase().includes(trimmedQuery) ||
          sub.description.toLowerCase().includes(trimmedQuery) ||
          sub.units.some(
            (u) =>
              u.displayName.toLowerCase().includes(trimmedQuery) ||
              u.serviceName.toLowerCase().includes(trimmedQuery),
          )
        );
      });

      return { ...category, subgroups };
    }).filter((cat) => cat.subgroups.length > 0);
  }, [disabledUnits, filter, trimmedQuery]);

  const hasAnyVisible = showDefender || visibleCategories.length > 0;

  return (
    <TearScrollArea
      testId="services-view"
      topInset={54}
      bottomInset={10}
      className="px-[18px] flex flex-col"
    >
      <div className="relative z-10 pt-[62px] pb-[18px] flex flex-col gap-[11px] shrink-0">
        {/* Featured Card: Disable Defender — Tear's own dithered frosted card, zero blue frames or locks */}
        {showDefender && (
          <section
            aria-label="Windows Defender service"
            data-testid="service-disable-defender"
            style={{ ['--enter-delay' as string]: '0ms' }}
            className="tear-glass-v2 tear-enter relative isolate overflow-hidden rounded-[12px] p-[16px] flex flex-col gap-[11px]"
          >
            <FeaturedDitherField
              accent="crimson"
              active={defenderDisabled}
              sweepTrigger={defenderSweep}
            />

            <div className="relative z-10 flex items-center justify-between gap-[12px]">
              <div className="flex items-center gap-[10px] min-w-0">
                <img
                  src={GLASS_ICON_URLS.shield}
                  alt=""
                  aria-hidden="true"
                  draggable={false}
                  style={{
                    filter:
                      'drop-shadow(0 3px 8px rgba(0, 0, 0, 0.42)) drop-shadow(0 0 6px rgba(255, 255, 255, 0.05))',
                  }}
                  className="w-[24px] h-[24px] object-contain opacity-[0.88] shrink-0 select-none"
                />
                <h2 className="text-[14.5px] font-semibold tracking-[-0.015em] leading-none text-white/[0.94] truncate">
                  {DEFENDER_SERVICE.title}
                </h2>
              </div>

              <div className="flex items-center gap-[10px] shrink-0">
                {defenderDisabled && (
                  <span className="text-[13px] font-bold tracking-[-0.015em] text-[#FF6B72] whitespace-nowrap">
                    Disabled
                  </span>
                )}
                <TearSwitch
                  checked={defenderDisabled}
                  onChange={(next) => {
                    if (next) setDefenderSweep((n) => n + 1);
                    onToggleDefender(next);
                  }}
                  ariaLabel="Toggle Disable Defender"
                  testId="service-defender-switch"
                />
              </div>
            </div>

            <div aria-hidden="true" className="relative z-10 w-full h-px bg-white/[0.07]" />

            <p className="relative z-10 text-[12.5px] leading-[1.52] text-white/[0.58]">
              {DEFENDER_SERVICE.description}
            </p>

            <div className="relative z-10 flex items-center gap-[8px] pt-[1px]">
              <span className="relative flex items-center justify-center shrink-0">
                <span
                  aria-hidden="true"
                  className="pointer-events-none absolute -inset-[5px] rounded-full bg-[radial-gradient(circle,rgba(239,68,68,0.34)_0%,rgba(220,38,38,0.12)_50%,transparent_75%)] blur-[3px]"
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
                  className="relative w-[17px] h-[17px] object-contain opacity-[0.90] select-none"
                />
              </span>
              <span className="text-[11.5px] text-white/[0.46]">
                {DEFENDER_SERVICE.warning}
              </span>
            </div>
          </section>
        )}

        {/* 4 Single-Elevation Frosted-Glass Service Categories */}
        {visibleCategories.map((category, catIndex) => {
          // Compute category-level unit totals across all available subgroups in this category
          const allCatSubgroups =
            SERVICE_CATEGORIES.find((c) => c.id === category.id)?.subgroups ??
            category.subgroups;
          const allUnits = allCatSubgroups.flatMap((s) => s.units);
          const disabledInCat = allUnits.filter((u) => disabledUnits[u.id]).length;
          const allDisabledInCat =
            allUnits.length > 0 && disabledInCat === allUnits.length;

          return (
            <section
              key={category.id}
              aria-label={category.title}
              data-testid={`service-category-${category.id}`}
              style={{
                ['--enter-delay' as string]: `${(catIndex + 1) * 45}ms`,
              }}
              className="tear-glass-v2 tear-enter rounded-[12px] overflow-hidden"
            >
              {/* Category Header with Master Switch */}
              <div className="h-[46px] px-[16px] flex items-center justify-between gap-[12px] bg-white/[0.015] border-b border-white/[0.065]">
                <div className="flex items-center gap-[9px] min-w-0">
                  <CategoryIcon
                    id={category.id}
                    className="w-[15px] h-[15px] text-white/[0.66] shrink-0"
                  />
                  <h2 className="text-[14px] font-semibold tracking-[-0.015em] leading-none text-white/[0.92] truncate">
                    {category.title}
                  </h2>
                  <span className="text-[12px] text-white/[0.36] tabular-nums whitespace-nowrap">
                    {disabledInCat}/{allUnits.length} disabled
                  </span>
                </div>

                <TearSwitch
                  checked={allDisabledInCat}
                  onChange={(next) => onToggleCategory(category.id, next)}
                  ariaLabel={`Toggle all ${category.title} services`}
                  testId={`service-category-switch-${category.id}`}
                />
              </div>

              {/* Subgroup Rows separated by crisp hairlines (zero nested card boxes) */}
              <div className="divide-y divide-white/[0.05]">
                {category.subgroups.map((sub) => {
                  const { state, disabledCount, totalCount } = getSubgroupState(
                    sub,
                    disabledUnits,
                  );
                  const isUnavailable = state === 'unavailable';
                  const isExpanded = !isUnavailable && Boolean(expandedIds[sub.id]);

                  return (
                    <div
                      key={sub.id}
                      data-testid={`service-subgroup-${sub.id}`}
                      className="flex flex-col"
                    >
                      <div
                        role={isUnavailable ? undefined : 'button'}
                        tabIndex={isUnavailable ? undefined : 0}
                        aria-expanded={isUnavailable ? undefined : isExpanded}
                        onClick={() => {
                          if (!isUnavailable) toggleExpand(sub.id);
                        }}
                        onKeyDown={(e) => {
                          if (
                            !isUnavailable &&
                            (e.key === 'Enter' || e.key === ' ')
                          ) {
                            e.preventDefault();
                            toggleExpand(sub.id);
                          }
                        }}
                        className={`px-[16px] py-[13px] flex items-center justify-between gap-[14px] select-none transition-colors duration-150 ${
                          isUnavailable
                            ? 'opacity-[0.68]'
                            : 'cursor-pointer hover:bg-white/[0.022]'
                        }`}
                      >
                        <div className="flex items-start gap-[9px] min-w-0 flex-1">
                          {!isUnavailable ? (
                            <ChevronRight
                              aria-hidden="true"
                              strokeWidth={2.2}
                              className={`w-[13.5px] h-[13.5px] mt-[2.5px] text-white/[0.38] shrink-0 transition-transform duration-200 ${
                                isExpanded ? 'rotate-90 text-white/[0.72]' : ''
                              }`}
                            />
                          ) : (
                            <span
                              aria-hidden="true"
                              className="w-[13.5px] shrink-0"
                            />
                          )}

                          <div className="min-w-0 flex-1 flex flex-col gap-[3px]">
                            <span className="text-[13.5px] font-medium tracking-[-0.01em] leading-[1.25] text-white/[0.90]">
                              {sub.title}
                            </span>
                            <p className="text-[12px] leading-[1.48] text-white/[0.48]">
                              {sub.description}
                            </p>
                            {sub.unavailableReason && (
                              <p className="text-[11.5px] leading-[1.4] text-white/[0.34] pt-[1px]">
                                {sub.unavailableReason}
                              </p>
                            )}
                          </div>
                        </div>

                        <div className="flex items-center gap-[11px] shrink-0">
                          {isUnavailable ? (
                            <span className="text-[12.5px] font-medium text-white/[0.40] whitespace-nowrap">
                              Not installed
                            </span>
                          ) : (
                            <>
                              {state === 'partial' && (
                                <span className="inline-flex items-baseline gap-[6px] text-[13px] font-bold tracking-[-0.015em] text-[#FBBF24] tabular-nums whitespace-nowrap">
                                  <span>Partial</span>
                                  <span>
                                    {disabledCount}/{totalCount}
                                  </span>
                                </span>
                              )}
                              {state === 'disabled' && (
                                <span className="text-[13px] font-bold tracking-[-0.015em] text-[#34D399] whitespace-nowrap">
                                  Disabled
                                </span>
                              )}
                              <TearSwitch
                                checked={state === 'disabled'}
                                onChange={(next) => onToggleSubgroup(sub.id, next)}
                                ariaLabel={`Toggle ${sub.title}`}
                                testId={`service-switch-${sub.id}`}
                              />
                            </>
                          )}
                        </div>
                      </div>

                      {/* Smoothly expanding underlying Windows service units */}
                      {!isUnavailable && (
                        <div
                          style={{
                            gridTemplateRows: isExpanded ? '1fr' : '0fr',
                            transition:
                              'grid-template-rows 220ms cubic-bezier(0.22, 1, 0.36, 1)',
                          }}
                          className="grid"
                        >
                          <div className="overflow-hidden">
                            <div className="px-[16px] pl-[38px] py-[11px] bg-white/[0.014] border-t border-white/[0.045] grid grid-cols-1 sm:grid-cols-2 gap-x-[16px] gap-y-[9px]">
                              {sub.units.map((unit) => {
                                const unitDisabled = Boolean(
                                  disabledUnits[unit.id],
                                );
                                return (
                                  <div
                                    key={unit.id}
                                    onClick={() =>
                                      onToggleUnit(unit.id, !unitDisabled)
                                    }
                                    className="group flex items-center gap-[9px] min-w-0 cursor-pointer select-none py-[2px]"
                                  >
                                    <ServiceUnitCheckbox
                                      checked={unitDisabled}
                                      ariaLabel={`Disable ${unit.displayName}`}
                                      onToggle={() =>
                                        onToggleUnit(unit.id, !unitDisabled)
                                      }
                                    />
                                    <div className="min-w-0 flex items-baseline gap-[6px]">
                                      <span
                                        className={`text-[12.5px] font-medium truncate transition-colors ${
                                          unitDisabled
                                            ? 'text-white/[0.88]'
                                            : 'text-white/[0.66] group-hover:text-white/[0.86]'
                                        }`}
                                      >
                                        {unit.displayName}
                                      </span>
                                      <span className="text-[11px] text-white/[0.34] truncate">
                                        {unit.serviceName}
                                      </span>
                                    </div>
                                  </div>
                                );
                              })}
                            </div>
                          </div>
                        </div>
                      )}
                    </div>
                  );
                })}
              </div>
            </section>
          );
        })}

        {!hasAnyVisible && (
          <div className="tear-glass-v2 rounded-[12px] py-[44px] px-[20px] flex flex-col items-center justify-center gap-[10px] text-center">
            <p className="text-[12.5px] text-white/[0.46]">
              No services matching the current filter.
            </p>
            <button
              type="button"
              onClick={onClearFilter}
              className="h-[28px] px-[12px] rounded-[7px] bg-white/[0.06] hover:bg-white/[0.11] border border-white/[0.10] text-[11.5px] font-medium text-white/[0.82] cursor-pointer transition-colors"
            >
              Reset filter
            </button>
          </div>
        )}
      </div>
    </TearScrollArea>
  );
}
