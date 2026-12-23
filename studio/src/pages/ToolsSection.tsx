import React, { useEffect, useState } from 'react';
import {
  ActionButton,
  CleanToggle,
  PageHeader,
  SectionGroup,
  SettingRow,
} from '../components/SettingRow';
import { useDropStore } from '../store/useDropStore';

export const ToolsSection: React.FC = () => {
  const beamStatus = useDropStore((s) => s.beamStatus);
  const startBeam = useDropStore((s) => s.startBeam);
  const stopBeam = useDropStore((s) => s.stopBeam);
  const approveBeamPair = useDropStore((s) => s.approveBeamPair);
  const denyBeamPair = useDropStore((s) => s.denyBeamPair);

  const shelfItems = useDropStore((s) => s.shelfItems);
  const clearShelf = useDropStore((s) => s.clearShelf);

  const clipboardCount = useDropStore((s) => s.clipboardCount);
  const clipboardItems = useDropStore((s) => s.clipboardItems);
  const refreshClipboard = useDropStore((s) => s.refreshClipboard);
  const clipboardAction = useDropStore((s) => s.clipboardAction);
  const addClipboardSnippet = useDropStore((s) => s.addClipboardSnippet);
  const deleteClipboardSnippet = useDropStore((s) => s.deleteClipboardSnippet);

  const notificationsConfig = useDropStore((s) => s.notificationsConfig);
  const updateNotificationsConfig = useDropStore((s) => s.updateNotificationsConfig);
  const notifications = useDropStore((s) => s.notifications);
  const unreadNotifications = useDropStore((s) => s.unreadNotifications);
  const clearNotifications = useDropStore((s) => s.clearNotifications);
  const dismissNotification = useDropStore((s) => s.dismissNotification);

  const webDrawerConfig = useDropStore((s) => s.webDrawerConfig);
  const webDrawerOpen = useDropStore((s) => s.webDrawerOpen);
  const updateWebDrawerConfig = useDropStore((s) => s.updateWebDrawerConfig);
  const addWebDrawerPreset = useDropStore((s) => s.addWebDrawerPreset);
  const removeWebDrawerPreset = useDropStore((s) => s.removeWebDrawerPreset);
  const openWebDrawer = useDropStore((s) => s.openWebDrawer);
  const closeWebDrawer = useDropStore((s) => s.closeWebDrawer);

  const profiles = useDropStore((s) => s.profiles);
  const activeProfile = useDropStore((s) => s.activeProfile);
  const saveProfile = useDropStore((s) => s.saveProfile);
  const applyProfile = useDropStore((s) => s.applyProfile);
  const deleteProfile = useDropStore((s) => s.deleteProfile);
  const exportBackup = useDropStore((s) => s.exportBackup);
  const importBackup = useDropStore((s) => s.importBackup);

  const [snipTitle, setSnipTitle] = useState('');
  const [snipText, setSnipText] = useState('');
  const [webName, setWebName] = useState('');
  const [webUrl, setWebUrl] = useState('');
  const [profileName, setProfileName] = useState('');
  const [profileApps, setProfileApps] = useState('');

  useEffect(() => {
    void refreshClipboard('all');
  }, [refreshClipboard]);

  return (
    <div className="animate-page-enter mx-auto max-w-[760px] pb-16">
      <PageHeader
        title="Tools"
        subtitle="Zero-install Wi-Fi Phone Deck, OLE File Shelf, DPAPI Clipboard, Web Drawer & Backups."
      />

      <SectionGroup title="Drop Beam & File Shelf">
        <SettingRow
          id="row-drop-beam"
          label="Drop Beam Wi-Fi Bridge"
          description={
            beamStatus.active
              ? `Listening at ${beamStatus.url} · Pairing PIN ${beamStatus.pin} · ${beamStatus.paired_count} device(s)`
              : `Strictly off until needed (0 open ports).${beamStatus.mac_address ? ` MAC ${beamStatus.mac_address}` : ''}`
          }
        >
          {beamStatus.active ? (
            <ActionButton size="sm" variant="danger" onClick={() => void stopBeam()}>
              Stop Beam
            </ActionButton>
          ) : (
            <ActionButton size="sm" variant="primary" onClick={() => void startBeam()}>
              Start Beam
            </ActionButton>
          )}
        </SettingRow>

        {beamStatus.pending_device && (
          <SettingRow
            label={`Pairing Request: ${beamStatus.pending_device.device}`}
            description="Confirm before issuing a 256-bit local session token."
          >
            <div className="flex items-center gap-2">
              <ActionButton
                size="sm"
                variant="primary"
                onClick={() =>
                  void approveBeamPair(beamStatus.pending_device?.request_id)
                }
              >
                Allow
              </ActionButton>
              <ActionButton
                size="sm"
                onClick={() => void denyBeamPair(beamStatus.pending_device?.request_id)}
              >
                Deny
              </ActionButton>
            </div>
          </SettingRow>
        )}

        <SettingRow
          id="row-file-shelf"
          label="OLE Drag-and-Drop File Shelf"
          description={`${shelfItems.length} parked file${shelfItems.length === 1 ? '' : 's'} ready for cross-app drag-out inside Drop Island.`}
          stacked={shelfItems.length > 0}
        >
          <div className="flex items-center justify-between gap-2">
            {shelfItems.length > 0 && (
              <div className="flex flex-wrap gap-1.5">
                {shelfItems.slice(0, 6).map((item) => (
                  <span
                    key={item.id}
                    className="rounded-full border border-white/[0.08] bg-[#111115] px-2.5 py-0.5 font-mono text-[11px] text-[#F4F4F5]"
                  >
                    {item.name}
                  </span>
                ))}
              </div>
            )}
            <ActionButton
              size="sm"
              disabled={shelfItems.length === 0}
              onClick={() => void clearShelf()}
            >
              Clear Shelf
            </ActionButton>
          </div>
        </SettingRow>
      </SectionGroup>

      <SectionGroup
        title={`Encrypted Clipboard & Snippets (${clipboardCount})`}
        right={
          <div className="flex items-center gap-2">
            <ActionButton size="sm" onClick={() => void refreshClipboard('all')}>
              Refresh
            </ActionButton>
            <ActionButton
              size="sm"
              onClick={() => void clipboardAction('clear_unpinned')}
            >
              Clear Unpinned
            </ActionButton>
          </div>
        }
      >
        <SettingRow
          id="row-clipboard"
          label="Add Reusable Pinned Snippet"
          description="DPAPI-encrypted at rest in %LOCALAPPDATA%\\Drop\\clipboard.dat."
          stacked
        >
          <div className="flex flex-wrap items-center gap-2">
            <input
              type="text"
              value={snipTitle}
              onChange={(e) => setSnipTitle(e.target.value)}
              placeholder="Title"
              className="w-32 rounded-full border border-white/[0.08] bg-[#141418] px-3 py-1.5 text-[12px] text-[#F4F4F5] placeholder-[#686870] focus:outline-none"
            />
            <input
              type="text"
              value={snipText}
              onChange={(e) => setSnipText(e.target.value)}
              placeholder="Command, prompt, or snippet text…"
              className="flex-1 min-w-[200px] rounded-full border border-white/[0.08] bg-[#141418] px-3.5 py-1.5 text-[12px] text-[#F4F4F5] placeholder-[#686870] focus:outline-none"
            />
            <ActionButton
              size="sm"
              variant="primary"
              onClick={() => {
                if (!snipText.trim()) return;
                void addClipboardSnippet(snipTitle, snipText);
                setSnipTitle('');
                setSnipText('');
              }}
            >
              Save Snippet
            </ActionButton>
          </div>

          {clipboardItems.length > 0 && (
            <div className="mt-2.5 divide-y divide-white/[0.06] rounded-xl border border-white/[0.07] bg-[#111115]">
              {clipboardItems.slice(0, 6).map((item) => (
                <div
                  key={item.id}
                  className="flex items-center justify-between gap-3 px-3 py-2 text-[12px]"
                >
                  <div className="min-w-0 flex-1">
                    <div className="flex items-center gap-2">
                      <span className="font-mono text-[10px] uppercase text-[#686870]">
                        {item.kind}
                      </span>
                      <span className="truncate font-medium text-[#F4F4F5]">
                        {item.title || item.preview}
                      </span>
                    </div>
                  </div>
                  <div className="flex shrink-0 items-center gap-2">
                    <button
                      type="button"
                      onClick={() => void clipboardAction('recopy', item.id)}
                      className="text-[11px] text-[#8E8E96] hover:text-white"
                    >
                      Recopy
                    </button>
                    <button
                      type="button"
                      onClick={() =>
                        void clipboardAction(item.pinned ? 'unpin' : 'pin', item.id)
                      }
                      className="text-[11px] text-[#8E8E96] hover:text-white"
                    >
                      {item.pinned ? 'Unpin' : 'Pin'}
                    </button>
                    <button
                      type="button"
                      onClick={() =>
                        item.kind === 'snippet'
                          ? void deleteClipboardSnippet(item.id)
                          : void clipboardAction('delete', item.id)
                      }
                      className="text-[11px] text-[#686870] hover:text-red-300"
                    >
                      Delete
                    </button>
                  </div>
                </div>
              ))}
            </div>
          )}
        </SettingRow>
      </SectionGroup>

      <SectionGroup
        title={`Notifications Mirror (${unreadNotifications} unread)`}
        right={
          notifications.length > 0 ? (
            <ActionButton size="sm" onClick={() => void clearNotifications()}>
              Clear All
            </ActionButton>
          ) : undefined
        }
      >
        <SettingRow
          id="row-notifications"
          label="Mirror Windows Toasts & Localhooks"
          description="Captures Windows notifications and POST http://127.0.0.1:47832/v1/notify."
        >
          <CleanToggle
            checked={notificationsConfig.enabled}
            onChange={(enabled) => void updateNotificationsConfig({ enabled })}
            label="Notifications mirror"
          />
        </SettingRow>

        <SettingRow
          label="Morph Drop Island on Arrival"
          description="Display a 2.6s single-line alert pill when a notification arrives."
        >
          <CleanToggle
            checked={notificationsConfig.island_toasts}
            onChange={(island_toasts) =>
              void updateNotificationsConfig({ island_toasts })
            }
            label="Island toast morph"
          />
        </SettingRow>

        {notifications.length > 0 && (
          <SettingRow label="Recent Alerts" stacked>
            <div className="divide-y divide-white/[0.06] rounded-xl border border-white/[0.07] bg-[#111115]">
              {notifications.slice(0, 5).map((n) => (
                <div
                  key={n.id}
                  className="flex items-center justify-between gap-3 px-3 py-2 text-[12px]"
                >
                  <div className="min-w-0">
                    <div className="truncate font-medium text-[#F4F4F5]">
                      {n.app} · {n.title}
                    </div>
                    {n.body && (
                      <div className="truncate text-[11px] text-[#8E8E96]">
                        {n.body}
                      </div>
                    )}
                  </div>
                  <button
                    type="button"
                    onClick={() => void dismissNotification(n.id)}
                    className="shrink-0 text-[11px] text-[#686870] hover:text-white"
                  >
                    Dismiss
                  </button>
                </div>
              ))}
            </div>
          </SettingRow>
        )}
      </SectionGroup>

      <SectionGroup title="Zero-RAM Rounded Web Drawer">
        <SettingRow
          id="row-web-drawer"
          label="Allow Over Fullscreen Games"
          description="Releases 100% WebView2 RAM the instant you close the drawer."
        >
          <div className="flex items-center gap-3">
            <CleanToggle
              checked={webDrawerConfig.over_games}
              onChange={(over_games) => void updateWebDrawerConfig({ over_games })}
              label="Over games"
            />
            {webDrawerOpen ? (
              <ActionButton
                size="sm"
                variant="danger"
                onClick={() => void closeWebDrawer()}
              >
                Close Drawer
              </ActionButton>
            ) : (
              <ActionButton
                size="sm"
                variant="primary"
                onClick={() =>
                  void openWebDrawer(undefined, webDrawerConfig.active_preset_id)
                }
              >
                Open Active
              </ActionButton>
            )}
          </div>
        </SettingRow>

        <SettingRow label="Pinned Web Presets" stacked>
          <div className="flex flex-wrap gap-1.5">
            {webDrawerConfig.presets.map((p) => (
              <div
                key={p.id}
                className="inline-flex items-center gap-1 rounded-full border border-white/[0.08] bg-[#111115] pl-3 pr-1.5 py-1 text-[12px]"
              >
                <button
                  type="button"
                  onClick={() => void openWebDrawer(p.url, p.id)}
                  className="font-medium text-[#F4F4F5] hover:underline"
                >
                  {p.name}
                </button>
                <button
                  type="button"
                  onClick={() => void removeWebDrawerPreset(p.id)}
                  className="ml-1 rounded-full px-1 text-[#686870] hover:text-red-300"
                >
                  ×
                </button>
              </div>
            ))}
          </div>
          <div className="mt-2 flex flex-wrap items-center gap-2">
            <input
              type="text"
              value={webName}
              onChange={(e) => setWebName(e.target.value)}
              placeholder="Name (e.g. Spotify)"
              className="w-36 rounded-full border border-white/[0.08] bg-[#141418] px-3 py-1.5 text-[12px] text-[#F4F4F5] placeholder-[#686870] focus:outline-none"
            />
            <input
              type="url"
              value={webUrl}
              onChange={(e) => setWebUrl(e.target.value)}
              placeholder="https://…"
              className="flex-1 min-w-[200px] rounded-full border border-white/[0.08] bg-[#141418] px-3.5 py-1.5 text-[12px] text-[#F4F4F5] placeholder-[#686870] focus:outline-none"
            />
            <ActionButton
              size="sm"
              onClick={() => {
                if (!webUrl.trim()) return;
                void addWebDrawerPreset(webName || 'Web App', webUrl);
                setWebName('');
                setWebUrl('');
              }}
            >
              Pin URL
            </ActionButton>
          </div>
        </SettingRow>
      </SectionGroup>

      <SectionGroup title="App Profiles & Full Backup">
        <SettingRow
          id="row-profiles-backup"
          label="Setup Profiles"
          description="Auto-switch wallpaper, skin, and Island rules when launching specific .exe apps."
          stacked
        >
          <div className="flex flex-wrap items-center gap-2">
            <input
              type="text"
              value={profileName}
              onChange={(e) => setProfileName(e.target.value)}
              placeholder="Profile name (e.g. Work)"
              className="w-44 rounded-full border border-white/[0.08] bg-[#141418] px-3 py-1.5 text-[12px] text-[#F4F4F5] placeholder-[#686870] focus:outline-none"
            />
            <input
              type="text"
              value={profileApps}
              onChange={(e) => setProfileApps(e.target.value)}
              placeholder="Bound apps (code.exe, figma.exe)"
              className="flex-1 min-w-[180px] rounded-full border border-white/[0.08] bg-[#141418] px-3.5 py-1.5 font-mono text-[11.5px] text-[#F4F4F5] placeholder-[#686870] focus:outline-none"
            />
            <ActionButton
              size="sm"
              variant="primary"
              onClick={() => {
                if (!profileName.trim()) return;
                const apps = profileApps
                  .split(',')
                  .map((s) => s.trim())
                  .filter(Boolean);
                void saveProfile(profileName.trim(), apps, profiles.length === 0);
                setProfileName('');
                setProfileApps('');
              }}
            >
              Save Current
            </ActionButton>
          </div>

          {profiles.length > 0 && (
            <div className="mt-2 flex flex-wrap gap-1.5">
              {profiles.map((prof) => {
                const isAct = activeProfile === prof.name;
                return (
                  <div
                    key={prof.name}
                    className={`inline-flex items-center gap-2 rounded-full border px-3 py-1 text-[12px] ${
                      isAct
                        ? 'border-white bg-white font-semibold text-[#09090B]'
                        : 'border-white/[0.08] bg-[#111115] text-[#F4F4F5]'
                    }`}
                  >
                    <button type="button" onClick={() => void applyProfile(prof.name)}>
                      {prof.name}
                    </button>
                    <button
                      type="button"
                      onClick={() => void deleteProfile(prof.name)}
                      className={isAct ? 'text-[#09090B]/60' : 'text-[#686870] hover:text-red-300'}
                    >
                      ×
                    </button>
                  </div>
                );
              })}
            </div>
          )}
        </SettingRow>

        <SettingRow
          label="Single-File Configuration Backup"
          description="Export or restore all Drop settings, playlists, profiles, and snippets (.dropbackup.json)."
        >
          <div className="flex items-center gap-2">
            <ActionButton size="sm" onClick={() => void importBackup()}>
              Import Backup
            </ActionButton>
            <ActionButton
              size="sm"
              variant="primary"
              onClick={() => void exportBackup()}
            >
              Export Backup
            </ActionButton>
          </div>
        </SettingRow>
      </SectionGroup>
    </div>
  );
};
