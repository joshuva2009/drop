import React, { useEffect, useState } from 'react';
import { AuthModal } from './components/AuthModal';
import { CloudWidgetStoreDrawer } from './components/CloudWidgetStoreDrawer';
import { CommandPalette } from './components/CommandPalette';
import { PackInspectorDrawer } from './components/PackInspectorDrawer';
import { Sidebar } from './components/Sidebar';
import { TitleBar } from './components/TitleBar';
import {
  AppearanceSection,
  IslandSection,
  TaskbarSection,
} from './pages/AppearanceSections';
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
import { WidgetsSection } from './pages/WidgetsSection';
import { useDropStore } from './store/useDropStore';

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

  useEffect(() => {
    void bootstrap();
    const timer = window.setInterval(() => {
      void pollStats();
    }, 2000);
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
            setActiveTab('wallpapers');
            if (first) {
              showToast(
                mediaPaths.length > 1
                  ? `Imported ${mediaPaths.length} media files`
                  : `Imported ${first.filename}`,
                [
                  {
                    label: 'Apply Now',
                    onClick: () => {
                      clearToast();
                      void applyLocalMediaWallpaper(first.path, first.filename);
                    },
                  },
                  {
                    label: 'Add to Playlist',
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

  return (
    <div className="relative flex h-screen w-screen flex-col overflow-hidden bg-[#09090B] text-[#F4F4F5] select-none">
      <TitleBar />

      <div className="flex min-h-0 flex-1 overflow-hidden">
        <Sidebar />

        <main className="flex-1 overflow-y-auto bg-[#09090B] px-8 pt-7 pb-10">
          {activeTab === 'wallpapers' && <WallpapersPage />}
          {activeTab === 'appearance' && <AppearanceSection />}
          {activeTab === 'island' && <IslandSection />}
          {activeTab === 'taskbar' && <TaskbarSection />}
          {activeTab === 'widgets' && <WidgetsSection />}
          {activeTab === 'calls' && <CallsSection />}
          {activeTab === 'streaming' && <StreamingSection />}
          {activeTab === 'gaming' && <GamingSection />}
          {activeTab === 'agents' && <AgentsSection />}
          {activeTab === 'tools' && <ToolsSection />}
          {activeTab === 'keys' && <KeysSection />}
          {activeTab === 'general' && <GeneralSection />}
        </main>
      </div>

      {/* Global Media Drag-and-Drop Overlay */}
      {dragHovering && (
        <div className="pointer-events-none fixed inset-0 z-50 flex items-center justify-center bg-black/65 backdrop-blur-sm">
          <div className="rounded-2xl border border-dashed border-white/35 bg-[#111115]/95 px-8 py-6 text-center">
            <div className="text-[15px] font-medium text-[#F4F4F5]">
              Drop media to import into Wallpapers
            </div>
            <div className="mt-1 font-mono text-[11px] uppercase tracking-[0.08em] text-[#8E8E96]">
              MP4 · WEBM · PNG · JPG · WEBP
            </div>
          </div>
        </div>
      )}

      {/* Drawers & Modals */}
      <PackInspectorDrawer />
      <CloudWidgetStoreDrawer />
      <CommandPalette />
      <AuthModal />

      {/* Monochrome Toast Notification */}
      {toastMessage && (
        <div className="animate-modal-pop fixed right-6 bottom-6 z-50 flex items-center gap-3 rounded-full border border-white/15 bg-[#111115] px-4 py-2 text-[12px] font-medium text-[#F4F4F5] shadow-xl">
          <span>{toastMessage}</span>
          {toastActions.map((act) => (
            <button
              key={act.label}
              type="button"
              onClick={act.onClick}
              className="rounded-full bg-white px-2.5 py-0.5 text-[11px] font-semibold text-[#09090B] transition hover:bg-zinc-200"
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
