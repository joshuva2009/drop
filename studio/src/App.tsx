import React, { useEffect, useRef, useState } from 'react';
import { AuthModal } from './components/AuthModal';
import { CloudWidgetStoreDrawer } from './components/CloudWidgetStoreDrawer';
import { CommandPalette } from './components/CommandPalette';
import { OnboardingModal } from './components/OnboardingModal';
import { PackInspectorDrawer } from './components/PackInspectorDrawer';
import { SettingsLayout } from './components/SettingsLayout';
import { TitleBar } from './components/TitleBar';
import { CreatorsPage } from './pages/CreatorsPage';
import { TaskbarPage } from './pages/TaskbarPage';
import { IslandPage } from './pages/IslandPage';
import {
  AgentsSection,
  CallsSection,
  GamingSection,
  GeneralSection,
  KeysSection,
  StreamingSection,
} from './pages/SystemSections';
import { ToolsSection } from './pages/ToolsSection';
import { WallpapersPage } from './pages/WallpapersPage';
import { WidgetsPage } from './pages/WidgetsPage';
import { useDropStore } from './store/useDropStore';
import type { NavTab } from './types/drop';

const SETTINGS_PAGES: Partial<Record<NavTab, React.ReactNode>> = {
  general: <GeneralSection />,
  creators: <CreatorsPage />,
  calls: <CallsSection />,
  streaming: <StreamingSection />,
  gaming: <GamingSection />,
  agents: <AgentsSection />,
  tools: <ToolsSection />,
  keys: <KeysSection />,
};

const ACCEPTED_MEDIA_EXTS = /\.(mp4|webm|png|jpe?g|webp)$/i;

export const App: React.FC = () => {
  const activeTab = useDropStore((s) => s.activeTab);
  const setActiveTab = useDropStore((s) => s.setActiveTab);
  const bootstrap = useDropStore((s) => s.bootstrap);
  const pollStats = useDropStore((s) => s.pollStats);
  const importMediaByPath = useDropStore((s) => s.importMediaByPath);
  const applyLocalMediaWallpaper = useDropStore((s) => s.applyLocalMediaWallpaper);
  const addToPlaylist = useDropStore((s) => s.addToPlaylist);
  const showToast = useDropStore((s) => s.showToast);
  const toastMessage = useDropStore((s) => s.toastMessage);
  const toastActions = useDropStore((s) => s.toastActions);
  const clearToast = useDropStore((s) => s.clearToast);

  const [dragHovering, setDragHovering] = useState(false);
  const mainRef = useRef<HTMLElement | null>(null);

  useEffect(() => {
    void bootstrap();
    const timer = window.setInterval(() => {
      if (!document.hidden) {
        void pollStats();
      }
    }, 2500);
    return () => window.clearInterval(timer);
  }, [bootstrap, pollStats]);

  useEffect(() => {
    let unlisten: (() => void) | undefined;
    let mounted = true;
    void (async () => {
      try {
        const { getCurrentWindow } = await import('@tauri-apps/api/window');
        const un = await getCurrentWindow().onDragDropEvent(async (event) => {
          if (!mounted) return;
          if (event.payload.type === 'enter' || event.payload.type === 'over') {
            setDragHovering(true);
          } else if (event.payload.type === 'leave') {
            setDragHovering(false);
          } else if (event.payload.type === 'drop') {
            setDragHovering(false);
            const mediaPaths = event.payload.paths.filter((p) =>
              ACCEPTED_MEDIA_EXTS.test(p),
            );
            if (mediaPaths.length === 0) {
              showToast('Drop supports .mp4, .webm, .png, .jpg, or .webp files');
              return;
            }
            const first = await importMediaByPath(mediaPaths[0], { applyNow: false });
            for (const extra of mediaPaths.slice(1)) {
              await importMediaByPath(extra, { applyNow: false });
            }
            if (useDropStore.getState().activeTab === 'creators') {
              window.dispatchEvent(
                new CustomEvent('drop:creator-media-picked', { detail: mediaPaths[0] }),
              );
            } else {
              setActiveTab('wallpapers');
            }
            if (first) {
              showToast(
                mediaPaths.length > 1
                  ? `Imported ${mediaPaths.length} media files`
                  : `Imported ${first.filename}`,
                [
                  {
                    label: 'Use now',
                    onClick: () => {
                      clearToast();
                      void applyLocalMediaWallpaper(first.path, first.filename);
                    },
                  },
                  {
                    label: 'Add to playlist',
                    onClick: () => {
                      clearToast();
                      for (const p of mediaPaths) {
                        void addToPlaylist(p);
                      }
                    },
                  },
                ],
              );
            }
          }
        });
        unlisten = un;
      } catch {
        // Browser dev fallback without Tauri runtime
      }
    })();
    return () => {
      mounted = false;
      if (unlisten) unlisten();
    };
  }, [
    addToPlaylist,
    applyLocalMediaWallpaper,
    clearToast,
    importMediaByPath,
    setActiveTab,
    showToast,
  ]);

  const settingsPage = SETTINGS_PAGES[activeTab];

  // Each place opens at its top rather than wherever the last one was scrolled to.
  useEffect(() => {
    mainRef.current?.scrollTo(0, 0);
  }, [activeTab]);

  return (
    <div className="relative flex h-screen w-screen flex-col overflow-hidden bg-paper text-ink select-none">
      <TitleBar />

      <main ref={mainRef} className="min-h-0 flex-1 overflow-y-auto px-14">
        {activeTab === 'wallpapers' && <WallpapersPage />}
        {activeTab === 'island' && <IslandPage />}
        {activeTab === 'widgets' && <WidgetsPage />}
        {activeTab === 'taskbar' && <TaskbarPage />}
        {settingsPage && <SettingsLayout>{settingsPage}</SettingsLayout>}
      </main>

      {dragHovering && (
        <div className="pointer-events-none fixed inset-0 z-50 flex items-center justify-center bg-paper/90">
          <div className="border-2 border-dashed border-ink px-16 py-14 text-center">
            <div className="font-display text-page">Drop it here</div>
            <div className="mt-2 text-title text-mute">MP4, WebM, PNG, JPG or WebP</div>
          </div>
        </div>
      )}

      <PackInspectorDrawer />
      <CloudWidgetStoreDrawer />
      <CommandPalette />
      <OnboardingModal />
      <AuthModal />

      {toastMessage && (
        <div
          role="status"
          className="animate-modal-pop fixed bottom-7 left-1/2 z-50 flex max-w-[640px] -translate-x-1/2 items-center gap-4 rounded-full bg-ink py-3 pr-4 pl-6 text-body font-medium text-paper shadow-[0_16px_40px_rgba(15,18,25,0.25)]"
        >
          <span className="pr-2">{toastMessage}</span>
          {toastActions.map((act) => (
            <button
              key={act.label}
              type="button"
              onClick={act.onClick}
              className="h-8 shrink-0 rounded-full bg-paper px-3.5 text-body font-medium text-ink transition-colors hover:bg-line"
            >
              {act.label}
            </button>
          ))}
        </div>
      )}
    </div>
  );
};

export default App;
