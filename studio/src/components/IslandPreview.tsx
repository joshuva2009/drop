import React, { useState } from 'react';
import {
  Bluetooth,
  Moon,
  Music,
  Pause,
  Play,
  SkipBack,
  SkipForward,
  Sun,
  Volume2,
  Wifi,
} from 'lucide-react';
import {
  DEFAULT_ISLAND_TABS,
  DEFAULT_TODAY_CARDS,
  ISLAND_TABS,
  MAX_ISLAND_TABS,
  MAX_TODAY_CARDS,
} from '../lib/islandTabs';
import { FINISHES, islandAccent } from '../lib/islandFinishes';
import { useDropStore } from '../store/useDropStore';
import { DesktopPicture, SURFACE_STYLES } from './LivePreviewStage';
import { MusicBar } from './MusicBar';
import { ActionButton, SegmentedPill } from './SettingRow';

/** Sample content for each Today card: headline, then the quiet line under it. */
const TODAY_SAMPLES: Record<string, [string, string]> = {
  weather: ['29°', 'Chennai · Clear'],
  calendar: ['Design review', 'In 20 min'],
  worldclock: ['12:04', 'London · 06:34'],
  battery: ['84%', 'Battery'],
  focus_timer: ['25:00', 'Focus timer'],
  pc_stats: ['CPU 12%', '8200 MB'],
};

const CONTROL_TILES = [
  { label: 'Wi-Fi', Icon: Wifi, on: true },
  { label: 'Bluetooth', Icon: Bluetooth, on: false },
  { label: 'Focus', Icon: Moon, on: false },
  { label: 'Night light', Icon: Sun, on: false },
];

/** Positions below mirror the native drawing in core-rs/src/island_tabs.rs (396 × 184). */
export const IslandPreviewStage: React.FC = () => {
  const island = useDropStore((s) => s.island);
  const packs = useDropStore((s) => s.packs);
  const activePackSlug = useDropStore((s) => s.activePackSlug);
  const testIslandAlert = useDropStore((s) => s.testIslandAlert);
  const toggleIslandExpand = useDropStore((s) => s.toggleIslandExpand);
  const [expanded, setExpanded] = useState(true);
  const [tab, setTab] = useState('music');
  const [playing, setPlaying] = useState(true);

  const surface = SURFACE_STYLES[island.theme] ?? SURFACE_STYLES.obsidian;
  const isPaper = Boolean(FINISHES.find((f) => f.id === island.theme)?.light);
  const accent = islandAccent(
    island.theme,
    island.accent_hex,
    packs.find((p) => p.slug === activePackSlug)?.accent_hex,
  );
  const shape = island.style || 'notch';
  const offsetShift = Math.max(-64, Math.min(64, Math.round((island.offset_x ?? 0) * 0.14)));

  const chosen = (island.nav_tabs ?? DEFAULT_ISLAND_TABS).slice(0, MAX_ISLAND_TABS);
  const tabs = ISLAND_TABS.filter((t) => chosen.includes(t.id));
  const activeTab = tabs.some((t) => t.id === tab) ? tab : (tabs[0]?.id ?? 'music');

  const tint = (alpha: number) => (isPaper ? `rgba(0,0,0,${alpha})` : `rgba(255,255,255,${alpha})`);
  const inverse = isPaper ? '#FFFFFF' : '#0A0A0C';
  const cards = (
    island.bento_cards?.length ? island.bento_cards : DEFAULT_TODAY_CARDS
  ).slice(0, MAX_TODAY_CARDS);

  const frame: React.CSSProperties = {
    background: surface.bg,
    borderStyle: 'solid',
    borderColor: surface.border,
    borderWidth: shape === 'notch' ? '0 1px 1px' : '1px',
    color: surface.text,
    backdropFilter: surface.specular ? 'blur(18px)' : undefined,
  };

  return (
    <div>
      <div className="relative flex h-[calc(100vh-220px)] min-h-[380px] flex-col items-center overflow-hidden bg-wash">
        <DesktopPicture className="absolute inset-0 h-full w-full" />

        <div
          className={`relative z-10 ${shape === 'notch' ? '' : 'mt-6'}`}
          style={{ transform: `translateX(${offsetShift}px)` }}
        >
          {!expanded && shape === 'line' ? (
            <button
              type="button"
              aria-label="Open the island preview"
              onClick={() => setExpanded(true)}
              className="block h-1.5 w-24 rounded-full"
              style={{ background: surface.bg, border: `1px solid ${surface.border}` }}
            />
          ) : !expanded ? (
            <button
              type="button"
              aria-label="Open the island preview"
              onClick={() => setExpanded(true)}
              className={`flex h-9 w-[212px] items-center gap-2 pr-2 pl-2.5 ${
                shape === 'notch' ? 'rounded-b-[18px]' : 'rounded-full'
              }`}
              style={frame}
            >
              <span
                className="flex h-[22px] w-[22px] shrink-0 items-center justify-center rounded-[6px]"
                style={{ background: tint(0.14) }}
              >
                <Music className="h-3 w-3" />
              </span>
              <span className="min-w-0 flex-1 truncate text-left text-[12.5px] font-semibold">
                Solitude
              </span>
              {island.resting_music_style === 'waveform' ? (
                <span className="flex items-center gap-[2px] pr-1">
                  {[7, 11, 15, 11, 7].map((h, i) => (
                    <span
                      key={i}
                      className="w-[2px] rounded-full"
                      style={{ height: h, background: surface.text }}
                    />
                  ))}
                </span>
              ) : (
                <span
                  className="flex h-[26px] w-[26px] shrink-0 items-center justify-center rounded-full"
                  style={{
                    background:
                      'repeating-radial-gradient(circle, #1b1b1e 0 1.5px, #2f2f34 1.5px 2.5px)',
                  }}
                >
                  <span
                    className="h-2 w-2 rounded-full"
                    style={{ background: accent }}
                  />
                </span>
              )}
            </button>
          ) : (
            <div
              className={`relative h-[184px] w-[396px] ${
                shape === 'notch' ? 'rounded-b-[32px]' : 'rounded-[32px]'
              }`}
              style={frame}
            >
              {activeTab === 'music' && (
                <>
                  <span
                    className="absolute top-[14px] left-5 flex h-[50px] w-[50px] items-center justify-center rounded-[11px]"
                    style={{ background: tint(0.12) }}
                  >
                    <Music className="h-5 w-5" style={{ color: surface.muted }} />
                  </span>
                  <div className="absolute top-4 right-5 left-[84px]">
                    <div className="truncate text-[15.5px] leading-[22px] font-semibold">
                      Solitude
                    </div>
                    <div
                      className="truncate text-[13px] leading-5"
                      style={{ color: surface.muted }}
                    >
                      {island.lyrics_enabled && playing
                        ? 'The line being sung right now'
                        : 'Drop Audio'}
                    </div>
                  </div>

                  <div
                    className="absolute top-[75px] right-5 left-5 flex items-center gap-2 text-[11.5px] leading-4 font-medium tabular-nums"
                    style={{ color: surface.muted }}
                  >
                    <span className="w-[38px]">1:24</span>
                    <MusicBar
                      style={island.scrubber_style ?? 'wave'}
                      width={262}
                      progress={0.42}
                      moving={playing && island.motion_mode !== 'battery_saver'}
                      fill={accent}
                      empty={tint(0.2)}
                    />
                    <span className="w-[38px] text-right">3:18</span>
                  </div>

                  <div className="absolute inset-x-0 top-[100px] flex h-9 items-center justify-center gap-[26px]">
                    <SkipBack className="h-[18px] w-[18px]" fill="currentColor" aria-hidden />
                    <button
                      type="button"
                      aria-label={playing ? 'Pause the sample track' : 'Play the sample track'}
                      onClick={() => setPlaying((p) => !p)}
                      className="flex h-9 w-9 items-center justify-center rounded-full"
                    >
                      {playing ? (
                        <Pause className="h-[22px] w-[22px]" fill="currentColor" strokeWidth={0} />
                      ) : (
                        <Play className="h-[22px] w-[22px]" fill="currentColor" strokeWidth={0} />
                      )}
                    </button>
                    <SkipForward className="h-[18px] w-[18px]" fill="currentColor" aria-hidden />
                  </div>
                </>
              )}

              {activeTab === 'controls' && (
                <div className="absolute top-5 right-5 left-5 flex h-[118px] gap-2">
                  {[
                    { Icon: Sun, level: 72 },
                    { Icon: Volume2, level: 46 },
                  ].map(({ Icon, level }, i) => (
                    <span
                      key={i}
                      className="relative w-10 shrink-0 overflow-hidden rounded-[14px]"
                      style={{ background: tint(0.1) }}
                    >
                      <span
                        className="absolute inset-x-0 bottom-0 rounded-[14px]"
                        style={{ height: `${level}%`, background: surface.text }}
                      />
                      <Icon
                        className="absolute bottom-2 left-1/2 h-4 w-4 -translate-x-1/2"
                        style={{ color: inverse }}
                      />
                    </span>
                  ))}
                  <span className="ml-1 grid flex-1 grid-cols-2 gap-2">
                    {CONTROL_TILES.map(({ label, Icon, on }) => (
                      <span
                        key={label}
                        className="flex items-center gap-2.5 rounded-[16px] px-3.5 text-[12.5px] font-semibold whitespace-nowrap"
                        style={{
                          background: on ? surface.text : tint(0.1),
                          color: on ? inverse : surface.text,
                        }}
                      >
                        <Icon className="h-4 w-4 shrink-0" />
                        {label}
                      </span>
                    ))}
                  </span>
                </div>
              )}

              {activeTab === 'bento' && (
                <div className="absolute top-5 right-5 left-5 flex h-[118px] gap-2">
                  {cards.map((id) => {
                    if (id === 'todo') {
                      return (
                        <span
                          key={id}
                          className="flex min-w-0 flex-1 flex-col justify-center gap-2.5 rounded-[18px] px-4 text-[12.5px] font-medium"
                          style={{ background: tint(0.1) }}
                        >
                          {['Reply to Sam', 'Book tickets'].map((t) => (
                            <span key={t} className="flex items-center gap-2.5">
                              <span
                                className="h-3 w-3 rounded-full border-[1.5px]"
                                style={{ borderColor: surface.muted }}
                              />
                              {t}
                            </span>
                          ))}
                        </span>
                      );
                    }
                    const [headline, sub] = TODAY_SAMPLES[id] ?? TODAY_SAMPLES.worldclock;
                    return (
                      <span
                        key={id}
                        className="flex min-w-0 flex-1 flex-col justify-center rounded-[18px] px-4"
                        style={{ background: tint(0.1) }}
                      >
                        <span
                          className={`truncate font-semibold tracking-[-0.015em] ${
                            headline.length > 7 ? 'text-[17px]' : 'text-[30px] leading-9'
                          }`}
                        >
                          {headline}
                        </span>
                        <span
                          className="mt-1 truncate text-[12px]"
                          style={{ color: surface.muted }}
                        >
                          {sub}
                        </span>
                      </span>
                    );
                  })}
                </div>
              )}

              {!['music', 'controls', 'bento'].includes(activeTab) && (
                <span
                  className="absolute top-5 right-5 left-5 flex h-[118px] items-center justify-center text-[13px]"
                  style={{ color: surface.muted }}
                >
                  {activeTab === 'shelf'
                    ? 'Drop files here to keep them handy'
                    : tabs.find((t) => t.id === activeTab)?.label}
                </span>
              )}

              <div className="absolute inset-x-0 bottom-2 flex justify-center">
                {tabs.map(({ id, Icon, label }) => {
                  const active = id === activeTab;
                  return (
                    <button
                      key={id}
                      type="button"
                      aria-label={label}
                      aria-pressed={active}
                      title={label}
                      onClick={() => setTab(id)}
                      className="flex h-6 w-11 items-center justify-center"
                    >
                      <span
                        className="flex h-6 w-9 items-center justify-center rounded-full transition-colors"
                        style={{
                          background: active ? tint(0.15) : 'transparent',
                          color: active ? surface.text : surface.muted,
                        }}
                      >
                        <Icon className="h-[15px] w-[15px]" />
                      </span>
                    </button>
                  );
                })}
              </div>
            </div>
          )}
        </div>
      </div>

      <div className="mt-4 flex flex-wrap items-center justify-between gap-3">
        <SegmentedPill
          size="sm"
          value={expanded ? 'open' : 'resting'}
          onChange={(v) => setExpanded(v === 'open')}
          options={[
            { value: 'open', label: 'Open' },
            { value: 'resting', label: 'Resting' },
          ]}
        />
        <div className="flex items-center gap-1">
          <ActionButton size="sm" variant="ghost" onClick={() => void testIslandAlert()}>
            Test alert
          </ActionButton>
          <ActionButton size="sm" onClick={() => void toggleIslandExpand()}>
            Open on desktop
          </ActionButton>
        </div>
      </div>
    </div>
  );
};
