import React, { useState } from 'react';
import { IslandPreviewStage } from '../components/IslandPreview';
import { MusicBar } from '../components/MusicBar';
import { AccentPicker, PictureOption } from '../components/Pickers';
import {
  ActionButton,
  CleanSlider,
  CleanToggle,
  Disclosure,
  SegmentedPill,
  SettingRow,
} from '../components/SettingRow';
import {
  DEFAULT_ISLAND_TABS,
  DEFAULT_TODAY_CARDS,
  ISLAND_TABS,
  MAX_ISLAND_TABS,
  MAX_TODAY_CARDS,
} from '../lib/islandTabs';
import {
  DEFAULT_ACCENT,
  FEATURED_FINISHES,
  FINISHES,
  FINISH_GROUPS,
  SEE_THROUGH,
  islandAccent,
  type IslandFinish,
} from '../lib/islandFinishes';
import { useDropStore } from '../store/useDropStore';
import type {
  IslandMotionMode,
  IslandScrubberStyle,
  IslandStyle,
  RestingMusicStyle,
} from '../types/drop';

const MUSIC_BARS: { id: IslandScrubberStyle; label: string }[] = [
  { id: 'wave', label: 'Wave' },
  { id: 'waveform', label: 'Bars' },
  { id: 'dots', label: 'Dots' },
  { id: 'bar', label: 'Line' },
];

export const IslandPage: React.FC = () => {
  const island = useDropStore((s) => s.island);
  const updateIslandConfig = useDropStore((s) => s.updateIslandConfig);
  const resetIslandCenter = useDropStore((s) => s.resetIslandCenter);
  const setIslandQuickApp = useDropStore((s) => s.setIslandQuickApp);
  const removeIslandQuickApp = useDropStore((s) => s.removeIslandQuickApp);
  const focusState = useDropStore((s) => s.focusState);
  const configureFocus = useDropStore((s) => s.configureFocus);
  const reminders = useDropStore((s) => s.reminders);
  const addReminder = useDropStore((s) => s.addReminder);
  const completeReminder = useDropStore((s) => s.completeReminder);
  const deleteReminder = useDropStore((s) => s.deleteReminder);
  const calendar = useDropStore((s) => s.calendar);
  const addCalendarEvent = useDropStore((s) => s.addCalendarEvent);
  const removeCalendarEvent = useDropStore((s) => s.removeCalendarEvent);
  const setCalendarIcsUrl = useDropStore((s) => s.setCalendarIcsUrl);
  const refreshCalendar = useDropStore((s) => s.refreshCalendar);

  const [remTitle, setRemTitle] = useState('');
  const [remMinutes, setRemMinutes] = useState(15);
  const [icsDraft, setIcsDraft] = useState(calendar.ics_url || '');
  const [calTitle, setCalTitle] = useState('');
  const [calInMin, setCalInMin] = useState(15);
  const [calDurMin, setCalDurMin] = useState(30);
  const [calUrl, setCalUrl] = useState('');
  const [appSlot, setAppSlot] = useState(0);
  const [appName, setAppName] = useState('');
  const [appPath, setAppPath] = useState('');

  const tabs = (island.nav_tabs ?? DEFAULT_ISLAND_TABS).slice(0, MAX_ISLAND_TABS);
  const toggleTab = (id: string) => {
    const next = tabs.includes(id) ? tabs.filter((t) => t !== id) : [...tabs, id];
    // Keep them in one fixed order, so the strip never shuffles.
    void updateIslandConfig({
      nav_tabs: ISLAND_TABS.map((t) => t.id).filter((t) => next.includes(t)),
    });
  };

  const bentoOptions = [
    { id: 'weather', label: 'Weather' },
    { id: 'calendar', label: 'Next meeting' },
    { id: 'worldclock', label: 'Clock' },
    { id: 'todo', label: 'To-do' },
    { id: 'focus_timer', label: 'Focus timer' },
    { id: 'battery', label: 'Battery' },
    { id: 'pc_stats', label: 'PC load' },
  ];
  const selectedBento = (
    island.bento_cards?.length ? island.bento_cards : DEFAULT_TODAY_CARDS
  ).slice(0, MAX_TODAY_CARDS);

  // Picking a third card swaps out the older of the two.
  const toggleBentoCard = (id: string) => {
    const next = selectedBento.includes(id)
      ? selectedBento.filter((x) => x !== id)
      : [...selectedBento, id].slice(-MAX_TODAY_CARDS);
    if (next.length > 0) void updateIslandConfig({ bento_cards: next });
  };

  const offset = island.offset_x ?? 0;
  const [allFinishes, setAllFinishes] = useState(
    () => !FEATURED_FINISHES.includes(island.theme),
  );

  const finishGrid = (finishes: IslandFinish[]) => (
    <div className="grid grid-cols-4 gap-x-3 gap-y-5">
      {finishes.map((f) => (
        <PictureOption
          key={f.id}
          label={f.label}
          active={island.theme === f.id}
          background={f.swatch}
          onClick={() =>
            void updateIslandConfig({ theme: f.id, acrylic_backdrop: SEE_THROUGH.has(f.id) })
          }
        />
      ))}
    </div>
  );

  return (
    <div className="animate-page-enter mx-auto grid max-w-[1328px] grid-cols-[minmax(416px,1fr)_minmax(440px,1fr)] gap-x-14 pt-6 pb-16 xl:gap-x-[72px]">
      <div className="sticky top-6 self-start">
        <IslandPreviewStage />
      </div>

      <div className="min-w-0">
        <header id="row-island-enable" className="mb-4 flex items-center justify-between gap-6">
          <h1 className="font-display text-hero leading-[1.05] tracking-[-0.013em]">Island</h1>
          <CleanToggle
            checked={island.enabled}
            onChange={(enabled) => void updateIslandConfig({ enabled })}
            label="Show the island"
          />
        </header>

        <div className="mb-10 divide-y divide-line">
          <SettingRow id="row-island-shape" label="Shape">
            <SegmentedPill<IslandStyle>
              value={island.style}
              onChange={(style) => void updateIslandConfig({ style })}
              options={[
                { value: 'notch', label: 'Notch' },
                { value: 'pill', label: 'Pill' },
                { value: 'line', label: 'Line' },
              ]}
            />
          </SettingRow>

          <SettingRow id="row-island-surface" label="Finish" stacked>
            {allFinishes ? (
              <div className="space-y-7">
                {FINISH_GROUPS.map((g) => (
                  <div key={g.title}>
                    <h3 className="mb-3 text-body text-mute">{g.title}</h3>
                    {finishGrid(g.finishes)}
                  </div>
                ))}
              </div>
            ) : (
              finishGrid(FINISHES.filter((f) => FEATURED_FINISHES.includes(f.id)))
            )}
            <ActionButton
              size="sm"
              variant="ghost"
              className="-ml-4"
              aria-expanded={allFinishes}
              onClick={() => setAllFinishes((v) => !v)}
            >
              {allFinishes ? 'Show fewer' : `Show all ${FINISHES.length} finishes`}
            </ActionButton>
          </SettingRow>

          <SettingRow
            id="row-island-accent"
            label="Accent"
            description={
              island.theme === 'sync'
                ? 'Taken from your wallpaper while the finish is Match wallpaper.'
                : 'Colors the music bar and small highlights.'
            }
            stacked
          >
            <AccentPicker
              value={island.accent_hex ?? DEFAULT_ACCENT}
              auto={{
                value: DEFAULT_ACCENT,
                name: 'Same as the finish',
                color: islandAccent(island.theme),
              }}
              onChange={(accent_hex) => void updateIslandConfig({ accent_hex })}
            />
          </SettingRow>

          <SettingRow id="row-scrubber-style" label="Music bar" stacked>
            <div className="grid grid-cols-4 gap-3">
              {MUSIC_BARS.map(({ id, label }) => {
                const active = (island.scrubber_style ?? 'wave') === id;
                return (
                  <PictureOption
                    key={id}
                    label={label}
                    active={active}
                    onClick={() => void updateIslandConfig({ scrubber_style: id })}
                  >
                    <MusicBar
                      style={id}
                      width={80}
                      progress={0.6}
                      moving={active && island.motion_mode !== 'battery_saver'}
                      fill="var(--color-ink)"
                      empty="color-mix(in srgb, var(--color-ink) 20%, transparent)"
                    />
                  </PictureOption>
                );
              })}
            </div>
          </SettingRow>

          <SettingRow
            id="row-island-tabs"
            label="What it shows"
            description={`Pick up to ${MAX_ISLAND_TABS}. To swap one, take one out first. Calls, alerts, agents and recordings still show up on their own while active.`}
            stacked
          >
            <div className="flex flex-wrap gap-1.5">
              {ISLAND_TABS.map(({ id, label, Icon }) => {
                const on = tabs.includes(id);
                const locked = on ? tabs.length === 1 : tabs.length >= MAX_ISLAND_TABS;
                return (
                  <button
                    key={id}
                    type="button"
                    aria-pressed={on}
                    disabled={locked}
                    onClick={() => toggleTab(id)}
                    className={`inline-flex h-9 items-center gap-2 rounded-full border px-3.5 text-body transition-colors ${
                      on
                        ? 'border-ink bg-ink font-medium text-paper'
                        : 'border-line text-mute enabled:hover:border-ink enabled:hover:text-ink disabled:cursor-not-allowed'
                    }`}
                  >
                    <Icon className="h-4 w-4" strokeWidth={1.75} />
                    {label}
                  </button>
                );
              })}
            </div>
          </SettingRow>

          <SettingRow
            id="row-island-smart-dodge"
            label="Tuck away over apps"
            description="Shrinks to a thin line when a window is on top."
          >
            <CleanToggle
              checked={island.smart_dodge ?? true}
              onChange={(smart_dodge) => void updateIslandConfig({ smart_dodge })}
              label="Tuck away over apps"
            />
          </SettingRow>

          <SettingRow
            id="row-island-fullscreen"
            label="Hide in full screen"
            description="Stays out of games and films."
          >
            <CleanToggle
              checked={island.hide_on_fullscreen}
              onChange={(hide_on_fullscreen) => void updateIslandConfig({ hide_on_fullscreen })}
              label="Hide in full screen"
            />
          </SettingRow>
        </div>

        <div>
          <Disclosure
            title="Music and motion"
            hint="Lyrics, resting style and position"
            rowIds={['row-island-lyrics', 'row-resting-music', 'row-island-motion', 'row-island-offset']}
          >
            <SettingRow
              id="row-island-lyrics"
              label="Show lyrics"
              description="The line being sung replaces the artist name."
            >
              <CleanToggle
                checked={island.lyrics_enabled}
                onChange={(lyrics_enabled) => void updateIslandConfig({ lyrics_enabled })}
                label="Show lyrics"
              />
            </SettingRow>

            <SettingRow id="row-resting-music" label="While playing">
              <SegmentedPill<RestingMusicStyle>
                size="sm"
                value={island.resting_music_style ?? 'vinyl'}
                onChange={(resting_music_style) => void updateIslandConfig({ resting_music_style })}
                options={[
                  { value: 'vinyl', label: 'Record' },
                  { value: 'waveform', label: 'Wave' },
                ]}
              />
            </SettingRow>

            <SettingRow
              id="row-island-motion"
              label="Motion"
              description="Smoother motion uses a little more power."
            >
              <SegmentedPill<IslandMotionMode>
                size="sm"
                value={island.motion_mode ?? 'fluid'}
                onChange={(motion_mode) => void updateIslandConfig({ motion_mode })}
                options={[
                  { value: 'fluid', label: 'Fluid' },
                  { value: 'balanced', label: 'Balanced' },
                  { value: 'battery_saver', label: 'Saver' },
                ]}
              />
            </SettingRow>

            <SettingRow id="row-island-offset" label="Position">
              {offset !== 0 && (
                <ActionButton size="sm" variant="ghost" onClick={() => void resetIslandCenter()}>
                  Center
                </ActionButton>
              )}
              <CleanSlider
                value={offset}
                min={-600}
                max={600}
                step={8}
                onChange={(offset_x) => void updateIslandConfig({ offset_x })}
                formatValue={(v) =>
                  v === 0 ? 'Center' : `${Math.abs(v)} px ${v < 0 ? 'left' : 'right'}`
                }
                ariaLabel="Island position"
              />
            </SettingRow>
          </Disclosure>
          <Disclosure
            title="Alerts and reminders"
            hint="Copied text, water breaks and your own reminders"
            rowIds={['row-island-behavior', 'row-island-hydration']}
          >
            <SettingRow
              id="row-island-behavior"
              label="Show what I copy"
              description="Briefly shows copied text, links and files."
            >
              <CleanToggle
                checked={island.clipboard_alerts}
                onChange={(clipboard_alerts) => void updateIslandConfig({ clipboard_alerts })}
                label="Show what I copy"
              />
            </SettingRow>

            {island.hide_on_fullscreen && (
              <SettingRow
                label="Still show reminders"
                description="Reminders appear even while the island is hidden."
              >
                <CleanToggle
                  checked={island.reminders_over_fullscreen ?? true}
                  onChange={(reminders_over_fullscreen) =>
                    void updateIslandConfig({ reminders_over_fullscreen })
                  }
                  label="Still show reminders in full screen"
                />
              </SettingRow>
            )}

            <SettingRow
              id="row-island-hydration"
              label="Water reminder"
              description="A gentle nudge to drink something."
            >
              <SegmentedPill
                size="sm"
                value={String(focusState.hydration_interval_min)}
                onChange={(v) => void configureFocus({ hydration_interval_min: Number(v) })}
                options={[
                  { value: '0', label: 'Off' },
                  { value: '30', label: '30m' },
                  { value: '45', label: '45m' },
                  { value: '60', label: '60m' },
                ]}
              />
            </SettingRow>

            <SettingRow
              label="New reminder"
              description={
                reminders.length === 0
                  ? 'Pops up in the island when it is time.'
                  : `${reminders.length} reminder${reminders.length === 1 ? '' : 's'} set.`
              }
              stacked
            >
              <div className="flex flex-wrap items-center gap-2">
                <input
                  type="text"
                  value={remTitle}
                  onChange={(e) => setRemTitle(e.target.value)}
                  placeholder="Stretch, standup, deploy check…"
                  className="flex-1 min-w-[200px] rounded-full border border-edge bg-paper px-3.5 h-10 text-body text-ink focus:border-ink"
                />
                <select
                  value={remMinutes}
                  onChange={(e) => setRemMinutes(Number(e.target.value))}
                  className="rounded-full border border-edge bg-paper px-3 h-10 text-body text-ink"
                >
                  <option value={5}>5 min</option>
                  <option value={15}>15 min</option>
                  <option value={30}>30 min</option>
                  <option value={60}>1 hour</option>
                </select>
                <ActionButton
                  size="sm"
                  variant="primary"
                  onClick={() => {
                    if (!remTitle.trim()) return;
                    void addReminder(remTitle.trim(), remMinutes * 60, 'none');
                    setRemTitle('');
                  }}
                >
                  Set
                </ActionButton>
              </div>
              {reminders.length > 0 && (
                <div className="mt-2 space-y-1.5">
                  {reminders.slice(0, 4).map((r) => (
                    <div
                      key={r.id}
                      className="flex items-center justify-between rounded-[2px] border border-line bg-wash px-3 py-1.5 text-body"
                    >
                      <span className={r.done ? 'line-through text-mute' : 'text-ink'}>
                        {r.title}
                      </span>
                      <div className="flex items-center gap-2">
                        {!r.done && (
                          <button
                            type="button"
                            onClick={() => void completeReminder(r.id)}
                            className="text-caption text-mute hover:text-ink"
                          >
                            Done
                          </button>
                        )}
                        <button
                          type="button"
                          onClick={() => void deleteReminder(r.id)}
                          className="text-caption text-mute hover:text-danger"
                        >
                          Remove
                        </button>
                      </div>
                    </div>
                  ))}
                </div>
              )}
            </SettingRow>
          </Disclosure>
          <Disclosure
            title="Today and calendar"
            hint="Which cards you see, and your meetings"
            rowIds={['row-island-bento', 'row-island-calendar']}
          >
            <SettingRow
              id="row-island-bento"
              label="Today cards"
              description="One or two, shown on the Today tab."
              stacked
            >
              <div className="flex flex-wrap gap-1.5">
                {bentoOptions.map((opt) => {
                  const active = selectedBento.includes(opt.id);
                  return (
                    <button
                      key={opt.id}
                      type="button"
                      onClick={() => toggleBentoCard(opt.id)}
                      className={`rounded-full border h-9 px-3.5 text-body transition ${
                        active
                          ? 'border-ink bg-ink font-medium text-paper'
                          : 'border-line bg-paper text-mute hover:text-ink'
                      }`}
                    >
                      {opt.label}
                    </button>
                  );
                })}
              </div>
            </SettingRow>

            <SettingRow
              id="row-island-calendar"
              label="Calendar link"
              description="Paste the .ics address from Google Calendar or Outlook to see what is next."
              stacked
            >
              <div className="flex flex-wrap items-center gap-2">
                <input
                  type="text"
                  value={icsDraft}
                  onChange={(e) => setIcsDraft(e.target.value)}
                  placeholder="https://calendar.google.com/calendar/ical/.../basic.ics"
                  className="flex-1 min-w-[240px] rounded-full border border-edge bg-paper px-3.5 h-10 font-mono text-body text-ink focus:border-ink"
                />
                <ActionButton
                  size="sm"
                  variant="primary"
                  onClick={() => void setCalendarIcsUrl(icsDraft)}
                >
                  Save
                </ActionButton>
                {calendar.ics_url && (
                  <ActionButton size="sm" onClick={() => void refreshCalendar()}>
                    Refresh
                  </ActionButton>
                )}
              </div>
            </SettingRow>

            <SettingRow
              label="Add a meeting"
              description="Counts down in the island, with a join button if you add a link."
              stacked
            >
              <div className="flex flex-wrap items-center gap-2">
                <input
                  type="text"
                  value={calTitle}
                  onChange={(e) => setCalTitle(e.target.value)}
                  placeholder="Design Sync"
                  className="w-40 rounded-full border border-edge bg-paper px-3 h-10 text-body text-ink focus:border-ink"
                />
                <select
                  value={calInMin}
                  onChange={(e) => setCalInMin(Number(e.target.value))}
                  className="rounded-full border border-edge bg-paper px-3 h-10 text-body text-ink"
                >
                  <option value={5}>In 5 min</option>
                  <option value={15}>In 15 min</option>
                  <option value={30}>In 30 min</option>
                  <option value={60}>In 1 hour</option>
                  <option value={120}>In 2 hours</option>
                </select>
                <select
                  value={calDurMin}
                  onChange={(e) => setCalDurMin(Number(e.target.value))}
                  className="rounded-full border border-edge bg-paper px-3 h-10 text-body text-ink"
                >
                  <option value={15}>15m</option>
                  <option value={30}>30m</option>
                  <option value={60}>60m</option>
                </select>
                <input
                  type="text"
                  value={calUrl}
                  onChange={(e) => setCalUrl(e.target.value)}
                  placeholder="https://meet.google.com/..."
                  className="flex-1 min-w-[170px] rounded-full border border-edge bg-paper px-3 h-10 font-mono text-body text-ink focus:border-ink"
                />
                <ActionButton
                  size="sm"
                  variant="primary"
                  onClick={() => {
                    if (!calTitle.trim()) return;
                    const startEpoch = Math.floor(Date.now() / 1000) + calInMin * 60;
                    void addCalendarEvent(calTitle.trim(), startEpoch, calDurMin, calUrl.trim());
                    setCalTitle('');
                    setCalUrl('');
                  }}
                >
                  Add
                </ActionButton>
              </div>
              {(calendar.upcoming ?? []).length > 0 && (
                <div className="mt-2 space-y-1.5">
                  {calendar.upcoming.slice(0, 4).map((ev) => (
                    <div
                      key={ev.id}
                      className="flex items-center justify-between rounded-[2px] border border-line bg-wash px-3 py-1.5 text-body"
                    >
                      <div className="min-w-0 truncate">
                        <span className="font-medium text-ink">{ev.title}</span>
                        <span className="ml-2 text-caption text-mute">
                          {new Date(ev.start_epoch_sec * 1000).toLocaleTimeString([], {
                            hour: '2-digit',
                            minute: '2-digit',
                          })}{' '}
                          ({ev.duration_min}m)
                        </span>
                      </div>
                      {!ev.from_ics && (
                        <button
                          type="button"
                          onClick={() => void removeCalendarEvent(ev.id)}
                          className="text-caption text-mute hover:text-danger"
                        >
                          Remove
                        </button>
                      )}
                    </div>
                  ))}
                </div>
              )}
            </SettingRow>
          </Disclosure>
          <Disclosure
            title="Quick apps"
            hint="Apps you can open from the island"
            rowIds={['row-island-quick-apps']}
          >
            <SettingRow
              id="row-island-quick-apps"
              label="Add an app"
              description="Up to six, shown on the Apps and capture tab."
              stacked
            >
              <div className="flex flex-wrap items-center gap-2">
                <select
                  value={appSlot}
                  onChange={(e) => setAppSlot(Number(e.target.value))}
                  className="rounded-full border border-edge bg-paper px-3 h-10 text-body text-ink"
                >
                  {[0, 1, 2, 3, 4, 5].map((s) => (
                    <option key={s} value={s}>
                      Slot {s + 1}
                    </option>
                  ))}
                </select>
                <input
                  type="text"
                  value={appName}
                  onChange={(e) => setAppName(e.target.value)}
                  placeholder="Name"
                  className="w-36 rounded-full border border-edge bg-paper px-3 h-10 text-body text-ink focus:border-ink"
                />
                <input
                  type="text"
                  value={appPath}
                  onChange={(e) => setAppPath(e.target.value)}
                  placeholder="wt.exe or C:\Path\app.exe"
                  className="flex-1 min-w-[180px] rounded-full border border-edge bg-paper px-3 h-10 font-mono text-body text-ink focus:border-ink"
                />
                <ActionButton
                  size="sm"
                  variant="primary"
                  onClick={() => {
                    if (!appPath.trim()) return;
                    void setIslandQuickApp(appSlot, appName.trim() || 'App', appPath.trim());
                    setAppName('');
                    setAppPath('');
                  }}
                >
                  Save
                </ActionButton>
              </div>
              {(island.quick_apps ?? []).length > 0 && (
                <div className="mt-2 flex flex-wrap gap-1.5">
                  {(island.quick_apps ?? []).map((app, i) => (
                    <span
                      key={`${app.exe_path}-${i}`}
                      className="inline-flex items-center gap-2 rounded-full border border-line bg-wash px-3 py-1 text-caption text-ink"
                    >
                      <span>{app.name}</span>
                      <button
                        type="button"
                        onClick={() => void removeIslandQuickApp(i)}
                        className="text-mute hover:text-danger"
                      >
                        ×
                      </button>
                    </span>
                  ))}
                </div>
              )}
            </SettingRow>
          </Disclosure>
        </div>
      </div>
    </div>
  );
};
