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
    <div className="animate-page-enter">
      <PageHeader
        title="Tools"
        subtitle="Phone link, file shelf, clipboard and backups."
      />

      <SectionGroup title="Files">
        <SettingRow
          id="row-drop-beam"
          label="Drop Beam"
          description={
            beamStatus.active
              ? `Open ${beamStatus.url} on your phone and enter ${beamStatus.pin}. ${beamStatus.paired_count} connected.`
              : `Send files and control Drop from your phone. Off until you start it.${beamStatus.mac_address ? ` MAC ${beamStatus.mac_address}` : ''}`
          }
        >
          {beamStatus.active ? (
            <ActionButton size="sm" variant="danger" onClick={() => void stopBeam()}>
              Stop
            </ActionButton>
          ) : (
            <ActionButton size="sm" variant="primary" onClick={() => void startBeam()}>
              Start
            </ActionButton>
          )}
        </SettingRow>

        {beamStatus.pending_device && (
          <SettingRow
            label={`${beamStatus.pending_device.device} wants to connect`}
            description="Allow this phone to connect?"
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
          label="File shelf"
          description={`Holds files in the island while you move between apps. ${shelfItems.length} on it now.`}
          stacked={shelfItems.length > 0}
        >
          <div className="flex items-center justify-between gap-2">
            {shelfItems.length > 0 && (
              <div className="flex flex-wrap gap-1.5">
                {shelfItems.slice(0, 6).map((item) => (
                  <span
                    key={item.id}
                    className="rounded-full border border-line bg-wash px-2.5 py-0.5 text-caption text-ink"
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
              Clear
            </ActionButton>
          </div>
        </SettingRow>
      </SectionGroup>

      <SectionGroup
        title={`Clipboard (${clipboardCount})`}
        right={
          <div className="flex items-center gap-2">
            <ActionButton size="sm" onClick={() => void refreshClipboard('all')}>
              Refresh
            </ActionButton>
            <ActionButton
              size="sm"
              onClick={() => void clipboardAction('clear_unpinned')}
            >
              Clear unpinned
            </ActionButton>
          </div>
        }
      >
        <SettingRow
          id="row-clipboard"
          label="New snippet"
          description="Text you reuse often. Stored encrypted on this PC."
          stacked
        >
          <div className="flex flex-wrap items-center gap-2">
            <input
              type="text"
              value={snipTitle}
              onChange={(e) => setSnipTitle(e.target.value)}
              placeholder="Title"
              className="w-32 rounded-full border border-edge bg-paper px-3 h-10 text-body text-ink"
            />
            <input
              type="text"
              value={snipText}
              onChange={(e) => setSnipText(e.target.value)}
              placeholder="Text to keep"
              className="flex-1 min-w-[200px] rounded-full border border-edge bg-paper px-3.5 h-10 text-body text-ink"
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
              Save
            </ActionButton>
          </div>

          {clipboardItems.length > 0 && (
            <div className="mt-2.5 divide-y divide-line rounded-[2px] border border-line bg-wash">
              {clipboardItems.slice(0, 6).map((item) => (
                <div
                  key={item.id}
                  className="flex items-center justify-between gap-3 px-3 py-2 text-body"
                >
                  <div className="min-w-0 flex-1">
                    <div className="flex items-center gap-2">
                      <span className="text-caption text-mute">
                        {item.kind}
                      </span>
                      <span className="truncate font-medium text-ink">
                        {item.title || item.preview}
                      </span>
                    </div>
                  </div>
                  <div className="flex shrink-0 items-center gap-2">
                    <button
                      type="button"
                      onClick={() => void clipboardAction('recopy', item.id)}
                      className="text-caption text-mute hover:text-ink"
                    >
                      Copy
                    </button>
                    <button
                      type="button"
                      onClick={() =>
                        void clipboardAction(item.pinned ? 'unpin' : 'pin', item.id)
                      }
                      className="text-caption text-mute hover:text-ink"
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
                      className="text-caption text-mute hover:text-danger"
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
        title={`Notifications (${unreadNotifications} unread)`}
        right={
          notifications.length > 0 ? (
            <ActionButton size="sm" onClick={() => void clearNotifications()}>
              Clear all
            </ActionButton>
          ) : undefined
        }
      >
        <SettingRow
          id="row-notifications"
          label="Collect notifications"
          description="Keeps Windows notifications in the island."
        >
          <CleanToggle
            checked={notificationsConfig.enabled}
            onChange={(enabled) => void updateNotificationsConfig({ enabled })}
            label="Collect notifications"
          />
        </SettingRow>

        <SettingRow
          label="Show new ones"
          description="The island opens briefly when one arrives."
        >
          <CleanToggle
            checked={notificationsConfig.island_toasts}
            onChange={(island_toasts) =>
              void updateNotificationsConfig({ island_toasts })
            }
            label="Show new ones"
          />
        </SettingRow>

        {notifications.length > 0 && (
          <SettingRow label="Recent" stacked>
            <div className="divide-y divide-line rounded-[2px] border border-line bg-wash">
              {notifications.slice(0, 5).map((n) => (
                <div
                  key={n.id}
                  className="flex items-center justify-between gap-3 px-3 py-2 text-body"
                >
                  <div className="min-w-0">
                    <div className="truncate font-medium text-ink">
                      {n.app} · {n.title}
                    </div>
                    {n.body && (
                      <div className="truncate text-caption text-mute">
                        {n.body}
                      </div>
                    )}
                  </div>
                  <button
                    type="button"
                    onClick={() => void dismissNotification(n.id)}
                    className="shrink-0 text-caption text-mute hover:text-ink"
                  >
                    Dismiss
                  </button>
                </div>
              ))}
            </div>
          </SettingRow>
        )}
      </SectionGroup>

      <SectionGroup title="Web drawer">
        <SettingRow
          id="row-web-drawer"
          label="Open over games"
          description="Uses no memory once you close it."
        >
          <div className="flex items-center gap-3">
            <CleanToggle
              checked={webDrawerConfig.over_games}
              onChange={(over_games) => void updateWebDrawerConfig({ over_games })}
              label="Open over games"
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
                Open drawer
              </ActionButton>
            )}
          </div>
        </SettingRow>

        <SettingRow label="Pinned sites" stacked>
          <div className="flex flex-wrap gap-1.5">
            {webDrawerConfig.presets.map((p) => (
              <div
                key={p.id}
                className="inline-flex items-center gap-1 rounded-full border border-line bg-wash pl-3 pr-1.5 py-1 text-body"
              >
                <button
                  type="button"
                  onClick={() => void openWebDrawer(p.url, p.id)}
                  className="font-medium text-ink hover:underline"
                >
                  {p.name}
                </button>
                <button
                  type="button"
                  onClick={() => void removeWebDrawerPreset(p.id)}
                  className="ml-1 rounded-full px-1 text-mute hover:text-danger"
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
              placeholder="Name"
              className="w-36 rounded-full border border-edge bg-paper px-3 h-10 text-body text-ink"
            />
            <input
              type="url"
              value={webUrl}
              onChange={(e) => setWebUrl(e.target.value)}
              placeholder="https://…"
              className="flex-1 min-w-[200px] rounded-full border border-edge bg-paper px-3.5 h-10 text-body text-ink"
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
              Pin
            </ActionButton>
          </div>
        </SettingRow>
      </SectionGroup>

      <SectionGroup title="Profiles and backup">
        <SettingRow
          id="row-profiles-backup"
          label="Profiles"
          description="Switch wallpaper and island when certain apps open."
          stacked
        >
          <div className="flex flex-wrap items-center gap-2">
            <input
              type="text"
              value={profileName}
              onChange={(e) => setProfileName(e.target.value)}
              placeholder="Name"
              className="w-44 rounded-full border border-edge bg-paper px-3 h-10 text-body text-ink"
            />
            <input
              type="text"
              value={profileApps}
              onChange={(e) => setProfileApps(e.target.value)}
              placeholder="code.exe, figma.exe"
              className="flex-1 min-w-[180px] rounded-full border border-edge bg-paper px-3.5 h-10 font-mono text-body text-ink"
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
              Save
            </ActionButton>
          </div>

          {profiles.length > 0 && (
            <div className="mt-2 flex flex-wrap gap-1.5">
              {profiles.map((prof) => {
                const isAct = activeProfile === prof.name;
                return (
                  <div
                    key={prof.name}
                    className={`inline-flex items-center gap-2 rounded-full border h-9 px-3.5 text-body ${
                      isAct
                        ? 'border-ink bg-ink font-medium text-paper'
                        : 'border-line bg-wash text-ink'
                    }`}
                  >
                    <button type="button" onClick={() => void applyProfile(prof.name)}>
                      {prof.name}
                    </button>
                    <button
                      type="button"
                      onClick={() => void deleteProfile(prof.name)}
                      className={isAct ? 'text-paper/75' : 'text-mute hover:text-danger'}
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
          label="Backup"
          description="Everything in one file: settings, playlists, profiles and snippets."
        >
          <div className="flex items-center gap-2">
            <ActionButton size="sm" onClick={() => void importBackup()}>
              Restore
            </ActionButton>
            <ActionButton
              size="sm"
              variant="primary"
              onClick={() => void exportBackup()}
            >
              Back up
            </ActionButton>
          </div>
        </SettingRow>
      </SectionGroup>
    </div>
  );
};
