import React, { useEffect, useMemo, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { Plus, Search } from 'lucide-react';
import { FinishSample } from '../components/FinishSample';
import { AccentPicker, PictureOption } from '../components/Pickers';
import {
  ActionButton,
  CleanToggle,
  Disclosure,
  SectionGroup,
  SegmentedPill,
  SettingRow,
} from '../components/SettingRow';
import { WidgetCard } from '../components/WidgetCard';
import { WidgetDesktop, useWidgetLook } from '../components/WidgetDesktop';
import { WidgetInspector } from '../components/WidgetInspector';
import { DesktopPicture } from '../components/LivePreviewStage';
import { isTauriRuntime } from '../lib/tauriBridge';
import { WIDGET_BLURBS } from '../lib/widgetsApi';
import { WIDGET_LAYOUTS } from '../lib/widgetLayouts';
import {
  CARD_EDGES,
  CARD_SHAPES,
  FEATURED_WIDGET_FINISHES,
  WIDGET_DIMS,
  WIDGET_FINISHES,
  WIDGET_FINISH_GROUPS,
  cardRadius,
  type WidgetFinish,
} from '../lib/widgetLooks';
import { useDropStore } from '../store/useDropStore';
import type { WidgetCatalogItem, WidgetV2Size } from '../types/drop';

const FEATURED_KINDS = [
  'gaming-fps-hud',
  'gaming-system-rings',
  'gaming-audio-reactive',
  'gaming-quick-launch',
  'clock-aesthetic',
  'media-vinyl',
  'visualizer-edge',
  'weather-current',
  'calendar-month',
  'clock-world',
  'batteries-ring',
  'media-badge',
  'system-telemetry',
];

const CATEGORIES = ['All', 'Gaming', 'Clocks', 'Media', 'Weather', 'Productivity', 'System & Dev'];

const DESK: [number, number] = [1920, 1080];
/** A smaller screen for layout pictures, so the widgets are big enough to read. */
const THUMB: [number, number] = [1280, 800];

/** Room each size gets on its gallery picture. */
const GALLERY_SCALE: Record<WidgetV2Size, number> = {
  small: 0.86,
  medium: 0.74,
  large: 0.42,
  wide: 0.53,
  hero: 0.58,
  custom: 0.74,
};

export const WidgetsPage: React.FC = () => {
  const catalog = useDropStore((s) => s.widgetsCatalog);
  const widgetsV2 = useDropStore((s) => s.widgetsV2);
  const monitors = useDropStore((s) => s.monitors);
  const selectedId = useDropStore((s) => s.selectedWidgetInstanceId);
  const select = useDropStore((s) => s.setSelectedWidgetInstanceId);
  const refresh = useDropStore((s) => s.refreshWidgetsV2);
  const addWidget = useDropStore((s) => s.addWidgetV2);
  const updateWidget = useDropStore((s) => s.updateWidgetV2);
  const setGlobal = useDropStore((s) => s.setWidgetsGlobalV2);
  const applyLayout = useDropStore((s) => s.applyWidgetPresetV2);
  const exportLayout = useDropStore((s) => s.exportWidgetLayoutV2);
  const importLayout = useDropStore((s) => s.importWidgetLayoutV2);
  const togglePeek = useDropStore((s) => s.toggleWidgetPeekV2);
  const openClassic = useDropStore((s) => s.setCloudStoreOpen);
  const installedCount = useDropStore((s) => s.installedWidgets.length);
  const highlighted = useDropStore((s) => s.highlightedAnchor);
  const showToast = useDropStore((s) => s.showToast);
  const lookFor = useWidgetLook();

  const [allFinishes, setAllFinishes] = useState(
    () =>
      !widgetsV2.sync_material_with_island &&
      !FEATURED_WIDGET_FINISHES.includes(widgetsV2.global_material),
  );
  const [allKinds, setAllKinds] = useState(false);
  const [category, setCategory] = useState('All');
  const [query, setQuery] = useState('');
  const [layoutText, setLayoutText] = useState('');

  useEffect(() => {
    void refresh();
  }, [refresh]);

  // Search can point at a setting that lives in the view for all widgets.
  useEffect(() => {
    if (highlighted === 'row-widget-lock') select(null);
  }, [highlighted, select]);

  const { instances } = widgetsV2;
  const selected = instances.find((i) => i.instance_id === selectedId) ?? null;
  const names = useMemo(
    () => Object.fromEntries(catalog.map((c) => [c.kind, c.name])),
    [catalog],
  );

  const dpi = instances[0]?.dpi_scale || 1;
  const primary = monitors.find((m) => m.is_primary) ?? monitors[0];
  const desk: [number, number] = primary
    ? [Math.round(primary.width / dpi), Math.round(primary.height / dpi)]
    : DESK;

  const text = query.trim().toLowerCase();
  const gallery = catalog
    .filter((w) => {
      if (text) return `${w.name} ${w.kind} ${w.category}`.toLowerCase().includes(text);
      if (!allKinds) return FEATURED_KINDS.includes(w.kind);
      return category === 'All' || w.category === category;
    })
    .sort((a, b) => {
      const rank = (w: WidgetCatalogItem) => (FEATURED_KINDS.indexOf(w.kind) + 100) % 100;
      return rank(a) - rank(b);
    });

  const now = new Date();
  // A wallpaper accent can be near-white, which would not show on the sample's pale ground.
  const { global_accent = 'auto' } = widgetsV2;
  const edgeAccent = global_accent === 'auto' ? '#E0A34A' : global_accent;
  const matching = widgetsV2.sync_material_with_island;
  const card = { shape: widgetsV2.card_shape ?? 'round', edge: widgetsV2.card_edge ?? 'fine' };

  const finishTile = (f: WidgetFinish) => (
    <PictureOption
      key={f.id}
      label={f.label}
      active={!matching && widgetsV2.global_material === f.id}
      background="none"
      height={76}
      onClick={() => void setGlobal({ sync_material_with_island: false, global_material: f.id })}
    >
      <FinishSample material={f.id} />
    </PictureOption>
  );
  const matchTile = (
    <PictureOption
      key="island"
      label="Match island"
      active={matching}
      background="none"
      height={76}
      onClick={() => void setGlobal({ sync_material_with_island: true })}
    >
      <FinishSample material="inherit" />
    </PictureOption>
  );

  return (
    <div className="animate-page-enter mx-auto max-w-[1328px] pt-6 pb-16">
      <div className="mb-16 grid grid-cols-[minmax(416px,1.15fr)_minmax(440px,1fr)] gap-x-14 xl:gap-x-[72px]">
        <div id="row-widget-content" className="sticky top-6 self-start">
          <WidgetDesktop
            widgets={instances}
            desk={desk}
            selectedId={selected?.instance_id}
            onSelect={select}
            onMove={(id, x, y) => void updateWidget(id, { x, y })}
            names={names}
          />
          <div className="mt-3 flex min-h-9 flex-wrap items-center justify-between gap-x-4 gap-y-2">
            <p className="text-body text-mute">
              {instances.length === 0
                ? 'Nothing on your desktop yet. Pick a layout or a widget below.'
                : widgetsV2.lock_all
                  ? 'Widgets are locked in place. Click Unlock to drag them.'
                  : 'Drag any widget to move it, or click to customize.'}
            </p>
            {instances.length > 0 && (
              <div className="flex items-center gap-1">
                <ActionButton
                  size="sm"
                  variant={widgetsV2.lock_all ? 'primary' : 'ghost'}
                  onClick={() => void setGlobal({ lock_all: !widgetsV2.lock_all })}
                >
                  {widgetsV2.lock_all ? 'Unlock dragging' : 'Lock positions'}
                </ActionButton>
                <ActionButton
                  size="sm"
                  variant="ghost"
                  className="-mr-4"
                  onClick={() => void applyLayout('clean_slate')}
                >
                  Clear all
                </ActionButton>
              </div>
            )}
          </div>
          {selected && (
            <div className="relative mt-4 flex h-[236px] items-center justify-center overflow-hidden bg-wash">
              <DesktopPicture className="absolute inset-0 h-full w-full scale-150" />
              <WidgetCard
                kind={selected.kind}
                size={selected.size}
                look={lookFor(selected.material, selected.accent)}
                shape={card.shape}
                edge={card.edge}
                settings={selected.settings}
                opacity={selected.opacity}
                width={selected.width}
                height={selected.height}
                scale={Math.min(1.1, 360 / selected.width, 200 / selected.height)}
                now={now}
                moving
              />
            </div>
          )}
        </div>

        <div className="min-w-0">
          <header className="mb-5 flex items-center justify-between gap-6">
            <h1 className="font-display text-hero leading-[1.05] tracking-[-0.013em]">Widgets</h1>
            <CleanToggle
              checked={widgetsV2.enabled}
              onChange={(enabled) => void setGlobal({ enabled })}
              label="Show widgets"
            />
          </header>

          {selected && (
            <div className="mb-2">
              <SegmentedPill<'all' | 'one'>
                value="one"
                onChange={(v) => v === 'all' && select(null)}
                options={[
                  { value: 'all', label: 'All widgets' },
                  { value: 'one', label: names[selected.kind] ?? selected.kind },
                ]}
              />
            </div>
          )}

          {selected ? (
            <WidgetInspector
              key={selected.instance_id}
              instance={selected}
              catalogItem={catalog.find((c) => c.kind === selected.kind)}
            />
          ) : (
            <>
              <div className="mb-10 divide-y divide-line">
                <SettingRow id="row-widget-finish" label="Finish" stacked>
                  {allFinishes ? (
                    <div className="space-y-7">
                      {WIDGET_FINISH_GROUPS.map((g, i) => (
                        <div key={g.title}>
                          <h3 className="mb-3 text-body text-mute">{g.title}</h3>
                          <div className="grid grid-cols-4 gap-x-3 gap-y-5">
                            {i === 0 && matchTile}
                            {g.finishes.map(finishTile)}
                          </div>
                        </div>
                      ))}
                    </div>
                  ) : (
                    <div className="grid grid-cols-4 gap-x-3 gap-y-5">
                      {matchTile}
                      {WIDGET_FINISHES.filter((f) => FEATURED_WIDGET_FINISHES.includes(f.id)).map(
                        finishTile,
                      )}
                    </div>
                  )}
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

                <SettingRow
                  label="Accent"
                  description="Colors small highlights, like today’s date and progress rings."
                  stacked
                >
                  <AccentPicker
                    value={widgetsV2.global_accent ?? 'auto'}
                    auto={{
                      value: 'auto',
                      name: 'From the wallpaper',
                      color: 'linear-gradient(135deg, #2f55c8, #f0a27e)',
                    }}
                    onChange={(global_accent) => void setGlobal({ global_accent })}
                  />
                </SettingRow>

                <SettingRow label="Corners" stacked>
                  <div className="grid grid-cols-4 gap-3">
                    {CARD_SHAPES.map(({ id, label }) => (
                      <PictureOption
                        key={id}
                        label={label}
                        active={card.shape === id}
                        onClick={() => void setGlobal({ card_shape: id })}
                      >
                        <span
                          className="block h-9 w-[62px] bg-ink"
                          style={{ borderRadius: cardRadius(id, 'medium') * 0.36 }}
                        />
                      </PictureOption>
                    ))}
                  </div>
                </SettingRow>

                <SettingRow label="Edge" stacked>
                  <div className="grid grid-cols-4 gap-3">
                    {CARD_EDGES.map(({ id, label }) => (
                      <PictureOption
                        key={id}
                        label={label}
                        active={card.edge === id}
                        onClick={() => void setGlobal({ card_edge: id })}
                      >
                        <EdgeSample edge={id} accent={edgeAccent} />
                      </PictureOption>
                    ))}
                  </div>
                </SettingRow>
              </div>

              <Disclosure
                title="Arranging"
                hint="Lock, snap and peek at the desktop"
                rowIds={['row-widget-lock']}
              >
                <SettingRow
                  id="row-widget-lock"
                  label="Lock in place"
                  description="Widgets stop moving, and clicks go straight through to the desktop."
                >
                  <CleanToggle
                    checked={widgetsV2.lock_all}
                    label="Lock all widgets"
                    onChange={(lock_all) => void setGlobal({ lock_all })}
                  />
                </SettingRow>
                <SettingRow label="Snap together" description="Lines widgets up as you drag them.">
                  <CleanToggle
                    checked={widgetsV2.snap_to_grid}
                    label="Snap widgets together"
                    onChange={(snap_to_grid) => void setGlobal({ snap_to_grid })}
                  />
                </SettingRow>
                <SettingRow
                  label="Peek at the desktop"
                  description="Brings your widgets in front of open windows."
                >
                  <ActionButton size="sm" onClick={() => void togglePeek()}>
                    {widgetsV2.desktop_peek_active ? 'Stop peeking' : 'Peek'}
                  </ActionButton>
                </SettingRow>
              </Disclosure>

              <Disclosure title="Share and extras" hint="Share a layout, clock fonts and older widgets">
                <SettingRow
                  label="Share a layout"
                  description="Copy yours, or paste one from a friend."
                  stacked
                >
                  <textarea
                    rows={4}
                    value={layoutText}
                    onChange={(e) => setLayoutText(e.target.value)}
                    placeholder="Paste a layout here"
                    className="w-full rounded-[2px] border border-edge bg-paper p-3 font-mono text-caption text-ink focus:border-ink"
                  />
                  <div className="flex flex-wrap gap-2">
                    <ActionButton
                      size="sm"
                      onClick={async () => {
                        const bundle =
                          (await exportLayout()) ?? JSON.stringify(widgetsV2, null, 2);
                        setLayoutText(bundle);
                        await navigator.clipboard?.writeText(bundle);
                        showToast('Copied your layout');
                      }}
                    >
                      Copy mine
                    </ActionButton>
                    <ActionButton
                      size="sm"
                      disabled={!layoutText.trim()}
                      onClick={() => void importLayout(layoutText)}
                    >
                      Use this one
                    </ActionButton>
                  </div>
                </SettingRow>
                <SettingRow
                  label="Clock fonts"
                  description="Free fonts for some clock styles: Reggae One, Cormorant Garamond, Syne and Cinzel."
                >
                  <ActionButton size="sm" onClick={() => installClockFonts(showToast)}>
                    Download
                  </ActionButton>
                </SettingRow>
                <SettingRow
                  label="Older widgets"
                  description={`${installedCount} installed from the first version of Drop.`}
                >
                  <ActionButton size="sm" onClick={() => openClassic(true)}>
                    Open
                  </ActionButton>
                </SettingRow>
              </Disclosure>
            </>
          )}
        </div>
      </div>

      <SectionGroup title="Layouts">
        <div className="grid grid-cols-3 gap-x-5 gap-y-8 pt-6 lg:grid-cols-5">
          {WIDGET_LAYOUTS.map((l) => (
            <button
              key={l.id}
              type="button"
              onClick={() => void applyLayout(l.id)}
              className="group text-left text-body text-mute transition-colors hover:text-ink"
            >
              <span className="mb-2.5 block ring-ink ring-offset-[3px] ring-offset-paper group-hover:ring-2">
                <WidgetDesktop widgets={l.build(...THUMB)} desk={THUMB} ground={l.ground} />
              </span>
              {l.label}
            </button>
          ))}
        </div>
      </SectionGroup>

      <div id="row-widget-grid" className="scroll-mt-6">
        <SectionGroup
          title="Gallery"
          right={
            <div className="relative flex items-center">
              <Search className="pointer-events-none absolute left-3.5 h-4 w-4 text-mute" />
              <input
                type="text"
                value={query}
                onChange={(e) => setQuery(e.target.value)}
                placeholder="Search widgets"
                aria-label="Search widgets"
                className="h-10 w-56 rounded-full border border-edge bg-paper pr-4 pl-10 text-body text-ink focus:border-ink"
              />
            </div>
          }
        >
          <div className="pt-6">
            {allKinds && !text && (
              <div className="mb-6 -ml-4">
                <SegmentedPill
                  size="sm"
                  value={category}
                  onChange={setCategory}
                  options={CATEGORIES.map((c) => ({
                    value: c,
                    label: c === 'System & Dev' ? 'System' : c,
                  }))}
                />
              </div>
            )}
            {gallery.length === 0 && (
              <p className="py-8 text-body text-mute">No widget matches “{query}”.</p>
            )}
            <div className="grid grid-cols-2 gap-x-7 gap-y-10 lg:grid-cols-3">
              {gallery.map((item) => {
                const size = item.default_size;
                const [w, h] = size === 'custom' ? [280, 124] : WIDGET_DIMS[size];
                return (
                  <article key={item.kind}>
                    <div className="relative flex h-[190px] items-center justify-center overflow-hidden bg-wash">
                      <DesktopPicture className="absolute inset-0 h-full w-full scale-150" />
                      <WidgetCard
                        kind={item.kind}
                        size={size}
                        look={lookFor(item.default_material)}
                        shape={card.shape}
                        edge={card.edge}
                        settings={item.default_settings}
                        width={w}
                        height={h}
                        scale={GALLERY_SCALE[size]}
                        now={now}
                      />
                    </div>
                    <div className="mt-3 flex items-start justify-between gap-4">
                      <div className="min-w-0">
                        <h3 className="text-title font-medium">{item.name}</h3>
                        <p className="mt-0.5 text-body text-mute">{WIDGET_BLURBS[item.kind] ?? item.description}</p>
                      </div>
                      <ActionButton
                        size="sm"
                        className="shrink-0"
                        aria-label={`Add ${item.name}`}
                        onClick={() => void addWidget(item.kind)}
                      >
                        <Plus className="h-4 w-4" /> Add
                      </ActionButton>
                    </div>
                  </article>
                );
              })}
            </div>
            {!text && (
              <ActionButton
                size="sm"
                variant="ghost"
                className="mt-8 -ml-4"
                aria-expanded={allKinds}
                onClick={() => {
                  setAllKinds((v) => !v);
                  setCategory('All');
                }}
              >
                {allKinds ? 'Show fewer' : `Show all ${catalog.length} widgets`}
              </ActionButton>
            )}
          </div>
        </SectionGroup>
      </div>
    </div>
  );
};

const EdgeSample: React.FC<{ edge: string; accent: string }> = ({ edge, accent }) => (
  <span
    className="flex h-9 w-[62px] rounded-[9px] bg-[#3A3D44] p-[3px]"
    style={{
      border:
        edge === 'accent'
          ? `2px solid ${accent}`
          : edge === 'none'
            ? undefined
            : '1px solid rgb(255 255 255 / 0.7)',
    }}
  >
    {edge === 'double' && (
      <span className="flex-1 rounded-[5px] border border-white/70" />
    )}
  </span>
);

function installClockFonts(showToast: (message: string) => void) {
  if (!isTauriRuntime()) {
    showToast('Clock fonts install from the desktop app');
    return;
  }
  showToast('Downloading clock fonts…');
  void invoke<{ installed: string[]; skipped: string[]; failed: string[] }>('install_style_fonts')
    .then((res) =>
      showToast(
        res.failed.length
          ? `${res.failed.length} of the clock fonts could not be downloaded`
          : 'Clock fonts are ready',
      ),
    )
    .catch((e) => showToast(`Could not install the fonts: ${String(e)}`));
}
