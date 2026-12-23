import React, { useEffect, useMemo, useState } from 'react';
import {
  Cloud,
  Download,
  Eye,
  EyeOff,
  Lock,
  Plus,
  Search,
  Sparkles,
  Trash2,
  Unlock,
  Upload,
} from 'lucide-react';
import { WIDGET_PRESETS } from '../lib/widgetsApi';
import { invoke } from '@tauri-apps/api/core';
import { isTauriRuntime } from '../lib/tauriBridge';
import { useDropStore } from '../store/useDropStore';
import type { WidgetV2Material } from '../types/drop';
import {
  ActionButton,
  CleanToggle,
  PageHeader,
  SectionGroup,
  SegmentedPill,
  SettingRow,
} from '../components/SettingRow';
import { WidgetInspector } from '../components/WidgetInspector';
import { WidgetThumbnail } from '../components/WidgetThumbnails';

const CURATED_WIDGET_KINDS = new Set([
  'clock-aesthetic',
  'visualizer-edge',
  'media-badge',
  'batteries-ring',
  'calendar-month',
  'clock-world',
  'weather-current',
  'media-vinyl',
  'system-telemetry',
]);

const CATEGORIES = ['All', 'Clocks', 'Media', 'Weather', 'Productivity', 'System & Dev'];

const GLOBAL_MATERIALS: { value: WidgetV2Material; label: string }[] = [
  { value: 'liquid_glass', label: 'Liquid Glass' },
  { value: 'clear_glass', label: 'Clear Glass' },
  { value: 'textured_glass', label: 'Textured' },
  { value: 'obsidian', label: 'Obsidian' },
  { value: 'frameless', label: 'Frameless' },
];

export const WidgetsSection: React.FC = () => {
  const widgetsCatalog = useDropStore((s) => s.widgetsCatalog);
  const widgetsV2 = useDropStore((s) => s.widgetsV2);
  const selectedWidgetInstanceId = useDropStore((s) => s.selectedWidgetInstanceId);
  const setSelectedWidgetInstanceId = useDropStore((s) => s.setSelectedWidgetInstanceId);
  const refreshWidgetsV2 = useDropStore((s) => s.refreshWidgetsV2);
  const addWidgetV2 = useDropStore((s) => s.addWidgetV2);
  const updateWidgetV2 = useDropStore((s) => s.updateWidgetV2);
  const removeWidgetV2 = useDropStore((s) => s.removeWidgetV2);
  const setWidgetsGlobalV2 = useDropStore((s) => s.setWidgetsGlobalV2);
  const applyWidgetPresetV2 = useDropStore((s) => s.applyWidgetPresetV2);
  const exportWidgetLayoutV2 = useDropStore((s) => s.exportWidgetLayoutV2);
  const importWidgetLayoutV2 = useDropStore((s) => s.importWidgetLayoutV2);
  const toggleWidgetPeekV2 = useDropStore((s) => s.toggleWidgetPeekV2);
  const setCloudStoreOpen = useDropStore((s) => s.setCloudStoreOpen);
  const installedWidgets = useDropStore((s) => s.installedWidgets);
  const widgetUpdates = useDropStore((s) => s.widgetUpdates);
  const sidebarQuery = useDropStore((s) => s.sidebarQuery);
  const showToast = useDropStore((s) => s.showToast);

  const [category, setCategory] = useState('All');
  const [gallerySearch, setGallerySearch] = useState('');
  const [layoutModalOpen, setLayoutModalOpen] = useState(false);
  const [layoutJsonText, setLayoutJsonText] = useState('');
  const [showGuide, setShowGuide] = useState(() => {
    try {
      return localStorage.getItem('drop_widgets_guide_hidden') !== '1';
    } catch {
      return true;
    }
  });

  useEffect(() => {
    void refreshWidgetsV2();
  }, [refreshWidgetsV2]);

  const effectiveSearch = (gallerySearch || sidebarQuery).trim().toLowerCase();

  const filteredCatalog = useMemo(() => {
    return widgetsCatalog.filter((w) => {
      if (!CURATED_WIDGET_KINDS.has(w.kind)) {
        return false;
      }
      if (category !== 'All' && w.category !== category) {
        return false;
      }
      if (!effectiveSearch) return true;
      return (
        w.name.toLowerCase().includes(effectiveSearch) ||
        w.kind.toLowerCase().includes(effectiveSearch) ||
        w.description.toLowerCase().includes(effectiveSearch) ||
        w.category.toLowerCase().includes(effectiveSearch)
      );
    });
  }, [widgetsCatalog, category, effectiveSearch]);

  const selectedInstance = useMemo(
    () =>
      widgetsV2.instances.find((i) => i.instance_id === selectedWidgetInstanceId) ??
      widgetsV2.instances[0] ??
      null,
    [widgetsV2.instances, selectedWidgetInstanceId],
  );

  const selectedCatalogItem = useMemo(
    () =>
      selectedInstance
        ? widgetsCatalog.find((c) => c.kind === selectedInstance.kind)
        : undefined,
    [selectedInstance, widgetsCatalog],
  );

  const handleOpenExport = async () => {
    const bundle = await exportWidgetLayoutV2();
    setLayoutJsonText(bundle ?? JSON.stringify(widgetsV2, null, 2));
    setLayoutModalOpen((prev) => !prev);
  };

  return (
    <div>
      <PageHeader
        title="Desktop Widgets"
        subtitle={`${CURATED_WIDGET_KINDS.size} curated native Direct2D widgets · Snap Canvas · 0% CPU when covered`}
        right={
          <div className="flex flex-wrap items-center gap-2">
            <ActionButton
              size="sm"
              variant={widgetsV2.desktop_peek_active ? 'primary' : 'secondary'}
              onClick={() => void toggleWidgetPeekV2()}
            >
              <Sparkles className="h-3.5 w-3.5" />
              {widgetsV2.desktop_peek_active ? 'Exit Peek' : 'Peek (Ctrl+Alt+W)'}
            </ActionButton>
            <ActionButton size="sm" onClick={() => void handleOpenExport()}>
              <Download className="h-3.5 w-3.5" /> Layout JSON
            </ActionButton>
            <ActionButton size="sm" onClick={() => setCloudStoreOpen(true)}>
              <Cloud className="h-3.5 w-3.5" />
              Classic Packs ({installedWidgets.length})
              {widgetUpdates.length > 0 ? ` · ${widgetUpdates.length}` : ''}
            </ActionButton>
          </div>
        }
      />

      {layoutModalOpen && (
        <div className="mb-6 rounded-2xl border border-white/10 bg-[#111115] p-4">
          <div className="mb-2 flex items-center justify-between">
            <span className="text-[12px] font-semibold text-[#F4F4F5]">
              Export / Import Complete Widget Canvas JSON
            </span>
            <div className="flex items-center gap-2">
              <ActionButton
                size="sm"
                onClick={async () => {
                  await navigator.clipboard?.writeText(layoutJsonText);
                  showToast('Copied widget layout JSON');
                }}
              >
                Copy JSON
              </ActionButton>
              <ActionButton
                size="sm"
                variant="primary"
                onClick={() => void importWidgetLayoutV2(layoutJsonText)}
              >
                <Upload className="h-3.5 w-3.5" /> Import & Apply
              </ActionButton>
            </div>
          </div>
          <textarea
            rows={5}
            value={layoutJsonText}
            onChange={(e) => setLayoutJsonText(e.target.value)}
            className="w-full rounded-xl border border-white/10 bg-[#09090B] p-3 font-mono text-[11.5px] text-[#E4E4E7] focus:border-white/25 focus:outline-none"
          />
        </div>
      )}

      {/* Friendly Quick-Start Guide */}
      {showGuide && (
        <div className="mb-5 flex flex-wrap items-center justify-between gap-3 rounded-2xl border border-white/[0.08] bg-[#111115] px-4 py-3 text-[12px] text-[#A1A1AA]">
          <div className="flex flex-wrap items-center gap-x-4 gap-y-1">
            <span><strong className="text-[#F4F4F5]">1.</strong> Pick a preset or click <strong className="text-[#F4F4F5]">+ Add</strong> below</span>
            <span><strong className="text-[#F4F4F5]">2.</strong> Drag or scroll any widget directly on your desktop</span>
            <span><strong className="text-[#F4F4F5]">3.</strong> Adjust X/Y, size, ink &amp; glow in the Inspector</span>
          </div>
          <button
            type="button"
            onClick={() => {
              setShowGuide(false);
              try {
                localStorage.setItem('drop_widgets_guide_hidden', '1');
              } catch {
                // ignore storage failure
              }
            }}
            className="rounded-full border border-white/10 px-2.5 py-0.5 text-[11px] text-[#A1A1AA] hover:border-white/25 hover:text-white"
          >
            Got it
          </button>
        </div>
      )}

      {/* Top Control Ribbon */}
      <SectionGroup title="Canvas & Behavior">
        <SettingRow
          id="row-widget-lock"
          label="Master Controls"
          description="Right-click any desktop widget for quick size, material, lock, or removal."
        >
          <div className="flex items-center gap-2 text-[12px] text-[#A1A1AA]">
            <span>Enabled</span>
            <CleanToggle
              checked={widgetsV2.enabled}
              label="Enable all widgets"
              onChange={(v) => void setWidgetsGlobalV2({ enabled: v })}
            />
          </div>
          <div className="flex items-center gap-2 text-[12px] text-[#A1A1AA]">
            <span>Lock All</span>
            <CleanToggle
              checked={widgetsV2.lock_all}
              label="Lock all widgets"
              onChange={(v) => void setWidgetsGlobalV2({ lock_all: v })}
            />
          </div>
          <div className="flex items-center gap-2 text-[12px] text-[#A1A1AA]">
            <span>Magnetic Snap</span>
            <CleanToggle
              checked={widgetsV2.snap_to_grid}
              label="Magnetic Snap Canvas"
              onChange={(v) => void setWidgetsGlobalV2({ snap_to_grid: v })}
            />
          </div>
        </SettingRow>

        <SettingRow
          label="Global Surface Material"
          description="Sync surface automatically with your Dynamic Island or pick a unified desktop look."
        >
          <div className="flex items-center gap-2 text-[12px] text-[#A1A1AA]">
            <span>Sync w/ Island</span>
            <CleanToggle
              checked={widgetsV2.sync_material_with_island}
              onChange={(v) => void setWidgetsGlobalV2({ sync_material_with_island: v })}
            />
          </div>
          {!widgetsV2.sync_material_with_island && (
            <SegmentedPill
              size="sm"
              value={widgetsV2.global_material}
              options={GLOBAL_MATERIALS}
              onChange={(m) => void setWidgetsGlobalV2({ global_material: m })}
            />
          )}
        </SettingRow>

        <SettingRow
          label="One-Click Setup Presets"
          description="Responsively arranges widgets on your monitor with 56px top Dynamic Island clearance."
          stacked
        >
          <div className="flex flex-wrap gap-2">
            {WIDGET_PRESETS.map((preset) => (
              <button
                key={preset.id}
                type="button"
                title={preset.description}
                onClick={() => void applyWidgetPresetV2(preset.id)}
                className={`rounded-full border px-3.5 py-1.5 text-[12px] font-medium transition ${
                  preset.id === 'clean_slate'
                    ? 'border-red-500/25 bg-red-500/[0.08] text-red-300 hover:bg-red-500/[0.15]'
                    : 'border-white/10 bg-[#16161A] text-[#F4F4F5] hover:border-white/25 hover:bg-white/[0.09]'
                }`}
              >
                {preset.label}
              </button>
            ))}
          </div>
        </SettingRow>

        <SettingRow
          label="Style Fonts Pack (Free / Open Source)"
          description="Downloads SIL OFL 1.1 display fonts (Reggae One, Cormorant Garamond, Syne, Cinzel) into %LOCALAPPDATA%\\Drop\\fonts\\ and reloads live."
        >
          <ActionButton
            size="sm"
            onClick={() => {
              if (!isTauriRuntime()) {
                useDropStore.getState().showToast('Open Drop Studio desktop app to install Style Fonts');
                return;
              }
              useDropStore.getState().showToast('Downloading SIL OFL Style Fonts…');
              void invoke<{ installed: string[]; skipped: string[]; failed: string[] }>(
                'install_style_fonts',
              )
                .then((res) => {
                  useDropStore
                    .getState()
                    .showToast(
                      `Fonts ready (${res.installed.length} installed, ${res.skipped.length} cached${res.failed.length ? `, ${res.failed.length} failed` : ''})`,
                    );
                })
                .catch((e) => {
                  useDropStore.getState().showToast(`Font install failed: ${String(e)}`);
                });
            }}
          >
            Install Style Fonts
          </ActionButton>
        </SettingRow>
      </SectionGroup>

      {/* Active Mounted Desktop Widgets Strip */}
      <SectionGroup
        title={`Active On Desktop (${widgetsV2.instances.length})`}
        right={
          widgetsV2.instances.length > 0 ? (
            <div className="flex items-center gap-2">
              <button
                type="button"
                onClick={() => {
                  const anyHidden = widgetsV2.instances.some((i) => !i.visible);
                  widgetsV2.instances.forEach((i) => {
                    if (i.visible !== anyHidden) {
                      void updateWidgetV2(i.instance_id, { visible: anyHidden });
                    }
                  });
                }}
                className="rounded-full border border-white/10 bg-[#16161A] px-2.5 py-0.5 text-[10.5px] font-medium text-[#D4D4D8] hover:border-white/25 hover:text-white"
              >
                {widgetsV2.instances.some((i) => !i.visible) ? 'Show All' : 'Hide All'}
              </button>
              <span className="hidden font-mono text-[10.5px] text-[#686870] sm:inline">
                Click to customize
              </span>
            </div>
          ) : undefined
        }
      >
        <div className="py-3.5">
          {widgetsV2.instances.length === 0 ? (
            <div className="rounded-xl border border-dashed border-white/10 px-4 py-5 text-center text-[12.5px] text-[#8E8E96]">
              No active widgets mounted yet. Click <span className="text-white">+ Add</span> in the gallery below or apply a Preset above.
            </div>
          ) : (
            <div className="flex flex-wrap gap-2">
              {widgetsV2.instances.map((inst) => {
                const selected = selectedInstance?.instance_id === inst.instance_id;
                const cat = widgetsCatalog.find((c) => c.kind === inst.kind);
                return (
                  <div
                    key={inst.instance_id}
                    onClick={() => setSelectedWidgetInstanceId(inst.instance_id)}
                    className={`group flex cursor-pointer items-center gap-2.5 rounded-xl border px-3 py-2 transition ${
                      selected
                        ? 'border-white/35 bg-[#1B1B21]'
                        : 'border-white/[0.08] bg-[#121216] hover:border-white/20'
                    }`}
                  >
                    <div>
                      <div className="flex items-center gap-1.5 text-[12.5px] font-medium text-[#F4F4F5]">
                        <span>{cat?.name ?? inst.kind}</span>
                        <span className="rounded bg-white/[0.07] px-1.5 py-0.2 font-mono text-[9.5px] uppercase text-[#A1A1AA]">
                          {inst.size}
                        </span>
                        {inst.occluded && (
                          <span className="rounded bg-amber-500/15 px-1.5 py-0.2 font-mono text-[9px] uppercase text-amber-300">
                            Paused
                          </span>
                        )}
                      </div>
                      <div className="mt-0.5 font-mono text-[10px] text-[#686870]">
                        ({inst.x}, {inst.y}) · {inst.width}×{inst.height}
                      </div>
                    </div>

                    <div className="flex items-center gap-1 pl-1" onClick={(e) => e.stopPropagation()}>
                      <button
                        type="button"
                        title={inst.visible ? 'Hide widget' : 'Show widget'}
                        onClick={() =>
                          void updateWidgetV2(inst.instance_id, { visible: !inst.visible })
                        }
                        className="rounded-md p-1 text-[#8E8E96] hover:bg-white/10 hover:text-white"
                      >
                        {inst.visible ? <Eye className="h-3.5 w-3.5" /> : <EyeOff className="h-3.5 w-3.5" />}
                      </button>
                      <button
                        type="button"
                        title={inst.locked ? 'Unlock position' : 'Lock position'}
                        onClick={() =>
                          void updateWidgetV2(inst.instance_id, { locked: !inst.locked })
                        }
                        className="rounded-md p-1 text-[#8E8E96] hover:bg-white/10 hover:text-white"
                      >
                        {inst.locked ? <Lock className="h-3.5 w-3.5" /> : <Unlock className="h-3.5 w-3.5" />}
                      </button>
                      <button
                        type="button"
                        title="Remove widget"
                        onClick={() => void removeWidgetV2(inst.instance_id)}
                        className="rounded-md p-1 text-[#8E8E96] hover:bg-red-500/20 hover:text-red-300"
                      >
                        <Trash2 className="h-3.5 w-3.5" />
                      </button>
                    </div>
                  </div>
                );
              })}
            </div>
          )}
        </div>
      </SectionGroup>

      {/* Per-Widget Inspector */}
      {selectedInstance && (
        <WidgetInspector
          key={selectedInstance.instance_id}
          instance={selectedInstance}
          catalogItem={selectedCatalogItem}
        />
      )}

      {/* 24-Widget Categorized Searchable Gallery */}
      <SectionGroup
        title={`Widget Gallery (${filteredCatalog.length})`}
        right={
          <div className="relative flex items-center">
            <Search className="pointer-events-none absolute left-2.5 h-3.5 w-3.5 text-[#686870]" />
            <input
              type="text"
              value={gallerySearch}
              onChange={(e) => setGallerySearch(e.target.value)}
              placeholder="Search widgets..."
              className="w-48 rounded-full border border-white/10 bg-[#141418] py-1 pr-3 pl-8 text-[12px] text-[#F4F4F5] placeholder-[#686870] focus:border-white/25 focus:outline-none"
            />
          </div>
        }
      >
        <div className="py-3.5">
          <div className="mb-4 flex flex-wrap gap-1.5">
            {CATEGORIES.map((cat) => {
              const active = category === cat;
              return (
                <button
                  key={cat}
                  type="button"
                  onClick={() => setCategory(cat)}
                  className={`rounded-full px-3 py-1 text-[11.5px] font-medium transition ${
                    active
                      ? 'bg-white font-semibold text-[#09090B]'
                      : 'border border-white/[0.08] bg-[#141418] text-[#8E8E96] hover:text-white'
                  }`}
                >
                  {cat}
                </button>
              );
            })}
          </div>

          <div className="grid grid-cols-1 gap-3.5 sm:grid-cols-2 lg:grid-cols-3">
            {filteredCatalog.map((item) => (
              <div
                key={item.kind}
                className="flex flex-col justify-between rounded-2xl border border-white/[0.08] bg-[#111115] p-3.5 transition hover:border-white/20"
              >
                <div>
                  <WidgetThumbnail kind={item.kind} />
                  <div className="mt-3 flex items-start justify-between gap-2">
                    <div>
                      <div className="text-[13.5px] font-semibold text-[#F4F4F5]">{item.name}</div>
                      <div className="text-[10.5px] font-medium uppercase tracking-[0.06em] text-[#686870]">
                        {item.category}
                      </div>
                    </div>
                    <ActionButton
                      size="sm"
                      variant="primary"
                      onClick={() => {
                        void addWidgetV2(item.kind);
                        showToast(`Added ${item.name} — adjust position & style in Inspector above`);
                      }}
                    >
                      <Plus className="h-3.5 w-3.5" /> Add
                    </ActionButton>
                  </div>
                  <p className="mt-1.5 text-[12px] leading-relaxed text-[#8E8E96]">
                    {item.description}
                  </p>
                </div>

                <div className="mt-3 flex flex-wrap gap-1">
                  {item.supported_sizes.map((sz) => (
                    <button
                      key={sz}
                      type="button"
                      title={`Add ${item.name} (${sz})`}
                      onClick={() => void addWidgetV2(item.kind, { size: sz })}
                      className="rounded-md border border-white/[0.08] bg-white/[0.03] px-1.5 py-0.5 font-mono text-[9.5px] uppercase text-[#A1A1AA] hover:border-white/25 hover:text-white"
                    >
                      {sz}
                    </button>
                  ))}
                </div>
              </div>
            ))}
          </div>
        </div>
      </SectionGroup>
    </div>
  );
};
