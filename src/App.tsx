import { useState } from 'react';
import { TearWindow, type WindowRect } from './components/TearWindow';
import type { NavSectionId } from './navigation';

type WindowStatus = 'open' | 'minimized' | 'closed';

const WALLPAPER_SRC = '/src/assets/images/desktop_wallpaper_dark_1797726116887.jpg';

export function App() {
  const [activeSection, setActiveSection] = useState<NavSectionId>('home');
  const [windowStatus, setWindowStatus] = useState<WindowStatus>('open');
  const [rect, setRect] = useState<WindowRect | null>(null);
  const [wallpaperFailed, setWallpaperFailed] = useState(false);

  return (
    <main
      data-window-status={windowStatus}
      className="relative w-full h-full min-h-screen overflow-hidden flex items-center justify-center bg-[#0d1016]"
    >
      {/* Ambient desktop backdrop so Tear's translucent glass panel (rgba(7,7,7,0.45) + blur) is clearly visible */}
      {!wallpaperFailed ? (
        <img
          src={WALLPAPER_SRC}
          alt=""
          aria-hidden="true"
          referrerPolicy="no-referrer"
          onError={() => setWallpaperFailed(true)}
          className="pointer-events-none select-none absolute inset-0 w-full h-full object-cover"
        />
      ) : (
        <div
          aria-hidden="true"
          className="pointer-events-none absolute inset-0 bg-[radial-gradient(ellipse_at_70%_55%,rgba(148,108,76,0.28),transparent_55%),radial-gradient(ellipse_at_25%_35%,rgba(54,68,94,0.35),transparent_60%),linear-gradient(135deg,#0c0f15_0%,#151923_50%,#0a0c10_100%)]"
        />
      )}

      {/* Tear native desktop window */}
      {windowStatus === 'open' && (
        <TearWindow
          activeSection={activeSection}
          onSelectSection={setActiveSection}
          rect={rect}
          onRectChange={setRect}
          onMinimize={() => setWindowStatus('minimized')}
          onClose={() => setWindowStatus('closed')}
        />
      )}

      {/* Minimal reopen prompt only when window is minimized or closed */}
      {windowStatus !== 'open' && (
        <div className="relative z-10 flex flex-col items-center gap-3 px-6 py-5 rounded-[12px] bg-[#070707]/80 backdrop-blur-xl border border-white/[0.08]">
          <p className="text-[13px] text-[#B8B8B8] m-0">
            {windowStatus === 'minimized' ? 'Tear minimized' : 'Tear closed'}
          </p>
          <button
            type="button"
            onClick={() => setWindowStatus('open')}
            className="px-4 py-2 text-[12.5px] font-medium text-[#E5E5E5] bg-white/[0.08] hover:bg-white/[0.14] rounded-[6px] transition-colors cursor-pointer whitespace-nowrap"
          >
            {windowStatus === 'minimized' ? 'Restore Tear' : 'Launch Tear'}
          </button>
        </div>
      )}
    </main>
  );
}

export default App;
