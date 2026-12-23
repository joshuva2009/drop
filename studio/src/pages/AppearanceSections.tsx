import React, { useState } from 'react';
import {
  IslandPreviewStage,
  TaskbarPreviewStage,
} from '../components/LivePreviewStage';
import {
  ActionButton,
  CleanSlider,
  CleanToggle,
  PageHeader,
  SectionGroup,
  SegmentedPill,
  SettingRow,
} from '../components/SettingRow';
import { PLAY_PALETTES } from '../data/mockCatalog';
import { useDropStore } from '../store/useDropStore';
import type {
  FontFamilyOption,
  IslandMotionMode,
  IslandScrubberStyle,
  IslandStyle,
  IslandTheme,
  MonoSurface,
  PlayShape,
  RestingMusicStyle,
  TbStateMode,
  TbStateRule,
  TranslucentTbConfig,
} from '../types/drop';

const ISLAND_SURFACES: { id: IslandTheme; label: string; swatch: string }[] = [
  { id: 'liquid_glass', label: 'Liquid Glass', swatch: 'rgba(130,145,170,0.55)' },
  { id: 'clear_glass', label: 'Clear Glass', swatch: 'rgba(255,255,255,0.22)' },
  { id: 'textured_glass', label: 'Textured Glass', swatch: 'rgba(72,72,82,0.78)' },
  { id: 'acrylic', label: 'Acrylic', swatch: 'rgba(42,42,48,0.82)' },
  { id: 'aero', label: 'Aero', swatch: 'linear-gradient(135deg, rgba(191,219,254,0.65), rgba(30,41,59,0.85))' },
  { id: 'clear', label: 'Crystal Clear', swatch: 'rgba(255,255,255,0.10)' },
  { id: 'obsidian', label: 'Obsidian', swatch: '#08080A' },
  { id: 'graphite', label: 'Graphite', swatch: '#1B1B20' },
  { id: 'midnight', label: 'Midnight', swatch: '#0B1220' },
  { id: 'titanium', label: 'Titanium', swatch: '#3A3A3F' },
  { id: 'forest', label: 'Forest', swatch: '#0B1914' },
  { id: 'sunset', label: 'Sunset', swatch: '#3A191E' },
  { id: 'rose', label: 'Rosé', swatch: '#2B1822' },
  { id: 'peach', label: 'Peach', swatch: '#2B1F18' },
  { id: 'sakura', label: 'Sakura', swatch: '#2E1E28' },
  { id: 'paper', label: 'Paper', swatch: '#F3F2EC' },
  { id: 'play', label: 'Play', swatch: '#151518' },
  { id: 'sync', label: 'Sync Pack', swatch: '#27272A' },
];

const GLASS_THEMES = new Set<string>([
  'liquid_glass',
  'glass',
  'clear_glass',
  'textured_glass',
  'acrylic',
  'aero',
  'clear',
]);

const ACCENT_PRESETS = ['#FFFFFF', '#10B981', '#3B82F6', '#F59E0B', '#F43F5E', '#D2F345'];

export const AppearanceSection: React.FC = () => {
  const island = useDropStore((s) => s.island);
  const updateIslandConfig = useDropStore((s) => s.updateIslandConfig);
  const studioSkin = useDropStore((s) => s.studioSkin);
  const setStudioSkin = useDropStore((s) => s.setStudioSkin);
  const monoSurface = useDropStore((s) => s.monoSurface);
  const setMonoSurface = useDropStore((s) => s.setMonoSurface);
  const playPaletteId = useDropStore((s) => s.playPaletteId);
  const setPlayPaletteId = useDropStore((s) => s.setPlayPaletteId);
  const playShape = useDropStore((s) => s.playShape);
  const setPlayShape = useDropStore((s) => s.setPlayShape);
  const applyStudioToDesktop = useDropStore((s) => s.applyStudioToDesktop);
  const fontFamily = useDropStore((s) => s.fontFamily);
  const activeFontName = useDropStore((s) => s.activeFontName);
  const sfProInstalled = useDropStore((s) => s.sfProInstalled);
  const setFontFamily = useDropStore((s) => s.setFontFamily);
  const openFontsFolder = useDropStore((s) => s.openFontsFolder);

  return (
    <div className="animate-page-enter mx-auto max-w-[760px] pb-16">
      <PageHeader
        title="Appearance"
        subtitle="Calibrate Drop Island materials, accent tint, and widget craft."
      />

      <IslandPreviewStage />

      <SectionGroup title="Drop Island Surface">
        <SettingRow
          id="row-island-shape"
          label="Geometry Style"
          description="Attach flush to the top bezel, float as a pill, or drop to a 6px hairline."
        >
          <SegmentedPill<IslandStyle>
            value={island.style}
            onChange={(style) => void updateIslandConfig({ style })}
            options={[
              { value: 'notch', label: 'Notch' },
              { value: 'pill', label: 'Pill' },
              { value: 'line', label: 'Stealth Line' },
            ]}
          />
        </SettingRow>

        <SettingRow
          id="row-island-surface"
          label="Surface Material"
          description="Changes live Island backdrop, rim refraction, and Windows 11 acrylic tint."
          stacked
        >
          <div className="flex flex-wrap items-center gap-1.5">
            {ISLAND_SURFACES.map((s) => {
              const active = island.theme === s.id;
              return (
                <button
                  key={s.id}
                  type="button"
                  onClick={() =>
                    void updateIslandConfig({
                      theme: s.id,
                      acrylic_backdrop: GLASS_THEMES.has(s.id),
                    })
                  }
                  className={`inline-flex items-center gap-2 rounded-full border px-3 py-1 text-[12px] transition ${
                    active
                      ? 'border-white bg-white font-semibold text-[#09090B]'
                      : 'border-white/[0.08] bg-[#16161A] text-[#8E8E96] hover:border-white/20 hover:text-[#F4F4F5]'
                  }`}
                >
                  <span
                    className="h-2.5 w-2.5 rounded-full border border-white/25"
                    style={{ background: s.swatch }}
                  />
                  <span>{s.label}</span>
                </button>
              );
            })}
          </div>
        </SettingRow>

        <SettingRow
          id="row-island-accent"
          label="Accent Tint"
          description="Used on active playback indicators, waveforms, and badges."
        >
          <div className="flex items-center gap-2">
            {ACCENT_PRESETS.map((hex) => {
              const active = (island.accent_hex ?? '#FFFFFF').toUpperCase() === hex;
              return (
                <button
                  key={hex}
                  type="button"
                  onClick={() => void updateIslandConfig({ accent_hex: hex })}
                  className={`h-5 w-5 rounded-full border transition ${
                    active ? 'scale-110 border-white ring-2 ring-white/25' : 'border-white/20'
                  }`}
                  style={{ backgroundColor: hex }}
                  aria-label={`Accent ${hex}`}
                />
              );
            })}
          </div>
        </SettingRow>

        <SettingRow
          id="row-scrubber-style"
          label="Media Scrubber"
          description="Progress style inside the Music controller."
        >
          <SegmentedPill<IslandScrubberStyle>
            value={island.scrubber_style ?? 'waveform'}
            onChange={(scrubber_style) => void updateIslandConfig({ scrubber_style })}
            options={[
              { value: 'waveform', label: 'Waveform' },
              { value: 'bar', label: 'Bar' },
              { value: 'dots', label: 'Dots' },
            ]}
          />
        </SettingRow>

        <SettingRow
          id="row-resting-music"
          label="Resting Music Pill"
          description="Show a spinning metallic vinyl disc or minimal 5-bar waveform while music plays."
        >
          <SegmentedPill<RestingMusicStyle>
            value={island.resting_music_style ?? 'vinyl'}
            onChange={(resting_music_style) =>
              void updateIslandConfig({ resting_music_style })
            }
            options={[
              { value: 'vinyl', label: 'Vinyl Disc' },
              { value: 'waveform', label: 'Waveform' },
            ]}
          />
        </SettingRow>

        <SettingRow
          id="row-island-motion"
          label="Motion"
          description="Fluid uses up to 120 Hz spring physics; Balanced runs at 60 FPS; Battery saver trims animation work."
        >
          <SegmentedPill<IslandMotionMode>
            value={island.motion_mode ?? 'fluid'}
            onChange={(motion_mode) => void updateIslandConfig({ motion_mode })}
            options={[
              { value: 'fluid', label: 'Fluid' },
              { value: 'balanced', label: 'Balanced' },
              { value: 'battery_saver', label: 'Battery saver' },
            ]}
          />
        </SettingRow>
      </SectionGroup>

      <SectionGroup
        title="Typography"
        right={
          <ActionButton size="sm" onClick={() => void openFontsFolder()}>
            Open Fonts Folder
          </ActionButton>
        }
      >
        <SettingRow
          id="row-typography"
          label="UI Font Family"
          description={`Active: ${activeFontName}${sfProInstalled ? ' · SF Pro detected' : ' · Drop SF Pro .ttf/.otf in Fonts Folder'}`}
        >
          <SegmentedPill<FontFamilyOption>
            size="sm"
            value={fontFamily}
            onChange={(v) => void setFontFamily(v)}
            options={[
              { value: 'apple_auto', label: 'Apple Auto' },
              { value: 'sf_pro', label: 'SF Pro' },
              { value: 'geist', label: 'Geist' },
              { value: 'segoe_variable', label: 'Segoe' },
            ]}
          />
        </SettingRow>
      </SectionGroup>

      <SectionGroup
        title="Desktop Widget Skin"
        right={
          <ActionButton
            size="sm"
            variant="primary"
            onClick={() => void applyStudioToDesktop()}
          >
            Sync Skin to Desktop
          </ActionButton>
        }
      >
        <SettingRow
          id="row-widget-skin"
          label="Skin System"
          description="Mono uses structured Swiss hairlines; Play uses bold expressive badges."
        >
          <SegmentedPill
            value={studioSkin}
            onChange={(skin) => setStudioSkin(skin)}
            options={[
              { value: 'mono', label: 'Mono' },
              { value: 'play', label: 'Play' },
            ]}
          />
        </SettingRow>

        {studioSkin === 'mono' ? (
          <SettingRow
            label="Mono Surface"
            description="Contrast background applied across Mono desktop widgets."
          >
            <SegmentedPill<MonoSurface>
              value={monoSurface}
              onChange={(s) => setMonoSurface(s)}
              options={[
                { value: 'obsidian', label: 'Obsidian' },
                { value: 'smoke', label: 'Smoke' },
                { value: 'paper', label: 'Paper' },
              ]}
            />
          </SettingRow>
        ) : (
          <>
            <SettingRow
              label="Play Geometry"
              description="Container outline style for expressive Play widgets."
            >
              <SegmentedPill<PlayShape>
                value={playShape}
                onChange={(sh) => setPlayShape(sh)}
                options={[
                  { value: 'scallop', label: 'Scallop' },
                  { value: 'pill', label: 'Pill' },
                  { value: 'soft', label: 'Soft' },
                ]}
              />
            </SettingRow>
            <SettingRow label="Play Two-Tone Palette" stacked>
              <div className="flex flex-wrap gap-1.5">
                {PLAY_PALETTES.map((pal) => {
                  const active = pal.id === playPaletteId;
                  return (
                    <button
                      key={pal.id}
                      type="button"
                      onClick={() => setPlayPaletteId(pal.id)}
                      className={`inline-flex items-center gap-2 rounded-full border px-3 py-1 text-[12px] transition ${
                        active
                          ? 'border-white bg-white font-semibold text-[#09090B]'
                          : 'border-white/[0.08] bg-[#16161A] text-[#8E8E96] hover:text-[#F4F4F5]'
                      }`}
                    >
                      <span
                        className="h-2.5 w-2.5 rounded-full"
                        style={{ backgroundColor: pal.accent }}
                      />
                      <span>{pal.name}</span>
                    </button>
                  );
                })}
              </div>
            </SettingRow>
          </>
        )}
      </SectionGroup>
    </div>
  );
};

export const IslandSection: React.FC = () => {
  const island = useDropStore((s) => s.island);
  const updateIslandConfig = useDropStore((s) => s.updateIslandConfig);
  const toggleIslandExpand = useDropStore((s) => s.toggleIslandExpand);
  const resetIslandCenter = useDropStore((s) => s.resetIslandCenter);
  const testIslandAlert = useDropStore((s) => s.testIslandAlert);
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

  const bentoOptions = [
    { id: 'worldclock', label: 'World Clock' },
    { id: 'todo', label: 'Focus Todo' },
    { id: 'weather', label: 'Weather' },
    { id: 'battery', label: 'Battery' },
    { id: 'calendar', label: 'Calendar' },
    { id: 'calculator', label: 'Calculator' },
    { id: 'notes', label: 'Scratchpad' },
  ];
  const selectedBento = island.bento_cards ?? ['worldclock', 'todo', 'weather', 'battery'];

  const toggleBentoCard = (id: string) => {
    const exists = selectedBento.includes(id);
    const next = exists
      ? selectedBento.filter((x) => x !== id)
      : [...selectedBento, id].slice(0, 4);
    void updateIslandConfig({ bento_cards: next });
  };

  return (
    <div className="animate-page-enter mx-auto max-w-[760px] pb-16">
      <PageHeader
        title="Island"
        subtitle="Top bezel command surface rendered in native Direct2D at 0% idle CPU."
        right={
          <div className="flex items-center gap-2">
            <ActionButton size="sm" onClick={() => void testIslandAlert()}>
              Test Alert
            </ActionButton>
            <ActionButton
              size="sm"
              variant="primary"
              onClick={() => void toggleIslandExpand()}
            >
              Toggle Live (Ctrl+Alt+I)
            </ActionButton>
          </div>
        }
      />

      <IslandPreviewStage />

      <SectionGroup title="Position & Behavior">
        <SettingRow
          id="row-island-enable"
          label="Enable Drop Island"
          description="Always-ready notch / pill across desktop apps."
        >
          <CleanToggle
            checked={island.enabled}
            onChange={(enabled) => void updateIslandConfig({ enabled })}
            label="Enable Drop Island"
          />
        </SettingRow>

        <SettingRow
          id="row-island-offset"
          label="Horizontal Bezel Offset"
          description="Nudge along the top monitor bezel or drag the 6-dot handle directly."
        >
          <div className="flex items-center gap-2">
            <CleanSlider
              value={island.offset_x ?? 0}
              min={-600}
              max={600}
              step={8}
              onChange={(offset_x) => void updateIslandConfig({ offset_x })}
              formatValue={(v) => `${v > 0 ? '+' : ''}${v}px`}
              ariaLabel="Island horizontal offset"
            />
            <ActionButton size="sm" onClick={() => void resetIslandCenter()}>
              Center
            </ActionButton>
          </div>
        </SettingRow>

        <SettingRow
          id="row-island-smart-dodge"
          label="Auto-Tuck Over Open Apps"
          description="Collapses to a quiet 4px bezel sliver whenever a foreground window covers the top edge."
        >
          <CleanToggle
            checked={island.smart_dodge ?? true}
            onChange={(smart_dodge) => void updateIslandConfig({ smart_dodge })}
            label="Auto-tuck over open apps"
          />
        </SettingRow>

        <SettingRow
          id="row-island-fullscreen"
          label="Hide During Fullscreen Apps"
          description="Stealth-hides when games or fullscreen video take focus."
        >
          <CleanToggle
            checked={island.hide_on_fullscreen}
            onChange={(hide_on_fullscreen) =>
              void updateIslandConfig({ hide_on_fullscreen })
            }
            label="Hide during fullscreen"
          />
        </SettingRow>

        <SettingRow
          label="Surface Reminders Over Fullscreen"
          description="Allow scheduled timers & hydration alerts even when fullscreen hidden."
        >
          <CleanToggle
            checked={island.reminders_over_fullscreen ?? true}
            onChange={(reminders_over_fullscreen) =>
              void updateIslandConfig({ reminders_over_fullscreen })
            }
            label="Reminders over fullscreen"
          />
        </SettingRow>

        <SettingRow
          id="row-island-behavior"
          label="Clipboard Morph Alerts"
          description="Briefly display copied links, snippets, or files."
        >
          <CleanToggle
            checked={island.clipboard_alerts}
            onChange={(clipboard_alerts) =>
              void updateIslandConfig({ clipboard_alerts })
            }
            label="Clipboard alerts"
          />
        </SettingRow>

        <SettingRow
          label="Synced Lyrics (LRCLIB)"
          description="Lazily fetches time-synced LRC lines only when viewing Music lyrics."
        >
          <CleanToggle
            checked={island.lyrics_enabled}
            onChange={(lyrics_enabled) => void updateIslandConfig({ lyrics_enabled })}
            label="Synced lyrics"
          />
        </SettingRow>
      </SectionGroup>

      <SectionGroup title="Focus, Hydration & Quick Apps">
        <SettingRow
          id="row-island-hydration"
          label="Hydration Interval"
          description="Periodic gentle reminder morphed in Drop Island."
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
          label="Quick Reminder"
          description={`${reminders.length} active timer${reminders.length === 1 ? '' : 's'} scheduled inside core.`}
          stacked
        >
          <div className="flex flex-wrap items-center gap-2">
            <input
              type="text"
              value={remTitle}
              onChange={(e) => setRemTitle(e.target.value)}
              placeholder="Stretch, standup, deploy check…"
              className="flex-1 min-w-[200px] rounded-full border border-white/[0.08] bg-[#141418] px-3.5 py-1.5 text-[12.5px] text-[#F4F4F5] placeholder-[#686870] focus:border-white/25 focus:outline-none"
            />
            <select
              value={remMinutes}
              onChange={(e) => setRemMinutes(Number(e.target.value))}
              className="rounded-full border border-white/[0.08] bg-[#16161A] px-3 py-1.5 text-[12px] text-[#F4F4F5] focus:outline-none"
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
              Schedule
            </ActionButton>
          </div>
          {reminders.length > 0 && (
            <div className="mt-2 space-y-1.5">
              {reminders.slice(0, 4).map((r) => (
                <div
                  key={r.id}
                  className="flex items-center justify-between rounded-lg border border-white/[0.06] bg-[#111115] px-3 py-1.5 text-[12px]"
                >
                  <span className={r.done ? 'line-through text-[#686870]' : 'text-[#F4F4F5]'}>
                    {r.title}
                  </span>
                  <div className="flex items-center gap-2">
                    {!r.done && (
                      <button
                        type="button"
                        onClick={() => void completeReminder(r.id)}
                        className="text-[11px] text-[#8E8E96] hover:text-white"
                      >
                        Done
                      </button>
                    )}
                    <button
                      type="button"
                      onClick={() => void deleteReminder(r.id)}
                      className="text-[11px] text-[#686870] hover:text-red-300"
                    >
                      Remove
                    </button>
                  </div>
                </div>
              ))}
            </div>
          )}
        </SettingRow>

        <SettingRow
          id="row-island-bento"
          label="Bento Grid Cards (Max 4)"
          description="Choose which 4 quick cards render inside Island's Bento view."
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
                  className={`rounded-full border px-3 py-1 text-[12px] transition ${
                    active
                      ? 'border-white bg-white font-semibold text-[#09090B]'
                      : 'border-white/[0.08] bg-[#16161A] text-[#8E8E96] hover:text-[#F4F4F5]'
                  }`}
                >
                  {opt.label}
                </button>
              );
            })}
          </div>
        </SettingRow>

        <SettingRow
          id="row-island-quick-apps"
          label="Quick App Launcher Slots"
          description="One-click shortcuts shown in Island's Apps tab."
          stacked
        >
          <div className="flex flex-wrap items-center gap-2">
            <select
              value={appSlot}
              onChange={(e) => setAppSlot(Number(e.target.value))}
              className="rounded-full border border-white/[0.08] bg-[#16161A] px-3 py-1.5 text-[12px] text-[#F4F4F5] focus:outline-none"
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
              placeholder="Label (e.g. Terminal)"
              className="w-36 rounded-full border border-white/[0.08] bg-[#141418] px-3 py-1.5 text-[12px] text-[#F4F4F5] placeholder-[#686870] focus:border-white/25 focus:outline-none"
            />
            <input
              type="text"
              value={appPath}
              onChange={(e) => setAppPath(e.target.value)}
              placeholder="wt.exe or C:\Path\app.exe"
              className="flex-1 min-w-[180px] rounded-full border border-white/[0.08] bg-[#141418] px-3 py-1.5 font-mono text-[11.5px] text-[#F4F4F5] placeholder-[#686870] focus:border-white/25 focus:outline-none"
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
              Save Slot
            </ActionButton>
          </div>
          {(island.quick_apps ?? []).length > 0 && (
            <div className="mt-2 flex flex-wrap gap-1.5">
              {(island.quick_apps ?? []).map((app, i) => (
                <span
                  key={`${app.exe_path}-${i}`}
                  className="inline-flex items-center gap-2 rounded-full border border-white/[0.08] bg-[#111115] px-3 py-1 text-[11.5px] text-[#F4F4F5]"
                >
                  <span>{app.name}</span>
                  <button
                    type="button"
                    onClick={() => void removeIslandQuickApp(i)}
                    className="text-[#686870] hover:text-red-300"
                  >
                    ×
                  </button>
                </span>
              ))}
            </div>
          )}
        </SettingRow>
      </SectionGroup>

      <SectionGroup
        title="Calendar & Next Meeting"
        right={
          calendar.next_event ? (
            <span className="rounded-full border border-emerald-400/30 bg-emerald-400/10 px-2.5 py-0.5 font-mono text-[10.5px] text-emerald-300">
              {calendar.next_event.title} · {calendar.next_event.countdown_label}
            </span>
          ) : (
            <span className="font-mono text-[10.5px] text-[#686870]">No upcoming events</span>
          )
        }
      >
        <SettingRow
          id="row-island-calendar"
          label="Calendar .ics Subscription"
          description="Subscribe to Google Calendar, Outlook, or local .ics feeds in the background (with optional 1-click Join inside Bento)."
          stacked
        >
          <div className="flex flex-wrap items-center gap-2">
            <input
              type="text"
              value={icsDraft}
              onChange={(e) => setIcsDraft(e.target.value)}
              placeholder="https://calendar.google.com/calendar/ical/.../basic.ics"
              className="flex-1 min-w-[240px] rounded-full border border-white/[0.08] bg-[#141418] px-3.5 py-1.5 font-mono text-[11.5px] text-[#F4F4F5] placeholder-[#686870] focus:border-white/25 focus:outline-none"
            />
            <ActionButton
              size="sm"
              variant="primary"
              onClick={() => void setCalendarIcsUrl(icsDraft)}
            >
              Save ICS
            </ActionButton>
            {calendar.ics_url && (
              <ActionButton size="sm" onClick={() => void refreshCalendar()}>
                Refresh
              </ActionButton>
            )}
          </div>
        </SettingRow>

        <SettingRow
          label="Quick Schedule Event"
          description="Add a local meeting with countdown and Meet / Zoom / Teams join link."
          stacked
        >
          <div className="flex flex-wrap items-center gap-2">
            <input
              type="text"
              value={calTitle}
              onChange={(e) => setCalTitle(e.target.value)}
              placeholder="Design Sync"
              className="w-40 rounded-full border border-white/[0.08] bg-[#141418] px-3 py-1.5 text-[12px] text-[#F4F4F5] placeholder-[#686870] focus:border-white/25 focus:outline-none"
            />
            <select
              value={calInMin}
              onChange={(e) => setCalInMin(Number(e.target.value))}
              className="rounded-full border border-white/[0.08] bg-[#16161A] px-3 py-1.5 text-[12px] text-[#F4F4F5] focus:outline-none"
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
              className="rounded-full border border-white/[0.08] bg-[#16161A] px-3 py-1.5 text-[12px] text-[#F4F4F5] focus:outline-none"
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
              className="flex-1 min-w-[170px] rounded-full border border-white/[0.08] bg-[#141418] px-3 py-1.5 font-mono text-[11.5px] text-[#F4F4F5] placeholder-[#686870] focus:border-white/25 focus:outline-none"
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
              Add Event
            </ActionButton>
          </div>
          {(calendar.upcoming ?? []).length > 0 && (
            <div className="mt-2 space-y-1.5">
              {calendar.upcoming.slice(0, 4).map((ev) => (
                <div
                  key={ev.id}
                  className="flex items-center justify-between rounded-lg border border-white/[0.06] bg-[#111115] px-3 py-1.5 text-[12px]"
                >
                  <div className="min-w-0 truncate">
                    <span className="font-medium text-[#F4F4F5]">{ev.title}</span>
                    <span className="ml-2 font-mono text-[10.5px] text-[#8E8E96]">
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
                      className="text-[11px] text-[#686870] hover:text-red-300"
                    >
                      Remove
                    </button>
                  )}
                </div>
              ))}
            </div>
          )}
        </SettingRow>
      </SectionGroup>
    </div>
  );
};

type TbRuleKey =
  | 'desktop'
  | 'visible_window'
  | 'maximized_window'
  | 'start_opened'
  | 'battery_saver';

const TB_RULE_TABS: { key: TbRuleKey; label: string }[] = [
  { key: 'desktop', label: 'Desktop' },
  { key: 'visible_window', label: 'Visible Window' },
  { key: 'maximized_window', label: 'Maximized' },
  { key: 'start_opened', label: 'Start Menu' },
  { key: 'battery_saver', label: 'Battery Saver' },
];

const TB_TINT_SWATCHES = ['#0A0A0E', '#101014', '#0B1220', '#1B1B20', '#242427', '#F3F2EC', '#FFFFFF'];

export const TaskbarSection: React.FC = () => {
  const taskbarConfig = useDropStore((s) => s.taskbarConfig);
  const nativeTbState = useDropStore((s) => s.nativeTbState);
  const nativeTbBackend = useDropStore((s) => s.nativeTbBackend);
  const nativeTbContrastBoost = useDropStore((s) => s.nativeTbContrastBoost);
  const taskbarAlignment = useDropStore((s) => s.taskbarAlignment);
  const taskbarAutohide = useDropStore((s) => s.taskbarAutohide);
  const updateNativeTbConfig = useDropStore((s) => s.updateNativeTbConfig);
  const applyTranslucentTbPreset = useDropStore((s) => s.applyTranslucentTbPreset);
  const setTaskbarAlignment = useDropStore((s) => s.setTaskbarAlignment);
  const setTaskbarAutohide = useDropStore((s) => s.setTaskbarAutohide);
  const restoreNativeTaskbar = useDropStore((s) => s.restoreNativeTaskbar);
  const toggleStartMenu = useDropStore((s) => s.toggleStartMenu);

  const [tbRuleTab, setTbRuleTab] = useState<TbRuleKey>('desktop');
  const [ignoredDraft, setIgnoredDraft] = useState(
    (taskbarConfig.native_tb?.ignored_apps ?? []).join(', '),
  );

  const ntb: TranslucentTbConfig = taskbarConfig.native_tb ?? {
    enabled: false,
    auto_contrast: true,
    sync_pack_tint: false,
    rounded_enabled: false,
    rounded_mode: 'dock',
    round_on_maximized: true,
    corner_radius: 14,
    margin_x: 10,
    margin_top: 2,
    margin_bottom: 4,
    show_pill_border: true,
    pill_border_hex: '#FFFFFF',
    pill_border_alpha: 38,
    desktop: { enabled: true, mode: 'clear', color_hex: '#0A0A0E', alpha: 0, show_line: false },
    visible_window: { enabled: true, mode: 'blur', color_hex: '#0D0D12', alpha: 90, show_line: false },
    maximized_window: { enabled: true, mode: 'acrylic', color_hex: '#0A0A0E', alpha: 165, show_line: true },
    start_opened: { enabled: true, mode: 'acrylic', color_hex: '#0A0A0E', alpha: 185, show_line: true },
    battery_saver: { enabled: false, mode: 'opaque', color_hex: '#09090B', alpha: 235, show_line: true },
    ignored_apps: [],
  };
  const activeRule: TbStateRule = ntb[tbRuleTab];
  const backendLabel =
    nativeTbBackend === 'win11_xaml_tap' ? 'Win11 XAML TAP' : 'DWM Fallback';

  const patchActiveRule = (patch: Partial<TbStateRule>) => {
    void updateNativeTbConfig({
      [tbRuleTab]: { ...activeRule, ...patch },
    } as Partial<TranslucentTbConfig>);
  };

  return (
    <div className="animate-page-enter mx-auto max-w-[760px] pb-16">
      <PageHeader
        title="Taskbar"
        subtitle={`Alters your existing Windows 10/11 taskbar live (${backendLabel} · State: ${nativeTbState}).`}
        right={
          <ActionButton
            size="sm"
            variant="secondary"
            onClick={() => void restoreNativeTaskbar()}
          >
            Restore Windows Taskbar
          </ActionButton>
        }
      />

      <TaskbarPreviewStage />

      <SectionGroup
        title="Windows Taskbar Styling"
        right={
          <div className="flex items-center gap-1.5">
            <span className="rounded-full border border-white/[0.10] bg-[#16161A] px-2.5 py-0.5 font-mono text-[10.5px] uppercase text-[#A1A1AA]">
              {backendLabel}
            </span>
            <span className="rounded-full border border-white/[0.10] bg-[#16161A] px-2.5 py-0.5 font-mono text-[10.5px] uppercase text-[#A1A1AA]">
              State: {nativeTbState}
            </span>
          </div>
        }
      >
        <SettingRow
          id="row-taskbar-translucent"
          label="Enable Translucent Windows Taskbar"
          description="Removes Windows 11 opaque fill/stroke via documented XAML Diagnostics (zero replacement bars; restores automatically on exit)."
        >
          <CleanToggle
            checked={ntb.enabled}
            onChange={(enabled) => void updateNativeTbConfig({ enabled })}
            label="Enable Translucent Windows Taskbar"
          />
        </SettingRow>

        <SettingRow
          id="row-taskbar-presets"
          label="One-Click Appearance Presets"
          description="Sets your Desktop taskbar surface and activates TranslucentTB styling immediately."
          stacked
        >
          <div className="flex flex-wrap gap-1.5">
            {[
              { id: 'clear', label: 'Clear', mode: 'clear', hex: '#000000' },
              { id: 'blur', label: 'Blur', mode: 'blur', hex: '#14161D' },
              { id: 'acrylic', label: 'Acrylic', mode: 'acrylic', hex: '#0A0A0D' },
              { id: 'opaque', label: 'Opaque', mode: 'opaque', hex: '#0A0A0D' },
              { id: 'liquid_glass', label: 'Liquid Glass', mode: 'acrylic', hex: '#2A2E38' },
              { id: 'aero', label: 'Aero', mode: 'acrylic', hex: '#386898' },
              { id: 'midnight', label: 'Midnight', mode: 'acrylic', hex: '#0D1526' },
              { id: 'paper', label: 'Paper', mode: 'opaque', hex: '#F3F2EC' },
              { id: 'normal', label: 'Normal', mode: 'normal', hex: '#000000' },
            ].map((p) => {
              const active =
                ntb.enabled &&
                ntb.desktop.mode === p.mode &&
                (p.mode === 'normal' ||
                  p.mode === 'clear' ||
                  ntb.desktop.color_hex.toUpperCase() === p.hex);
              return (
                <ActionButton
                  key={p.id}
                  size="sm"
                  variant={active ? 'primary' : 'secondary'}
                  onClick={() => void applyTranslucentTbPreset(p.id)}
                >
                  {p.label}
                </ActionButton>
              );
            })}
          </div>
        </SettingRow>
      </SectionGroup>

      <SectionGroup title="Rounded Floating Taskbar">
        <SettingRow
          id="row-taskbar-rounded"
          label="Enable Rounded Taskbar"
          description="Clips and rounds your existing Windows 11 taskbar into a floating pill with native XAML corner radius."
        >
          <CleanToggle
            checked={ntb.rounded_enabled ?? false}
            onChange={(rounded_enabled) =>
              void updateNativeTbConfig({
                enabled: rounded_enabled ? true : ntb.enabled,
                rounded_enabled,
              })
            }
            label="Enable rounded taskbar"
          />
        </SettingRow>

        <SettingRow
          label="Dock Style"
          description="Compact Dock wraps only your app icons like macOS; Full Bar Pill rounds the entire taskbar."
        >
          <SegmentedPill<'dock' | 'full'>
            size="sm"
            value={ntb.rounded_mode === 'full' ? 'full' : 'dock'}
            onChange={(rounded_mode) =>
              void updateNativeTbConfig({
                enabled: true,
                rounded_enabled: true,
                rounded_mode,
              })
            }
            options={[
              { value: 'dock', label: 'Compact Dock' },
              { value: 'full', label: 'Full Bar Pill' },
            ]}
          />
        </SettingRow>

        <SettingRow
          label="Floating Shape Presets"
          description="Quick corner radius and padding profiles."
        >
          <div className="flex flex-wrap gap-1.5">
            {[
              { label: 'Compact Dock', rounded_mode: 'dock' as const, corner_radius: 16, margin_x: 10, margin_top: 2, margin_bottom: 5 },
              { label: 'Pill Dock', rounded_mode: 'dock' as const, corner_radius: 22, margin_x: 14, margin_top: 2, margin_bottom: 6 },
              { label: 'Full Bar Pill', rounded_mode: 'full' as const, corner_radius: 14, margin_x: 8, margin_top: 2, margin_bottom: 4 },
            ].map((s) => (
              <ActionButton
                key={s.label}
                size="sm"
                onClick={() =>
                  void updateNativeTbConfig({
                    enabled: true,
                    rounded_enabled: true,
                    rounded_mode: s.rounded_mode,
                    corner_radius: s.corner_radius,
                    margin_x: s.margin_x,
                    margin_top: s.margin_top,
                    margin_bottom: s.margin_bottom,
                  })
                }
              >
                {s.label}
              </ActionButton>
            ))}
          </div>
        </SettingRow>

        <SettingRow
          label="Corner Radius"
          description="Roundness of the floating taskbar pill corners."
        >
          <CleanSlider
            value={ntb.corner_radius ?? 14}
            min={4}
            max={26}
            step={1}
            onChange={(corner_radius) => void updateNativeTbConfig({ corner_radius })}
            formatValue={(v) => `${v}px`}
            ariaLabel="Taskbar corner radius"
          />
        </SettingRow>

        <SettingRow
          label={ntb.rounded_mode === 'full' ? 'Horizontal Edge Margin' : 'Dock Side Padding'}
          description={
            ntb.rounded_mode === 'full'
              ? 'Left and right screen inset for the full-width rounded bar.'
              : 'Inner horizontal breathing room around your centered app icons.'
          }
        >
          <CleanSlider
            value={ntb.margin_x ?? 10}
            min={0}
            max={28}
            step={1}
            onChange={(margin_x) => void updateNativeTbConfig({ margin_x })}
            formatValue={(v) => `${v}px`}
            ariaLabel="Taskbar horizontal margin or padding"
          />
        </SettingRow>

        <SettingRow
          label="Top Gap"
          description="Top padding above the rounded taskbar pill."
        >
          <CleanSlider
            value={ntb.margin_top ?? 2}
            min={0}
            max={10}
            step={1}
            onChange={(margin_top) => void updateNativeTbConfig({ margin_top })}
            formatValue={(v) => `${v}px`}
            ariaLabel="Taskbar top gap"
          />
        </SettingRow>

        <SettingRow
          label="Bottom Lift"
          description="Space between the floating taskbar and bottom monitor edge."
        >
          <CleanSlider
            value={ntb.margin_bottom ?? 4}
            min={0}
            max={14}
            step={1}
            onChange={(margin_bottom) => void updateNativeTbConfig({ margin_bottom })}
            formatValue={(v) => `${v}px`}
            ariaLabel="Taskbar bottom lift"
          />
        </SettingRow>

        <SettingRow
          label="Crisp Pill Rim Border"
          description="Draws a subtle 1px rounded glass outline around the floating taskbar."
        >
          <CleanToggle
            checked={ntb.show_pill_border ?? true}
            onChange={(show_pill_border) => void updateNativeTbConfig({ show_pill_border })}
            label="Crisp pill rim border"
          />
        </SettingRow>

        <SettingRow
          label="Keep Rounded When Maximized"
          description="Keep the rounded floating pill active even when a window is maximized."
        >
          <CleanToggle
            checked={ntb.round_on_maximized ?? true}
            onChange={(round_on_maximized) =>
              void updateNativeTbConfig({ round_on_maximized })
            }
            label="Keep rounded when maximized"
          />
        </SettingRow>
      </SectionGroup>

      <SectionGroup title="Smart Enhancements & Native Controls">
        <SettingRow
          id="row-taskbar-enhancements"
          label="White-Wallpaper Contrast Guard"
          description="Samples screen luminance right above your taskbar so bright white wallpapers or apps never wash out white icons."
        >
          <div className="flex items-center gap-2.5">
            {nativeTbContrastBoost && (
              <span className="rounded-full border border-emerald-400/30 bg-emerald-400/10 px-2 py-0.5 font-mono text-[10px] uppercase text-emerald-300">
                Guard Active
              </span>
            )}
            <CleanToggle
              checked={ntb.auto_contrast ?? true}
              onChange={(auto_contrast) => void updateNativeTbConfig({ auto_contrast })}
              label="White-wallpaper contrast guard"
            />
          </div>
        </SettingRow>

        <SettingRow
          label="Sync Tint to Active Setup Pack"
          description="Subtly blends your Windows taskbar tint with the currently applied Setup Pack accent color."
        >
          <CleanToggle
            checked={ntb.sync_pack_tint ?? false}
            onChange={(sync_pack_tint) => void updateNativeTbConfig({ sync_pack_tint })}
            label="Sync tint to active setup pack"
          />
        </SettingRow>

        <SettingRow
          label="Windows 11 Icon Alignment"
          description="Switches native taskbar icon alignment directly in Windows shell settings."
        >
          <SegmentedPill<'center' | 'left'>
            size="sm"
            value={taskbarAlignment}
            onChange={(align) => void setTaskbarAlignment(align)}
            options={[
              { value: 'center', label: 'Center' },
              { value: 'left', label: 'Left' },
            ]}
          />
        </SettingRow>

        <SettingRow
          label="System Auto-Hide Taskbar"
          description="Uses native Windows Shell AppBar auto-hide so the taskbar slides away until hovered."
        >
          <CleanToggle
            checked={taskbarAutohide}
            onChange={(ah) => void setTaskbarAutohide(ah)}
            label="System auto-hide taskbar"
          />
        </SettingRow>

        <SettingRow
          id="row-start-launcher"
          label="Native Drop Start Launcher"
          description="Instant Spotlight search for installed Windows apps, settings, and quick math alongside Windows Start."
        >
          <ActionButton
            size="sm"
            variant="primary"
            onClick={() => void toggleStartMenu()}
          >
            Open Launcher (Ctrl+Alt+Space)
          </ActionButton>
        </SettingRow>
      </SectionGroup>

      <SectionGroup title="Dynamic Per-State Rules">
        <SettingRow
          id="row-taskbar-rules"
          label="Rule Trigger State"
          description="Customize native taskbar opacity, blur/acrylic mode, tint, and Win11 top border hairline per state."
          stacked
        >
          <div className="space-y-3">
            <div className="flex flex-wrap gap-1.5">
              {TB_RULE_TABS.map((t) => (
                <button
                  key={t.key}
                  type="button"
                  onClick={() => setTbRuleTab(t.key)}
                  className={`rounded-full border px-3 py-1 text-[11.5px] transition ${
                    tbRuleTab === t.key
                      ? 'border-white bg-white font-semibold text-[#09090B]'
                      : 'border-white/[0.08] bg-[#16161A] text-[#8E8E96] hover:text-[#F4F4F5]'
                  }`}
                >
                  {t.label}
                </button>
              ))}
            </div>

            <div className="space-y-3 rounded-xl border border-white/[0.08] bg-[#111115] p-3.5">
              <div className="flex items-center justify-between gap-3">
                <span className="text-[12.5px] font-medium text-[#F4F4F5]">
                  Rule Active ({TB_RULE_TABS.find((t) => t.key === tbRuleTab)?.label})
                </span>
                <CleanToggle
                  checked={activeRule.enabled}
                  onChange={(enabled) => patchActiveRule({ enabled })}
                  label="Enable dynamic rule"
                />
              </div>

              <div className="flex flex-wrap items-center justify-between gap-2">
                <span className="text-[12px] text-[#8E8E96]">Appearance Mode</span>
                <SegmentedPill<TbStateMode>
                  size="sm"
                  value={activeRule.mode}
                  onChange={(mode) => patchActiveRule({ mode })}
                  options={[
                    { value: 'normal', label: 'Normal' },
                    { value: 'clear', label: 'Clear' },
                    { value: 'blur', label: 'Blur' },
                    { value: 'acrylic', label: 'Acrylic' },
                    { value: 'opaque', label: 'Opaque' },
                  ]}
                />
              </div>

              <div className="flex flex-wrap items-center justify-between gap-2">
                <span className="text-[12px] text-[#8E8E96]">Tint & Alpha Opacity</span>
                <div className="flex items-center gap-2.5">
                  <div className="flex items-center gap-1.5">
                    {TB_TINT_SWATCHES.map((hex) => (
                      <button
                        key={hex}
                        type="button"
                        onClick={() => patchActiveRule({ color_hex: hex })}
                        className={`h-4 w-4 rounded-full border ${
                          activeRule.color_hex.toUpperCase() === hex
                            ? 'scale-110 border-white ring-1 ring-white/40'
                            : 'border-white/25'
                        }`}
                        style={{ backgroundColor: hex }}
                        aria-label={`Tint ${hex}`}
                      />
                    ))}
                  </div>
                  <CleanSlider
                    value={activeRule.alpha}
                    min={0}
                    max={255}
                    step={5}
                    onChange={(alpha) => patchActiveRule({ alpha })}
                    formatValue={(v) => `${Math.round((v / 255) * 100)}%`}
                    ariaLabel="Taskbar rule alpha"
                  />
                </div>
              </div>

              <div className="flex items-center justify-between gap-2">
                <span className="text-[12px] text-[#8E8E96]">Show Win11 Top Border Line</span>
                <CleanToggle
                  checked={activeRule.show_line}
                  onChange={(show_line) => patchActiveRule({ show_line })}
                  label="Show taskbar border line"
                />
              </div>
            </div>
          </div>
        </SettingRow>
      </SectionGroup>

      <SectionGroup title="Exclusions & Fail-Safe Recovery">
        <SettingRow
          id="row-taskbar-ignored"
          label="Ignored Executables"
          description="Comma-separated process names excluded from Visible / Maximized taskbar triggers."
          stacked
        >
          <div className="flex flex-wrap items-center gap-2">
            <input
              type="text"
              value={ignoredDraft}
              onChange={(e) => setIgnoredDraft(e.target.value)}
              placeholder="discord.exe, spotify.exe"
              className="flex-1 min-w-[220px] rounded-full border border-white/[0.08] bg-[#141418] px-3.5 py-1.5 font-mono text-[11.5px] text-[#F4F4F5] placeholder-[#686870] focus:border-white/25 focus:outline-none"
            />
            <ActionButton
              size="sm"
              onClick={() => {
                const parsed = ignoredDraft
                  .split(',')
                  .map((s) => s.trim())
                  .filter(Boolean);
                void updateNativeTbConfig({ ignored_apps: parsed });
              }}
            >
              Save Ignored
            </ActionButton>
          </div>
        </SettingRow>

        <SettingRow
          label="Emergency Instant Restore"
          description="Always restores default Windows taskbar appearance on exit, crash, or hotkey press."
        >
          <kbd className="rounded-md border border-white/[0.08] bg-[#141418] px-2.5 py-1 font-mono text-[11px] text-[#A1A1AA]">
            Ctrl+Alt+Shift+T
          </kbd>
        </SettingRow>
      </SectionGroup>
    </div>
  );
};
