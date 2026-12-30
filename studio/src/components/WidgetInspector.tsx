import React, { useState } from 'react';
import { Check, MapPin, Plus, RefreshCw, Trash2 } from 'lucide-react';
import { ipcSend, pickImageFile } from '../lib/tauriBridge';
import { geocodeCityIpc, pickFolderPath, pickIcsFilePath } from '../lib/widgetsApi';
import { useDropStore } from '../store/useDropStore';
import type {
  GeocodeCityResult,
  IslandScrubberStyle,
  WidgetCatalogItem,
  WidgetInstanceInfo,
} from '../types/drop';
import {
  CLOCK_STYLES,
  FEATURED_WIDGET_FINISHES,
  VISUALIZER_STYLES,
  WIDGET_FINISHES,
  widgetLook,
} from '../lib/widgetLooks';
import { ClockFace } from './ClockFace';
import { FinishSample } from './FinishSample';
import { MusicBar } from './MusicBar';
import { AccentPicker, PictureOption } from './Pickers';
import { VisualizerFace } from './WidgetFace';
import {
  ActionButton,
  CleanSlider,
  CleanToggle,
  Disclosure,
  SegmentedPill,
  SettingRow,
} from './SettingRow';

const SIZE_LABELS: Record<string, string> = {
  small: 'Small',
  medium: 'Medium',
  large: 'Large',
  wide: 'Wide',
  hero: 'Hero',
};

const MUSIC_BARS: { id: IslandScrubberStyle; label: string }[] = [
  { id: 'bar', label: 'Line' },
  { id: 'wave', label: 'Wave' },
  { id: 'waveform', label: 'Bars' },
  { id: 'dots', label: 'Dots' },
];

/** The wallpaper stands in here, since clocks and visualizers sit straight on it. */
const PICTURE_GROUND = 'linear-gradient(140deg, #4b5a6e, #7f7568 60%, #55655a)';

export const WidgetInspector: React.FC<{
  instance: WidgetInstanceInfo;
  catalogItem?: WidgetCatalogItem;
}> = ({ instance, catalogItem }) => {
  const monitors = useDropStore((s) => s.monitors);
  const updateWidgetV2 = useDropStore((s) => s.updateWidgetV2);
  const removeWidgetV2 = useDropStore((s) => s.removeWidgetV2);
  const widgetTasks = useDropStore((s) => s.widgetTasks);
  const taskActionV2 = useDropStore((s) => s.taskActionV2);
  const noteActionV2 = useDropStore((s) => s.noteActionV2);
  const habitActionV2 = useDropStore((s) => s.habitActionV2);
  const quoteNextV2 = useDropStore((s) => s.quoteNextV2);
  const focusState = useDropStore((s) => s.focusState);
  const showToast = useDropStore((s) => s.showToast);

  const [cityQuery, setCityQuery] = useState('');
  const [cityHits, setCityHits] = useState<GeocodeCityResult[]>([]);
  const [searchingCity, setSearchingCity] = useState(false);
  const [newTaskText, setNewTaskText] = useState('');
  const [noteTitle, setNoteTitle] = useState(
    String(instance.settings.title ?? 'Scratchpad'),
  );
  const [noteBody, setNoteBody] = useState(
    String(instance.settings.content ?? ''),
  );
  const [newHabitName, setNewHabitName] = useState('');
  const [draftX, setDraftX] = useState(String(instance.x));
  const [draftY, setDraftY] = useState(String(instance.y));

  React.useEffect(() => {
    setDraftX(String(instance.x));
  }, [instance.x]);
  React.useEffect(() => {
    setDraftY(String(instance.y));
  }, [instance.y]);

  const supportedSizes = (catalogItem?.supported_sizes ?? ['small', 'medium', 'large']) as string[];
  const settings = instance.settings;
  const activeMonitor =
    monitors.find((m) => m.id === instance.monitor_id) ??
    monitors.find((m) => m.is_primary) ??
    monitors[0];
  const monW = activeMonitor?.width ?? 1920;
  const monH = activeMonitor?.height ?? 1080;

  const alignWidget = (pos: 'tl' | 'tc' | 'tr' | 'c' | 'bl' | 'br') => {
    const padX = 32;
    const topSafe = 60;
    const botSafe = 72;
    const ww = Math.max(80, instance.width || 240);
    const wh = Math.max(40, instance.height || 140);
    const coords: Record<typeof pos, [number, number]> = {
      tl: [padX, topSafe],
      tc: [Math.round((monW - ww) / 2), topSafe],
      tr: [Math.max(padX, monW - ww - padX), topSafe],
      c: [Math.round((monW - ww) / 2), Math.round((monH - wh) / 2)],
      bl: [padX, Math.max(topSafe, monH - wh - botSafe)],
      br: [Math.max(padX, monW - ww - padX), Math.max(topSafe, monH - wh - botSafe)],
    };
    const [nx, ny] = coords[pos];
    void updateWidgetV2(instance.instance_id, { x: nx, y: ny });
  };

  const now = new Date();
  const plain = widgetLook('frameless', 'auto');
  const [allFinishes, setAllFinishes] = useState(
    () =>
      instance.material !== 'inherit' && !FEATURED_WIDGET_FINISHES.includes(instance.material),
  );
  const finishes = allFinishes
    ? WIDGET_FINISHES
    : WIDGET_FINISHES.filter((f) => FEATURED_WIDGET_FINISHES.includes(f.id));

  const patchSettings = (nextPatch: Record<string, unknown>) => {
    void updateWidgetV2(instance.instance_id, { settings: nextPatch });
  };

  const handleGeocodeSearch = async () => {
    if (!cityQuery.trim()) return;
    setSearchingCity(true);
    try {
      const hits = await geocodeCityIpc(cityQuery);
      setCityHits(hits);
    } catch {
      showToast('City search unavailable offline');
    } finally {
      setSearchingCity(false);
    }
  };

  return (
    <div>
      <div className="mb-10 divide-y divide-line">
      {instance.kind === 'clock-depth' && (
        <>
          <SettingRow label="Text style">
            <SegmentedPill
              size="sm"
              value={String(settings.style ?? 'ios_clean')}
              options={[
                { value: 'ios_clean', label: 'iOS Clean' },
                { value: 'mond', label: 'Editorial' },
                { value: 'pill', label: 'Pill' },
              ]}
              onChange={(v) => patchSettings({ style: v })}
            />
            <SegmentedPill
              size="sm"
              value={String(settings.align ?? 'center')}
              options={[
                { value: 'left', label: 'Left' },
                { value: 'center', label: 'Center' },
                { value: 'right', label: 'Right' },
              ]}
              onChange={(v) => patchSettings({ align: v })}
            />
          </SettingRow>
          <SettingRow
            label="Clock and cutout"
            description="A see-through PNG can sit in front of the numbers."
          >
            <div className="flex items-center gap-2 text-body text-mute">
              <span>24h</span>
              <CleanToggle
                checked={Boolean(settings.use_24h)}
                onChange={(v) => patchSettings({ use_24h: v })}
              />
            </div>
            <div className="flex items-center gap-2 text-body text-mute">
              <span>Seconds</span>
              <CleanToggle
                checked={Boolean(settings.show_seconds)}
                onChange={(v) => patchSettings({ show_seconds: v })}
              />
            </div>
            <ActionButton
              size="sm"
              onClick={async () => {
                const p = await pickImageFile();
                if (p) patchSettings({ depth_mask_path: p });
              }}
            >
              {settings.depth_mask_path ? 'Change Mask PNG' : 'Pick Cutout PNG'}
            </ActionButton>
            {Boolean(settings.depth_mask_path) && (
              <ActionButton size="sm" variant="ghost" onClick={() => patchSettings({ depth_mask_path: null })}>
                Clear
              </ActionButton>
            )}
          </SettingRow>
        </>
      )}

      {instance.kind === 'clock-flip' && (
        <SettingRow label="Flip clock">
          <div className="flex items-center gap-2 text-body text-mute">
            <span>24-Hour</span>
            <CleanToggle
              checked={Boolean(settings.use_24h)}
              onChange={(v) => patchSettings({ use_24h: v })}
            />
          </div>
          <div className="flex items-center gap-2 text-body text-mute">
            <span>Seconds Tile</span>
            <CleanToggle
              checked={Boolean(settings.show_seconds)}
              onChange={(v) => patchSettings({ show_seconds: v })}
            />
          </div>
          <div className="flex items-center gap-2 text-body text-mute">
            <span>AM/PM Badge</span>
            <CleanToggle
              checked={settings.show_ampm_badge !== false}
              onChange={(v) => patchSettings({ show_ampm_badge: v })}
            />
          </div>
        </SettingRow>
      )}

      {instance.kind === 'clock-analog' && (
        <SettingRow label="Dial">
          <SegmentedPill
            size="sm"
            value={String(settings.face ?? 'apple_dark')}
            options={[
              { value: 'apple_dark', label: 'Apple Dark' },
              { value: 'swiss_rail', label: 'Swiss Rail' },
              { value: 'minimal', label: 'Minimal' },
            ]}
            onChange={(v) => patchSettings({ face: v })}
          />
          <div className="flex items-center gap-2 text-body text-mute">
            <span>Numbers</span>
            <CleanToggle
              checked={settings.show_numbers !== false}
              onChange={(v) => patchSettings({ show_numbers: v })}
            />
          </div>
          <div className="flex items-center gap-2 text-body text-mute">
            <span>Seconds</span>
            <CleanToggle
              checked={settings.show_seconds !== false}
              onChange={(v) => patchSettings({ show_seconds: v })}
            />
          </div>
        </SettingRow>
      )}

      {instance.kind === 'clock-world' && (
        <SettingRow label="Clock">
          <div className="flex items-center gap-2 text-body text-mute">
            <span>24h</span>
            <CleanToggle
              checked={settings.use_24h !== false}
              onChange={(v) => patchSettings({ use_24h: v })}
            />
          </div>
          <div className="flex items-center gap-2 text-body text-mute">
            <span>Mini Dials</span>
            <CleanToggle
              checked={settings.show_mini_dial !== false}
              onChange={(v) => patchSettings({ show_mini_dial: v })}
            />
          </div>
        </SettingRow>
      )}

      {instance.kind === 'calendar-month' && (
        <SettingRow label="Week starts on">
          <div className="flex items-center gap-2 text-body text-mute">
            <span>Monday Start</span>
            <CleanToggle
              checked={settings.week_starts_monday !== false}
              onChange={(v) => patchSettings({ week_starts_monday: v })}
            />
          </div>
        </SettingRow>
      )}

      {instance.kind === 'progress-time' && (
        <SettingRow label="Show">
          <SegmentedPill
            size="sm"
            value={String(settings.mode ?? 'bars')}
            options={[
              { value: 'bars', label: 'Bars' },
              { value: 'dots_365', label: 'Dots for each day' },
            ]}
            onChange={(v) => patchSettings({ mode: v })}
          />
          <input
            type="text"
            placeholder="Year Label (e.g. 2026)"
            defaultValue={String(settings.year_label ?? '')}
            onBlur={(e) => patchSettings({ year_label: e.target.value.trim() || null })}
            className="w-36 rounded-full border border-edge bg-paper px-2.5 h-10 text-body text-ink focus:border-ink"
          />
        </SettingRow>
      )}

      {instance.kind === 'pomodoro-focus' && (
        <SettingRow
          label="Focus timer"
          description="The same timer shows in the island."
        >
          <input
            type="text"
            defaultValue={String(settings.label ?? 'Deep Work')}
            onBlur={(e) => patchSettings({ label: e.target.value.trim() || 'Deep Work' })}
            className="w-36 rounded-full border border-edge bg-paper px-2.5 h-10 text-body text-ink focus:border-ink"
          />
          <ActionButton
            size="sm"
            variant="primary"
            onClick={async () => {
              await useDropStore.getState().configureFocus({});
              const act = focusState.pomodoro_running ? 'pause' : 'start';
              await ipcSend('timer_action', { action: act });
              void useDropStore.getState().pollStats();
            }}
          >
            {focusState.pomodoro_running ? 'Pause Focus' : 'Start Focus'}
          </ActionButton>
        </SettingRow>
      )}

      {instance.kind === 'countdown-event' && (
        <SettingRow label="Counting down to">
          <input
            type="text"
            placeholder="Event title"
            defaultValue={String(settings.title ?? 'Launch Day')}
            onBlur={(e) => patchSettings({ title: e.target.value.trim() || 'Launch Day' })}
            className="w-40 rounded-full border border-edge bg-paper px-2.5 h-10 text-body text-ink focus:border-ink"
          />
          <input
            type="date"
            defaultValue={String(settings.target_iso ?? '2027-01-01').slice(0, 10)}
            onChange={(e) => patchSettings({ target_iso: `${e.target.value}T00:00:00` })}
            className="rounded-full border border-edge bg-paper px-2.5 h-10 text-body text-ink focus:border-ink"
          />
        </SettingRow>
      )}

      {instance.kind === 'tasks-checklist' && (
        <SettingRow
          label="Tasks"
          description="Saved on this PC."
          stacked
        >
          <div className="flex flex-wrap items-center gap-2">
            <input
              type="text"
              value={newTaskText}
              onChange={(e) => setNewTaskText(e.target.value)}
              onKeyDown={(e) => {
                if (e.key === 'Enter' && newTaskText.trim()) {
                  void taskActionV2('add', { text: newTaskText });
                  setNewTaskText('');
                }
              }}
              placeholder="Add task..."
              className="flex-1 rounded-full border border-edge bg-paper px-3 h-10 text-body text-ink focus:border-ink"
            />
            <ActionButton
              size="sm"
              variant="primary"
              onClick={() => {
                if (!newTaskText.trim()) return;
                void taskActionV2('add', { text: newTaskText });
                setNewTaskText('');
              }}
            >
              <Plus className="h-3.5 w-3.5" /> Add Task
            </ActionButton>
            <ActionButton size="sm" onClick={() => void taskActionV2('clear_completed')}>
              Clear Done
            </ActionButton>
          </div>
          <div className="mt-2 space-y-1">
            {widgetTasks.map((t) => (
              <div
                key={t.id}
                className="flex items-center justify-between rounded-[2px] border border-line bg-paper px-3 py-1.5"
              >
                <button
                  type="button"
                  onClick={() => void taskActionV2('toggle', { id: t.id })}
                  className="flex items-center gap-2 text-left text-body"
                >
                  <span
                    className={`flex h-4 w-4 items-center justify-center rounded-full border ${
                      t.done ? 'border-ok bg-ok text-black' : 'border-ink'
                    }`}
                  >
                    {t.done && <Check className="h-2.5 w-2.5" />}
                  </span>
                  <span className={t.done ? 'text-mute line-through' : 'text-ink'}>
                    {t.text}
                  </span>
                </button>
                <button
                  type="button"
                  onClick={() => void taskActionV2('delete', { id: t.id })}
                  className="text-mute hover:text-danger"
                >
                  <Trash2 className="h-3.5 w-3.5" />
                </button>
              </div>
            ))}
          </div>
        </SettingRow>
      )}

      {instance.kind === 'notes-scratchpad' && (
        <SettingRow label="Note" stacked>
          <div className="flex flex-wrap items-center gap-2">
            <input
              type="text"
              value={noteTitle}
              onChange={(e) => setNoteTitle(e.target.value)}
              onBlur={() => void noteActionV2({ title: noteTitle })}
              placeholder="Note Title"
              className="w-44 rounded-full border border-edge bg-paper px-2.5 h-10 text-body text-ink focus:border-ink"
            />
            <SegmentedPill
              size="sm"
              value={String(settings.tint ?? 'neutral')}
              options={[
                { value: 'neutral', label: 'Neutral' },
                { value: 'amber', label: 'Amber' },
                { value: 'sage', label: 'Sage' },
                { value: 'slate', label: 'Slate' },
              ]}
              onChange={(t) => {
                patchSettings({ tint: t });
                void noteActionV2({ tint: t });
              }}
            />
          </div>
          <textarea
            rows={4}
            value={noteBody}
            onChange={(e) => setNoteBody(e.target.value)}
            onBlur={() => {
              patchSettings({ content: noteBody });
              void noteActionV2({ title: noteTitle, content: noteBody });
            }}
            placeholder="# Markdown headings & - bullets supported"
            className="w-full rounded-[2px] border border-edge bg-paper px-3 py-2 text-body text-ink focus:border-ink"
          />
        </SettingRow>
      )}

      {instance.kind === 'habits-grid' && (
        <SettingRow label="Habits" stacked>
          <div className="flex flex-wrap items-center gap-2">
            <ActionButton size="sm" variant="primary" onClick={() => void habitActionV2('workout')}>
              Toggle Workout Today
            </ActionButton>
            <ActionButton size="sm" onClick={() => void habitActionV2('build')}>
              Toggle Deep Work Today
            </ActionButton>
            <input
              type="text"
              value={newHabitName}
              onChange={(e) => setNewHabitName(e.target.value)}
              placeholder="Add habit name..."
              className="w-36 rounded-full border border-edge bg-paper px-2.5 h-10 text-body text-ink focus:border-ink"
            />
            <ActionButton
              size="sm"
              onClick={() => {
                if (!newHabitName.trim()) return;
                const existing = Array.isArray(settings.habits) ? settings.habits : [];
                const slug = newHabitName.trim().toLowerCase().replace(/[^a-z0-9]+/g, '_');
                patchSettings({
                  habits: [...existing, { id: slug, name: newHabitName.trim(), color: '#BF5AF2' }],
                });
                setNewHabitName('');
              }}
            >
              Add Habit
            </ActionButton>
          </div>
        </SettingRow>
      )}

      {instance.kind === 'calendar-upnext' && (
        <SettingRow label="Calendar link" stacked>
          <div className="flex flex-wrap items-center gap-2">
            <input
              type="text"
              defaultValue={String(settings.ics_url ?? '')}
              onBlur={(e) => patchSettings({ ics_url: e.target.value.trim() })}
              placeholder="https://.../calendar.ics"
              className="flex-1 rounded-full border border-edge bg-paper px-3 h-10 text-body text-ink focus:border-ink"
            />
            <ActionButton
              size="sm"
              onClick={async () => {
                const p = await pickIcsFilePath();
                if (p) patchSettings({ ics_path: p });
              }}
            >
              Pick .ics File
            </ActionButton>
          </div>
        </SettingRow>
      )}

      {instance.kind === 'quotes-daily' && (
        <SettingRow label="Quote">
          <SegmentedPill
            size="sm"
            value={String(settings.align ?? 'left')}
            options={[
              { value: 'left', label: 'Left' },
              { value: 'center', label: 'Center' },
              { value: 'right', label: 'Right' },
            ]}
            onChange={(v) => patchSettings({ align: v })}
          />
          <ActionButton size="sm" onClick={() => void quoteNextV2()}>
            Next Quote
          </ActionButton>
        </SettingRow>
      )}

      {instance.kind === 'media-vinyl' && settings.show_scrubber !== false && (
        <SettingRow label="Music bar" stacked>
          <div className="grid grid-cols-4 gap-3">
            {MUSIC_BARS.map(({ id, label }) => {
              const active = String(settings.bar_style ?? 'bar') === id;
              return (
                <PictureOption
                  key={id}
                  label={label}
                  active={active}
                  onClick={() => patchSettings({ bar_style: id })}
                >
                  <MusicBar
                    style={id}
                    width={80}
                    progress={0.6}
                    moving={active}
                    fill="var(--color-ink)"
                    empty="color-mix(in srgb, var(--color-ink) 20%, transparent)"
                  />
                </PictureOption>
              );
            })}
          </div>
        </SettingRow>
      )}

      {instance.kind === 'media-vinyl' && (
        <SettingRow label="Artwork">
          <SegmentedPill
            size="sm"
            value={String(settings.art_style ?? 'vinyl')}
            options={[
              { value: 'vinyl', label: 'Record' },
              { value: 'cover', label: 'Cover' },
            ]}
            onChange={(v) => patchSettings({ art_style: v })}
          />
          <div className="flex items-center gap-2 text-body text-mute">
            <span>Scrubber</span>
            <CleanToggle
              checked={settings.show_scrubber !== false}
              onChange={(v) => patchSettings({ show_scrubber: v })}
            />
          </div>
        </SettingRow>
      )}

      {instance.kind === 'photo-frame' && (
        <SettingRow label="Photo">
          <ActionButton
            size="sm"
            onClick={async () => {
              const p = await pickImageFile();
              if (p) patchSettings({ source_path: p });
            }}
          >
            Pick Photo
          </ActionButton>
          <ActionButton
            size="sm"
            onClick={async () => {
              const d = await pickFolderPath();
              if (d) patchSettings({ source_path: d });
            }}
          >
            Pick Folder
          </ActionButton>
          <div className="flex items-center gap-2 text-body text-mute">
            <span>B&W Film</span>
            <CleanToggle
              checked={Boolean(settings.monochrome)}
              onChange={(v) => patchSettings({ monochrome: v })}
            />
          </div>
          <input
            type="text"
            placeholder="Caption..."
            defaultValue={String(settings.caption ?? '')}
            onBlur={(e) => patchSettings({ caption: e.target.value.trim() || null })}
            className="w-36 rounded-full border border-edge bg-paper px-2.5 h-10 text-body text-ink focus:border-ink"
          />
        </SettingRow>
      )}

      {(instance.kind === 'weather-current' || instance.kind === 'weather-forecast') && (
        <SettingRow label="Place and units" stacked>
          <div className="flex flex-wrap items-center gap-2">
            <input
              type="text"
              value={cityQuery}
              onChange={(e) => setCityQuery(e.target.value)}
              onKeyDown={(e) => e.key === 'Enter' && void handleGeocodeSearch()}
              placeholder={`Current: ${String(settings.city ?? 'Chennai')} — search city...`}
              className="flex-1 rounded-full border border-edge bg-paper px-3 h-10 text-body text-ink focus:border-ink"
            />
            <ActionButton size="sm" onClick={() => void handleGeocodeSearch()} disabled={searchingCity}>
              <MapPin className="h-3.5 w-3.5" /> {searchingCity ? 'Searching...' : 'Find City'}
            </ActionButton>
            <SegmentedPill
              size="sm"
              value={String(settings.unit ?? 'C').toUpperCase()}
              options={[
                { value: 'C', label: '°C' },
                { value: 'F', label: '°F' },
              ]}
              onChange={(u) => patchSettings({ unit: u })}
            />
            {instance.kind === 'weather-forecast' && (
              <SegmentedPill
                size="sm"
                value={String(settings.view ?? 'hourly')}
                options={[
                  { value: 'hourly', label: 'Hourly' },
                  { value: 'daily', label: '5-Day' },
                ]}
                onChange={(v) => patchSettings({ view: v })}
              />
            )}
          </div>
          {cityHits.length > 0 && (
            <div className="mt-2 flex flex-wrap gap-1.5">
              {cityHits.map((c, idx) => (
                <button
                  key={`${c.name}-${idx}`}
                  type="button"
                  onClick={() => {
                    patchSettings({ city: c.name, lat: c.lat, lon: c.lon });
                    setCityHits([]);
                    setCityQuery('');
                    showToast(`Weather location set to ${c.name}, ${c.country}`);
                  }}
                  className="rounded-full border border-line bg-paper px-2.5 py-1 text-caption text-ink hover:border-ink hover:bg-ink/[0.07]"
                >
                  {c.name}
                  {c.admin1 ? `, ${c.admin1}` : ''} · {c.country}
                </button>
              ))}
            </div>
          )}
        </SettingRow>
      )}

      {instance.kind === 'clock-aesthetic' && (
        <>
          <SettingRow label="Style" stacked>
            <div className="grid grid-cols-3 gap-x-3 gap-y-5">
              {CLOCK_STYLES.map(({ id, label }) => (
                <PictureOption
                  key={id}
                  label={label}
                  active={(settings.preset ?? 'mond_stencil') === id}
                  background={PICTURE_GROUND}
                  height={84}
                  onClick={() =>
                    patchSettings({
                      preset: id,
                      glow: id === 'anime_glow',
                      show_greeting: id === 'milk_editorial',
                    })
                  }
                >
                  <svg viewBox="0 0 480 210" className="h-full w-full px-1">
                    <ClockFace preset={id} look={plain} now={now} />
                  </svg>
                </PictureOption>
              ))}
            </div>
          </SettingRow>
          <SettingRow label="Text color">
            <SegmentedPill
              size="sm"
              value={String(settings.ink ?? 'light')}
              options={[
                { value: 'light', label: 'Light' },
                { value: 'dark', label: 'Dark' },
                { value: 'auto', label: 'Auto' },
              ]}
              onChange={(v) => patchSettings({ ink: v })}
            />
          </SettingRow>
          <SettingRow label="Text size and clock">
            <CleanSlider
              ariaLabel="Aesthetic clock text scale"
              min={0.7}
              max={1.6}
              step={0.05}
              value={Number(settings.scale ?? 1.0)}
              formatValue={(v) => `${v.toFixed(2)}x`}
              widthClass="w-32"
              onChange={(sc) => patchSettings({ scale: sc })}
            />
            <div className="flex items-center gap-2 text-body text-mute">
              <span>24h</span>
              <CleanToggle
                checked={Boolean(settings.use_24h ?? false)}
                onChange={(use_24h) => patchSettings({ use_24h })}
                label="Use 24-hour time"
              />
            </div>
            <div className="flex items-center gap-2 text-body text-mute">
              <span>Greeting</span>
              <CleanToggle
                checked={Boolean(settings.show_greeting ?? true)}
                onChange={(show_greeting) => patchSettings({ show_greeting })}
                label="Show greeting line"
              />
            </div>
          </SettingRow>
          <SettingRow label="Glow">
            <CleanToggle
              checked={Boolean(settings.glow ?? settings.preset === 'anime_glow')}
              onChange={(glow) => patchSettings({ glow })}
              label="Enable soft text glow"
            />
            {Boolean(settings.glow ?? settings.preset === 'anime_glow') && (
              <div className="flex flex-wrap items-center gap-1.5">
                {[
                  ['White', '#FFFFFF'],
                  ['Lavender', '#A78BFA'],
                  ['Sky', '#7DD3FC'],
                  ['Amber', '#FCD34D'],
                  ['Rose', '#FDA4AF'],
                ].map(([label, hex]) => {
                  const active =
                    String(settings.glow_color ?? '#FFFFFF').toLowerCase() === hex.toLowerCase();
                  return (
                    <button
                      key={hex}
                      type="button"
                      onClick={() => patchSettings({ glow_color: hex })}
                      className={`flex h-6 items-center gap-1 rounded-full border px-2 text-caption font-medium transition ${
                        active
                          ? 'border-ink bg-ink text-paper'
                          : 'border-line bg-paper text-mute hover:text-ink'
                      }`}
                    >
                      <span
                        className="h-2.5 w-2.5 rounded-full border border-black/20"
                        style={{ backgroundColor: hex }}
                      />
                      <span>{label}</span>
                    </button>
                  );
                })}
              </div>
            )}
          </SettingRow>
        </>
      )}

      {instance.kind === 'visualizer-edge' && (
        <>
          <SettingRow label="Style" stacked>
            <div className="grid grid-cols-4 gap-3">
              {VISUALIZER_STYLES.map(({ id, label }) => {
                const active = String(settings.shape ?? 'bars') === id;
                return (
                  <PictureOption
                    key={id}
                    label={label}
                    active={active}
                    background={PICTURE_GROUND}
                    onClick={() => patchSettings({ shape: id })}
                  >
                    <svg viewBox="0 0 524 136" className="w-full px-2">
                      <VisualizerFace
                        settings={{ shape: id, anchor: settings.anchor }}
                        look={plain}
                        moving={active}
                      />
                    </svg>
                  </PictureOption>
                );
              })}
            </div>
          </SettingRow>
          <SettingRow label="Attach to">
            <SegmentedPill
              size="sm"
              value={String(settings.anchor ?? 'top_hanging')}
              options={[
                { value: 'top_hanging', label: 'Top' },
                { value: 'bottom_rising', label: 'Bottom' },
                { value: 'center_mirror', label: 'Middle' },
              ]}
              onChange={(v) => patchSettings({ anchor: v })}
            />
          </SettingRow>
          <SettingRow label="Bar color">
            <SegmentedPill
              size="sm"
              value={String(settings.ink ?? 'light')}
              options={[
                { value: 'light', label: 'Light' },
                { value: 'dark', label: 'Dark' },
                { value: 'accent', label: 'Accent' },
              ]}
              onChange={(v) => patchSettings({ ink: v })}
            />
          </SettingRow>
          <SettingRow label="Hide when silent">
            <CleanToggle
              checked={Boolean(settings.hide_when_silent ?? true)}
              onChange={(hide_when_silent) => patchSettings({ hide_when_silent })}
              label="Hide visualizer when silent"
            />
          </SettingRow>
        </>
      )}

      {instance.kind === 'media-badge' && (
        <>
          <SettingRow label="Color">
            <SegmentedPill
              size="sm"
              value={String(settings.ink ?? 'light')}
              options={[
                { value: 'light', label: 'Light' },
                { value: 'dark', label: 'Dark' },
              ]}
              onChange={(v) => patchSettings({ ink: v })}
            />
          </SettingRow>
          <SettingRow label="Controls on hover">
            <CleanToggle
              checked={Boolean(settings.show_controls_on_hover ?? true)}
              onChange={(show_controls_on_hover) => patchSettings({ show_controls_on_hover })}
              label="Show controls on hover"
            />
          </SettingRow>
        </>
      )}

      {instance.kind === 'system-telemetry' && (
        <SettingRow label="Style">
          <SegmentedPill
            size="sm"
            value={String(settings.style ?? 'rings')}
            options={[
              { value: 'rings', label: 'Rings' },
              { value: 'bars', label: 'Bars' },
            ]}
            onChange={(v) => patchSettings({ style: v })}
          />
        </SettingRow>
      )}

      {instance.kind === 'batteries-ring' && (
        <SettingRow label="Batteries">
          <ActionButton
            size="sm"
            onClick={() =>
              void ipcSend('widgets_data_action', { target: 'batteries', action: 'refresh' })
            }
          >
            <RefreshCw className="h-3.5 w-3.5" /> Scan Battery Devices
          </ActionButton>
        </SettingRow>
      )}

      {instance.kind === 'github-contrib' && (
        <SettingRow label="GitHub profile">
          <input
            type="text"
            placeholder="GitHub username"
            defaultValue={String(settings.username ?? '')}
            onBlur={(e) => patchSettings({ username: e.target.value.trim() })}
            className="w-44 rounded-full border border-edge bg-paper px-2.5 h-10 text-body text-ink focus:border-ink"
          />
          <SegmentedPill
            size="sm"
            value={String(settings.theme ?? 'emerald')}
            options={[
              { value: 'emerald', label: 'Emerald' },
              { value: 'mono', label: 'Mono' },
              { value: 'amber', label: 'Amber' },
            ]}
            onChange={(v) => patchSettings({ theme: v })}
          />
        </SettingRow>
      )}

      {instance.kind === 'quick-launch' && (
        <SettingRow label="Shortcuts" description="Apps, folders or websites that open with a click." stacked>
          <div className="space-y-1.5">
            {(Array.isArray(settings.items)
              ? (settings.items as { label: string; target: string; icon: string }[])
              : [
                  { label: 'Terminal', target: 'wt.exe', icon: 'terminal' },
                  { label: 'Explorer', target: 'explorer.exe', icon: 'folder' },
                  { label: 'Browser', target: 'https://www.google.com', icon: 'globe' },
                  { label: 'Settings', target: 'ms-settings:', icon: 'gear' },
                ]
            ).map((it, idx, arr) => (
              <div key={idx} className="flex flex-wrap items-center gap-2">
                <input
                  type="text"
                  defaultValue={it.label}
                  onBlur={(e) => {
                    const next = arr.map((row, j) =>
                      j === idx ? { ...row, label: e.target.value.trim() || row.label } : row,
                    );
                    patchSettings({ items: next });
                  }}
                  placeholder="Label"
                  className="w-28 rounded-[2px] border border-line bg-paper px-2.5 py-1 text-body text-ink"
                />
                <input
                  type="text"
                  defaultValue={it.target}
                  onBlur={(e) => {
                    const next = arr.map((row, j) =>
                      j === idx ? { ...row, target: e.target.value.trim() || row.target } : row,
                    );
                    patchSettings({ items: next });
                  }}
                  placeholder="Target exe / URL"
                  className="flex-1 rounded-[2px] border border-line bg-paper px-2.5 py-1 text-caption text-ink"
                />
                <select
                  value={it.icon || 'globe'}
                  onChange={(e) => {
                    const next = arr.map((row, j) => (j === idx ? { ...row, icon: e.target.value } : row));
                    patchSettings({ items: next });
                  }}
                  className="rounded-[2px] border border-line bg-paper px-2 py-1 text-caption text-ink"
                >
                  {['terminal', 'folder', 'globe', 'gear', 'github', 'calendar', 'play', 'flame'].map((ic) => (
                    <option key={ic} value={ic}>
                      {ic}
                    </option>
                  ))}
                </select>
              </div>
            ))}
          </div>
        </SettingRow>
      )}
        <SettingRow
          label="Size"
          description="You can also scroll over the widget on your desktop."
          stacked
        >
          <div className="flex flex-wrap items-center justify-between gap-3">
            {supportedSizes.length > 0 && instance.size !== 'custom' && (
              <div className="-ml-3.5">
                <SegmentedPill
                  size="sm"
                  value={instance.size as string}
                  options={supportedSizes.map((sz) => ({ value: sz, label: SIZE_LABELS[sz] ?? sz }))}
                  onChange={(sz) => void updateWidgetV2(instance.instance_id, { size: sz })}
                />
              </div>
            )}
            <CleanSlider
              ariaLabel="Widget scale"
              min={0.5}
              max={2.0}
              step={0.05}
              value={instance.scale}
              formatValue={(v) => `${Math.round(v * 100)}%`}
              widthClass="w-32"
              onChange={(sc) => void updateWidgetV2(instance.instance_id, { scale: sc })}
            />
          </div>
        </SettingRow>

        <SettingRow label="Finish" stacked>
          <div className="grid grid-cols-4 gap-x-3 gap-y-5">
            <PictureOption
              label="Same as all"
              active={instance.material === 'inherit'}
              background="none"
              height={76}
              onClick={() => void updateWidgetV2(instance.instance_id, { material: 'inherit' })}
            >
              <FinishSample material="inherit" />
            </PictureOption>
            {finishes.map((f) => (
              <PictureOption
                key={f.id}
                label={f.label}
                active={instance.material === f.id}
                background="none"
                height={76}
                onClick={() => void updateWidgetV2(instance.instance_id, { material: f.id })}
              >
                <FinishSample material={f.id} />
              </PictureOption>
            ))}
          </div>
          <ActionButton
            size="sm"
            variant="ghost"
            className="-ml-4"
            aria-expanded={allFinishes}
            onClick={() => setAllFinishes((v) => !v)}
          >
            {allFinishes ? 'Show fewer' : `Show all ${WIDGET_FINISHES.length + 1} finishes`}
          </ActionButton>
        </SettingRow>

        <SettingRow label="Accent" stacked>
          <AccentPicker
            value={instance.accent}
            auto={{
              value: 'auto',
              name: 'Same as all widgets',
              color: 'linear-gradient(135deg, #2f55c8, #f0a27e)',
            }}
            onChange={(accent) => void updateWidgetV2(instance.instance_id, { accent })}
          />
        </SettingRow>
      </div>

      <Disclosure title="Placement and more" hint="Exact position, screen, lock and card strength">
      <SettingRow
        label="Position"
        description="Drag it on your desktop, or place it from here."
        stacked
      >
        <div className="space-y-3">
          <div className="flex flex-wrap items-center gap-4">
            <div className="flex items-center gap-2">
              <span className="w-3 text-caption text-mute">X</span>
              <CleanSlider
                ariaLabel="Widget horizontal position X"
                min={0}
                max={Math.max(100, monW - Math.max(80, instance.width || 240))}
                step={4}
                value={instance.x}
                formatValue={(v) => `${Math.round(v)}px`}
                widthClass="w-36"
                onChange={(nx) => void updateWidgetV2(instance.instance_id, { x: Math.round(nx) })}
              />
              <input
                type="number"
                value={draftX}
                onChange={(e) => setDraftX(e.target.value)}
                onBlur={() => {
                  const n = Number(draftX);
                  if (Number.isFinite(n)) void updateWidgetV2(instance.instance_id, { x: Math.round(n) });
                }}
                onKeyDown={(e) => {
                  if (e.key === 'Enter') {
                    const n = Number(draftX);
                    if (Number.isFinite(n)) void updateWidgetV2(instance.instance_id, { x: Math.round(n) });
                  }
                }}
                className="w-16 rounded-full border border-edge bg-paper px-2 h-10 text-body text-ink focus:border-ink"
              />
            </div>
            <div className="flex items-center gap-2">
              <span className="w-3 text-caption text-mute">Y</span>
              <CleanSlider
                ariaLabel="Widget vertical position Y"
                min={0}
                max={Math.max(100, monH - Math.max(60, instance.height || 140))}
                step={4}
                value={instance.y}
                formatValue={(v) => `${Math.round(v)}px`}
                widthClass="w-36"
                onChange={(ny) => void updateWidgetV2(instance.instance_id, { y: Math.round(ny) })}
              />
              <input
                type="number"
                value={draftY}
                onChange={(e) => setDraftY(e.target.value)}
                onBlur={() => {
                  const n = Number(draftY);
                  if (Number.isFinite(n)) void updateWidgetV2(instance.instance_id, { y: Math.round(n) });
                }}
                onKeyDown={(e) => {
                  if (e.key === 'Enter') {
                    const n = Number(draftY);
                    if (Number.isFinite(n)) void updateWidgetV2(instance.instance_id, { y: Math.round(n) });
                  }
                }}
                className="w-16 rounded-full border border-edge bg-paper px-2 h-10 text-body text-ink focus:border-ink"
              />
            </div>
          </div>
          <div className="flex flex-wrap gap-1.5">
            {(
              [
                ['tl', 'Top Left'],
                ['tc', 'Top Center'],
                ['tr', 'Top Right'],
                ['c', 'Center'],
                ['bl', 'Bottom Left'],
                ['br', 'Bottom Right'],
              ] as const
            ).map(([id, label]) => (
              <button
                key={id}
                type="button"
                onClick={() => alignWidget(id)}
                className="rounded-full border border-line bg-paper h-9 px-3.5 text-body font-medium text-ink transition hover:border-ink hover:text-ink"
              >
                {label}
              </button>
            ))}
          </div>
        </div>
      </SettingRow>

        <SettingRow label="Card strength">
          <CleanSlider
            ariaLabel="Card strength"
            min={0.25}
            max={1.0}
            step={0.05}
            value={instance.opacity}
            formatValue={(v) => `${Math.round(v * 100)}%`}
            onChange={(op) => void updateWidgetV2(instance.instance_id, { opacity: op })}
          />
        </SettingRow>

      <SettingRow label="Display">
        <select
          value={instance.monitor_id}
          onChange={(e) => void updateWidgetV2(instance.instance_id, { monitor_id: e.target.value })}
          className="rounded-full border border-edge bg-paper px-2.5 h-10 text-body text-ink focus:border-ink"
        >
          <option value="primary">Primary Monitor</option>
          {monitors.map((m) => (
            <option key={m.id} value={m.id}>
              {m.device_name} ({m.width}×{m.height})
            </option>
          ))}
        </select>
        <div className="flex items-center gap-2 text-body text-mute">
          <span>Lock</span>
          <CleanToggle
            checked={instance.locked}
            label="Lock this widget"
            onChange={(v) => void updateWidgetV2(instance.instance_id, { locked: v })}
          />
        </div>
        <div className="flex items-center gap-2 text-body text-mute">
          <span>Visible</span>
          <CleanToggle
            checked={instance.visible}
            label="Show this widget"
            onChange={(v) => void updateWidgetV2(instance.instance_id, { visible: v })}
          />
        </div>
      </SettingRow>
      </Disclosure>

      <ActionButton
        variant="danger"
        size="sm"
        className="mt-8"
        onClick={() => void removeWidgetV2(instance.instance_id)}
      >
        <Trash2 className="h-4 w-4" /> Remove from desktop
      </ActionButton>
    </div>
  );
};
