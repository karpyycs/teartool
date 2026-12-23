import {
  useCallback,
  useRef,
  useState,
  type PointerEvent as ReactPointerEvent,
} from 'react';
import {
  GLASS_PANEL_WIDTH,
  TITLEBAR_HEIGHT,
  WINDOW_RADIUS,
  WINDOW_SIZE,
} from '../instances';
import type { NavSectionId } from '../navigation';
import { CaptionButton } from './CaptionButton';
import { DitherWaveOverlay, type WaveOrigin } from './DitherWaveOverlay';
import {
  DebloatToolbar,
  DebloatView,
  type DebloatSortOption,
} from './DebloatView';
import {
  INITIAL_INSTALLED_APPS,
  type InstalledApp,
} from './debloatApps';
import {
  GeneralToolbar,
  GeneralView,
  type SortOption,
} from './GeneralView';
import { HomeView } from './HomeView';
import { NetworkingView } from './NetworkingView';
import {
  ServicesToolbar,
  ServicesView,
  type ServicesFilterOption,
} from './ServicesView';
import {
  SERVICE_CATEGORIES,
  createInitialDisabledUnits,
  type ServiceCategoryId,
} from './serviceItems';
import { SidebarNav } from './SidebarNav';

export interface WindowRect {
  x: number;
  y: number;
  width: number;
  height: number;
}

interface TearWindowProps {
  activeSection: NavSectionId;
  onSelectSection: (section: NavSectionId) => void;
  rect: WindowRect | null;
  onRectChange: (next: WindowRect) => void;
  onMinimize: () => void;
  onClose: () => void;
}

const MIN_WIDTH = 420;
const MIN_HEIGHT = 300;

export function TearWindow({
  activeSection,
  onSelectSection,
  rect,
  onRectChange,
  onMinimize,
  onClose,
}: TearWindowProps) {
  const windowRef = useRef<HTMLDivElement>(null);
  const [generalQuery, setGeneralQuery] = useState('');
  const [generalSort, setGeneralSort] = useState<SortOption>('default');
  const [debloatQuery, setDebloatQuery] = useState('');
  const [debloatSort, setDebloatSort] = useState<DebloatSortOption>('name-asc');
  const [debloatApps, setDebloatApps] = useState<InstalledApp[]>(() => [
    ...INITIAL_INSTALLED_APPS,
  ]);
  const [debloatRefreshing, setDebloatRefreshing] = useState(false);
  const debloatRefreshTimerRef = useRef<number | null>(null);
  const [waveState, setWaveState] = useState<{
    runId: number;
    origin: WaveOrigin;
  } | null>(null);

  const handleDebloatRefresh = useCallback(() => {
    if (debloatRefreshTimerRef.current !== null) {
      window.clearTimeout(debloatRefreshTimerRef.current);
    }
    setDebloatRefreshing(true);
    debloatRefreshTimerRef.current = window.setTimeout(() => {
      setDebloatRefreshing(false);
      debloatRefreshTimerRef.current = null;
    }, 440);
  }, []);

  const handleUninstallApps = useCallback((ids: readonly string[]) => {
    const removed = new Set(ids);
    setDebloatApps((prev) => prev.filter((app) => !removed.has(app.id)));
  }, []);

  const [servicesQuery, setServicesQuery] = useState('');
  const [servicesFilter, setServicesFilter] =
    useState<ServicesFilterOption>('all');
  const [defenderDisabled, setDefenderDisabled] = useState(false);
  const [disabledServiceUnits, setDisabledServiceUnits] = useState<
    Record<string, boolean>
  >(() => createInitialDisabledUnits());

  const handleToggleServiceUnit = useCallback((unitId: string, next: boolean) => {
    setDisabledServiceUnits((prev) => ({ ...prev, [unitId]: next }));
  }, []);

  const handleToggleServiceSubgroup = useCallback(
    (subgroupId: string, next: boolean) => {
      const sub = SERVICE_CATEGORIES.flatMap((c) => c.subgroups).find(
        (s) => s.id === subgroupId,
      );
      if (!sub || sub.units.length === 0) return;
      setDisabledServiceUnits((prev) => {
        const updated = { ...prev };
        for (const unit of sub.units) {
          updated[unit.id] = next;
        }
        return updated;
      });
    },
    [],
  );

  const handleToggleServiceCategory = useCallback(
    (categoryId: ServiceCategoryId, next: boolean) => {
      const cat = SERVICE_CATEGORIES.find((c) => c.id === categoryId);
      if (!cat) return;
      setDisabledServiceUnits((prev) => {
        const updated = { ...prev };
        for (const sub of cat.subgroups) {
          for (const unit of sub.units) {
            updated[unit.id] = next;
          }
        }
        return updated;
      });
    },
    [],
  );

  const handleResetServices = useCallback(() => {
    setDefenderDisabled(false);
    setDisabledServiceUnits(createInitialDisabledUnits());
  }, []);

  const canResetServices =
    defenderDisabled ||
    Object.keys(disabledServiceUnits).some((key) => {
      const initial = createInitialDisabledUnits();
      return Boolean(disabledServiceUnits[key]) !== Boolean(initial[key]);
    }) ||
    Object.keys(createInitialDisabledUnits()).some(
      (key) => !disabledServiceUnits[key],
    );

  const handleRestoreApps = useCallback(() => {
    setDebloatApps([...INITIAL_INSTALLED_APPS]);
  }, []);

  const handleOptimize = useCallback((buttonRect: DOMRect) => {
    const node = windowRef.current;
    if (!node) return;
    const winRect = node.getBoundingClientRect();
    setWaveState((prev) => ({
      runId: (prev?.runId ?? 0) + 1,
      origin: {
        x: buttonRect.left - winRect.left,
        y: buttonRect.top - winRect.top,
        width: buttonRect.width,
        height: buttonRect.height,
      },
    }));
  }, []);

  const handleWaveComplete = useCallback((finishedRunId: number) => {
    setWaveState((prev) =>
      prev && prev.runId === finishedRunId ? null : prev,
    );
  }, []);

  const startDrag = (event: ReactPointerEvent<HTMLDivElement>) => {
    if (event.button !== 0) return;
    const node = windowRef.current;
    if (!node) return;

    event.preventDefault();
    const bounds = node.getBoundingClientRect();
    const startX = event.clientX;
    const startY = event.clientY;
    const originX = rect ? rect.x : bounds.left;
    const originY = rect ? rect.y : bounds.top;
    const currentWidth = rect ? rect.width : bounds.width;
    const currentHeight = rect ? rect.height : bounds.height;

    const handleMove = (moveEvent: PointerEvent) => {
      const dx = moveEvent.clientX - startX;
      const dy = moveEvent.clientY - startY;
      const maxX = Math.max(0, window.innerWidth - 120);
      const maxY = Math.max(0, window.innerHeight - TITLEBAR_HEIGHT);
      onRectChange({
        x: Math.min(Math.max(originX + dx, -currentWidth + 120), maxX),
        y: Math.min(Math.max(originY + dy, 0), maxY),
        width: currentWidth,
        height: currentHeight,
      });
    };

    const handleUp = () => {
      window.removeEventListener('pointermove', handleMove);
      window.removeEventListener('pointerup', handleUp);
    };

    window.addEventListener('pointermove', handleMove);
    window.addEventListener('pointerup', handleUp);
  };

  const startResize = (event: ReactPointerEvent<HTMLDivElement>) => {
    if (event.button !== 0) return;
    const node = windowRef.current;
    if (!node) return;

    event.preventDefault();
    event.stopPropagation();
    const bounds = node.getBoundingClientRect();
    const startX = event.clientX;
    const startY = event.clientY;
    const originX = rect ? rect.x : bounds.left;
    const originY = rect ? rect.y : bounds.top;
    const originW = rect ? rect.width : bounds.width;
    const originH = rect ? rect.height : bounds.height;

    const handleMove = (moveEvent: PointerEvent) => {
      const nextW = Math.min(
        Math.max(originW + (moveEvent.clientX - startX), MIN_WIDTH),
        window.innerWidth - 16,
      );
      const nextH = Math.min(
        Math.max(originH + (moveEvent.clientY - startY), MIN_HEIGHT),
        window.innerHeight - 16,
      );
      onRectChange({
        x: originX,
        y: originY,
        width: nextW,
        height: nextH,
      });
    };

    const handleUp = () => {
      window.removeEventListener('pointermove', handleMove);
      window.removeEventListener('pointerup', handleUp);
    };

    window.addEventListener('pointermove', handleMove);
    window.addEventListener('pointerup', handleUp);
  };

  const positionClass = rect
    ? 'fixed'
    : 'relative w-[min(900px,calc(100vw-24px))] h-[min(680px,calc(100vh-88px))]';

  return (
    <div
      ref={windowRef}
      role="region"
      aria-label="Tear Window"
      data-testid="tear-window"
      style={
        rect
          ? {
              left: `${rect.x}px`,
              top: `${rect.y}px`,
              width: `${rect.width}px`,
              height: `${rect.height}px`,
              borderRadius: `${WINDOW_RADIUS}px`,
            }
          : {
              maxWidth: `${WINDOW_SIZE.width}px`,
              maxHeight: `${WINDOW_SIZE.height}px`,
              borderRadius: `${WINDOW_RADIUS}px`,
            }
      }
      className={`${positionClass} tear-window-enter flex flex-row overflow-hidden bg-[#070707]/[0.45] backdrop-blur-[28px] backdrop-saturate-[140%] border border-white/[0.08] shadow-[0_28px_80px_rgba(0,0,0,0.65),0_2px_10px_rgba(0,0,0,0.4)]`}
    >
      {/* Left: 220px frosted glass panel (SystemMaterial::Glass over #070707 @ 45%) */}
      <aside
        data-testid="glass-panel"
        style={{ width: `${GLASS_PANEL_WIDTH}px` }}
        className="h-full shrink-0 max-[640px]:!w-[152px] flex flex-col bg-transparent"
      >
        <div className="shrink-0">
          <SidebarNav
            activeSection={activeSection}
            onSelect={onSelectSection}
          />
        </div>

        <div
          data-testid="titlebar-left"
          onPointerDown={startDrag}
          className="w-full flex-1 min-h-0 cursor-grab active:cursor-grabbing select-none"
        />
      </aside>

      {/* Center 1px subtle vertical divider */}
      <div aria-hidden="true" className="w-px h-full shrink-0 bg-white/[0.06]" />

      {/* Right: blank solid main pane (#070707) with top-right window caption buttons */}
      <div
        data-testid="main"
        data-active-section={activeSection}
        className="relative flex-1 min-w-0 h-full bg-[#070707] flex flex-col"
      >
        {(activeSection === 'general' ||
          activeSection === 'debloating' ||
          activeSection === 'services') && (
          <div
            aria-hidden="true"
            className="tear-titlebar-blur pointer-events-none absolute inset-x-0 top-0 z-20 h-[68px] bg-gradient-to-b from-[#070707]/[0.80] via-[#070707]/[0.46] to-transparent"
          />
        )}
        <div
          data-testid="titlebar-right"
          onPointerDown={startDrag}
          style={{
            height: `${
              activeSection === 'general' ||
              activeSection === 'debloating' ||
              activeSection === 'services'
                ? TITLEBAR_HEIGHT + 14
                : TITLEBAR_HEIGHT
            }px`,
          }}
          className={`${
            activeSection === 'general' ||
            activeSection === 'debloating' ||
            activeSection === 'services'
              ? 'absolute inset-x-0 top-0'
              : 'relative shrink-0'
          } z-30 w-full flex items-center cursor-grab active:cursor-grabbing select-none`}
        >
          {activeSection === 'general' ? (
            <GeneralToolbar
              query={generalQuery}
              onQueryChange={setGeneralQuery}
              sort={generalSort}
              onSortChange={setGeneralSort}
            />
          ) : activeSection === 'debloating' ? (
            <DebloatToolbar
              query={debloatQuery}
              onQueryChange={setDebloatQuery}
              sort={debloatSort}
              onSortChange={setDebloatSort}
              refreshing={debloatRefreshing}
              onRefresh={handleDebloatRefresh}
            />
          ) : activeSection === 'services' ? (
            <ServicesToolbar
              query={servicesQuery}
              onQueryChange={setServicesQuery}
              filter={servicesFilter}
              onFilterChange={setServicesFilter}
              canReset={canResetServices}
              onReset={handleResetServices}
            />
          ) : (
            <div className="flex-1 h-full" />
          )}
          <CaptionButton
            id="win-min"
            glyph="─"
            label="Minimize"
            onPress={onMinimize}
          />
          <CaptionButton
            id="win-max"
            glyph="□"
            label="Maximize"
            disabled
          />
          <CaptionButton
            id="win-close"
            glyph="✕"
            label="Close"
            variant="close"
            onPress={onClose}
          />
        </div>

        <div className="w-full flex-1 min-h-0">
          {activeSection === 'home' && <HomeView onOptimize={handleOptimize} />}
          {activeSection === 'general' && (
            <GeneralView query={generalQuery} sort={generalSort} />
          )}
          {activeSection === 'debloating' && (
            <DebloatView
              apps={debloatApps}
              query={debloatQuery}
              sort={debloatSort}
              refreshing={debloatRefreshing}
              onSortChange={setDebloatSort}
              onClearQuery={() => setDebloatQuery('')}
              onUninstallApps={handleUninstallApps}
              onRestoreApps={handleRestoreApps}
            />
          )}
          {activeSection === 'networking' && <NetworkingView />}
          {activeSection === 'services' && (
            <ServicesView
              query={servicesQuery}
              filter={servicesFilter}
              defenderDisabled={defenderDisabled}
              disabledUnits={disabledServiceUnits}
              onToggleDefender={setDefenderDisabled}
              onToggleUnit={handleToggleServiceUnit}
              onToggleSubgroup={handleToggleServiceSubgroup}
              onToggleCategory={handleToggleServiceCategory}
              onClearFilter={() => {
                setServicesQuery('');
                setServicesFilter('all');
              }}
            />
          )}
        </div>
      </div>

      {/* Subtle corner resize grip matching WindowOptions::resizable(true) */}
      <div
        aria-hidden="true"
        onPointerDown={startResize}
        className="absolute right-0 bottom-0 w-3.5 h-3.5 cursor-nwse-resize"
      />

      {/* Full-window pixel maze-dither wave that clears cleanly after Optimized hits */}
      <DitherWaveOverlay
        origin={waveState?.origin ?? null}
        runId={waveState?.runId ?? 0}
        windowRadius={WINDOW_RADIUS}
        onComplete={
          waveState ? () => handleWaveComplete(waveState.runId) : undefined
        }
      />
    </div>
  );
}
