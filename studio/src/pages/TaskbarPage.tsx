import React, { useState } from 'react';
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
  MiniTaskbar,
  TASKBAR_MOMENTS,
  TaskbarPreview,
  type TaskbarMoment,
} from '../components/TaskbarPreview';
import {
  DEFAULT_NATIVE_TB,
  FEATURED_LOOKS,
  TASKBAR_LOOKS,
  TASKBAR_LOOK_GROUPS,
  TASKBAR_SHAPES,
  barFill,
  currentLook,
  currentOutline,
  currentShape,
  lookPatch,
  outlineFill,
  outlinePatch,
  type OutlineId,
  type TaskbarLook,
} from '../lib/taskbarLooks';
import { useDropStore } from '../store/useDropStore';
import type { TbStateMode, TbStateRule, TranslucentTbConfig } from '../types/drop';

const OUTLINES: { id: OutlineId; label: string }[] = [
  { id: 'none', label: 'None' },
  { id: 'hairline', label: 'Hairline' },
  { id: 'ring', label: 'Color' },
  { id: 'duo', label: 'Two colors' },
];

const DEFAULT_OUTLINE_COLOR = '#7CC4FF';

/** See-through looks need something behind them to read as see-through. */
const SWATCH_GROUND = 'linear-gradient(120deg, #7d93ab, #c9b6a4 55%, #8a9a86)';

const LookSwatch: React.FC<{ look: TaskbarLook }> = ({ look }) => (
  <>
    <span className="absolute inset-0" style={{ background: SWATCH_GROUND }} />
    <span
      className="absolute inset-x-0 bottom-0 h-[26px]"
      style={barFill(look.rule, look.gradient_mode, look.gradient_hex)}
    />
    {look.rule.show_line && <span className="absolute inset-x-0 bottom-[26px] h-px bg-white/35" />}
    <span className="absolute bottom-[10px] flex gap-1">
      {[0, 1, 2].map((i) => (
        <span
          key={i}
          className={`h-1.5 w-1.5 rounded-[2px] ${look.light ? 'bg-black/70' : 'bg-white/90'}`}
        />
      ))}
    </span>
  </>
);

export const TaskbarPage: React.FC = () => {
  const ntb = useDropStore((s) => s.taskbarConfig.native_tb) ?? DEFAULT_NATIVE_TB;
  const contrastBoost = useDropStore((s) => s.nativeTbContrastBoost);
  const alignment = useDropStore((s) => s.taskbarAlignment);
  const autohide = useDropStore((s) => s.taskbarAutohide);
  const updateNativeTbConfig = useDropStore((s) => s.updateNativeTbConfig);
  const setTaskbarAlignment = useDropStore((s) => s.setTaskbarAlignment);
  const setTaskbarAutohide = useDropStore((s) => s.setTaskbarAutohide);
  const restoreNativeTaskbar = useDropStore((s) => s.restoreNativeTaskbar);
  const toggleStartMenu = useDropStore((s) => s.toggleStartMenu);

  const update = (patch: Partial<TranslucentTbConfig>) => void updateNativeTbConfig(patch);

  const look = currentLook(ntb);
  const shapeId = currentShape(ntb);
  const floating = Boolean(ntb.rounded_enabled);
  const outline = currentOutline(ntb);
  const outlineColor =
    outline === 'ring' || outline === 'duo'
      ? (ntb.pill_border_hex ?? DEFAULT_OUTLINE_COLOR)
      : DEFAULT_OUTLINE_COLOR;

  const [moment, setMoment] = useState<TaskbarMoment>('desktop');
  const [allLooks, setAllLooks] = useState(
    () => look !== undefined && !FEATURED_LOOKS.includes(look.id),
  );
  const [ignoredDraft, setIgnoredDraft] = useState((ntb.ignored_apps ?? []).join(', '));

  const rule: TbStateRule = ntb[moment];
  const patchRule = (patch: Partial<TbStateRule>) =>
    update({ [moment]: { ...rule, ...patch } } as Partial<TranslucentTbConfig>);

  const lookGrid = (looks: TaskbarLook[]) => (
    <div className="grid grid-cols-4 gap-x-3 gap-y-5">
      {looks.map((l) => (
        <PictureOption
          key={l.id}
          label={l.label}
          active={look?.id === l.id}
          background={SWATCH_GROUND}
          onClick={() => update(lookPatch(l, ntb))}
        >
          <LookSwatch look={l} />
        </PictureOption>
      ))}
    </div>
  );

  return (
    <div className="animate-page-enter mx-auto grid max-w-[1328px] grid-cols-[minmax(416px,1fr)_minmax(440px,1fr)] gap-x-14 pt-6 pb-16 xl:gap-x-[72px]">
      <div className="sticky top-6 self-start">
        <TaskbarPreview moment={moment} onMoment={setMoment} />
      </div>

      <div className="min-w-0">
        <header
          id="row-taskbar-translucent"
          className="mb-4 flex items-center justify-between gap-6"
        >
          <h1 className="font-display text-hero leading-[1.05] tracking-[-0.013em]">Taskbar</h1>
          <CleanToggle
            checked={ntb.enabled}
            onChange={(enabled) => update({ enabled })}
            label="Style the taskbar"
          />
        </header>

        <div className="mb-10 divide-y divide-line">
          <SettingRow
            id="row-taskbar-presets"
            label="Finish"
            description={
              look?.light
                ? 'Windows keeps the clock white in dark mode. Switch Windows to light mode so it reads well on this.'
                : undefined
            }
            stacked
          >
            {allLooks ? (
              <div className="space-y-7">
                {TASKBAR_LOOK_GROUPS.map((g) => (
                  <div key={g.title}>
                    <h3 className="mb-3 text-body text-mute">{g.title}</h3>
                    {lookGrid(g.looks)}
                  </div>
                ))}
              </div>
            ) : (
              lookGrid(TASKBAR_LOOKS.filter((l) => FEATURED_LOOKS.includes(l.id)))
            )}
            <ActionButton
              size="sm"
              variant="ghost"
              className="-ml-4"
              aria-expanded={allLooks}
              onClick={() => setAllLooks((v) => !v)}
            >
              {allLooks ? 'Show fewer' : `Show all ${TASKBAR_LOOKS.length} finishes`}
            </ActionButton>
          </SettingRow>

          <SettingRow id="row-taskbar-rounded" label="Shape" stacked>
            <div className="grid grid-cols-3 gap-x-3 gap-y-5">
              {TASKBAR_SHAPES.map((s) => (
                <PictureOption
                  key={s.id}
                  label={s.label}
                  active={ntb.enabled && shapeId === s.id}
                  onClick={() => update({ enabled: true, ...s.config })}
                >
                  <MiniTaskbar shape={s.config} />
                </PictureOption>
              ))}
            </div>
          </SettingRow>

          {floating && (
            <SettingRow id="row-taskbar-outline" label="Outline" stacked>
              <div className="grid grid-cols-4 gap-3">
                {OUTLINES.map(({ id, label }) => {
                  const patch = outlinePatch(id, outlineColor);
                  const fill = outlineFill({ ...ntb, sync_pack_tint: false, ...patch });
                  return (
                    <PictureOption
                      key={id}
                      label={label}
                      active={outline === id}
                      onClick={() => update(patch)}
                    >
                      <MiniTaskbar
                        shape={{ ...TASKBAR_SHAPES[3].config, corner_radius: ntb.corner_radius }}
                        outline={{ fill: fill ?? 'transparent', px: id === 'hairline' ? 1 : 1.5 }}
                      />
                    </PictureOption>
                  );
                })}
              </div>
              {(outline === 'ring' || outline === 'duo') && (
                <div className="pt-2">
                  <AccentPicker
                    value={outlineColor}
                    onChange={(hex) => update(outlinePatch(outline, hex))}
                  />
                </div>
              )}
            </SettingRow>
          )}

          <SettingRow label="Icons" description="Changes the Windows setting.">
            <SegmentedPill<'center' | 'left'>
              value={alignment}
              onChange={(align) => void setTaskbarAlignment(align)}
              options={[
                { value: 'center', label: 'Center' },
                { value: 'left', label: 'Left' },
              ]}
            />
          </SettingRow>

          <SettingRow
            label="Hide until needed"
            description="Slides away until you move the mouse to the edge."
          >
            <CleanToggle
              checked={autohide}
              onChange={(next) => void setTaskbarAutohide(next)}
              label="Hide until needed"
            />
          </SettingRow>
        </div>

        <div>
          {floating && (
            <Disclosure title="Fine-tune the shape" hint="Corners and spacing">
              <SettingRow label="Corners">
                <CleanSlider
                  value={ntb.corner_radius ?? 14}
                  min={4}
                  max={26}
                  onChange={(corner_radius) => update({ corner_radius })}
                  formatValue={(v) => `${v} px`}
                  ariaLabel="Taskbar corners"
                />
              </SettingRow>
              <SettingRow label={ntb.rounded_mode === 'full' ? 'Side gap' : 'Room around icons'}>
                <CleanSlider
                  value={ntb.margin_x ?? 10}
                  min={0}
                  max={28}
                  onChange={(margin_x) => update({ margin_x })}
                  formatValue={(v) => `${v} px`}
                  ariaLabel="Taskbar side spacing"
                />
              </SettingRow>
              <SettingRow label="Gap above">
                <CleanSlider
                  value={ntb.margin_top ?? 2}
                  min={0}
                  max={10}
                  onChange={(margin_top) => update({ margin_top })}
                  formatValue={(v) => `${v} px`}
                  ariaLabel="Gap above the taskbar"
                />
              </SettingRow>
              <SettingRow label="Gap below">
                <CleanSlider
                  value={ntb.margin_bottom ?? 4}
                  min={0}
                  max={14}
                  onChange={(margin_bottom) => update({ margin_bottom })}
                  formatValue={(v) => `${v} px`}
                  ariaLabel="Gap below the taskbar"
                />
              </SettingRow>
              <SettingRow
                label="Keep this shape over maximized windows"
                description="Otherwise it goes back to edge to edge."
              >
                <CleanToggle
                  checked={ntb.round_on_maximized ?? true}
                  onChange={(round_on_maximized) => update({ round_on_maximized })}
                  label="Keep this shape over maximized windows"
                />
              </SettingRow>
            </Disclosure>
          )}

          <Disclosure
            title="Color and readability"
            hint="Wallpaper tint and contrast"
            rowIds={['row-taskbar-enhancements']}
          >
            <SettingRow
              label="Match the wallpaper"
              description="Mixes in the accent color of your current wallpaper."
            >
              <CleanToggle
                checked={ntb.sync_pack_tint ?? false}
                onChange={(sync_pack_tint) => update({ sync_pack_tint })}
                label="Match the wallpaper"
              />
            </SettingRow>
            <SettingRow
              id="row-taskbar-enhancements"
              label="Keep icons readable"
              description={
                contrastBoost
                  ? 'Darkening the taskbar right now, because what is behind it is bright.'
                  : 'Darkens the taskbar a little when what is behind it is bright.'
              }
            >
              <CleanToggle
                checked={ntb.auto_contrast ?? true}
                onChange={(auto_contrast) => update({ auto_contrast })}
                label="Keep icons readable"
              />
            </SettingRow>
          </Disclosure>

          <Disclosure
            title="Different looks for different moments"
            hint="Change it over windows, in Start or on battery"
            rowIds={['row-taskbar-rules', 'row-taskbar-ignored']}
          >
            <SettingRow
              id="row-taskbar-rules"
              label="When"
              description="The preview follows the moment you pick."
              stacked
            >
              <SegmentedPill<TaskbarMoment>
                size="sm"
                value={moment}
                onChange={setMoment}
                options={TASKBAR_MOMENTS}
              />
            </SettingRow>

            {moment !== 'desktop' && (
              <SettingRow
                label="Use its own look"
                description="When off, it stays the way it looks on the desktop."
              >
                <CleanToggle
                  checked={rule.enabled}
                  onChange={(enabled) => patchRule({ enabled })}
                  label="Use its own look"
                />
              </SettingRow>
            )}

            {(moment === 'desktop' || rule.enabled) && (
              <>
                <SettingRow label="Material">
                  <SegmentedPill<TbStateMode>
                    size="sm"
                    value={rule.mode}
                    onChange={(mode) => patchRule({ mode })}
                    options={[
                      { value: 'normal', label: 'Windows' },
                      { value: 'clear', label: 'Clear' },
                      { value: 'blur', label: 'Frost' },
                      { value: 'acrylic', label: 'Acrylic' },
                      { value: 'opaque', label: 'Solid' },
                    ]}
                  />
                </SettingRow>
                {rule.mode !== 'normal' && rule.mode !== 'clear' && (
                  <>
                    <SettingRow label="Tint">
                      <label className="relative flex h-9 cursor-pointer items-center gap-2.5 rounded-full border border-edge pr-4 pl-2 text-body focus-within:outline-2 focus-within:outline-ink">
                        <span
                          className="h-5 w-5 rounded-full ring-1 ring-ink/20 ring-inset"
                          style={{ background: rule.color_hex }}
                        />
                        {rule.color_hex.toUpperCase()}
                        <input
                          type="color"
                          aria-label="Taskbar tint"
                          value={rule.color_hex.toLowerCase()}
                          onChange={(e) => patchRule({ color_hex: e.target.value.toUpperCase() })}
                          className="absolute inset-0 cursor-pointer opacity-0"
                        />
                      </label>
                    </SettingRow>
                    <SettingRow label="Strength">
                      <CleanSlider
                        value={rule.alpha}
                        min={rule.mode === 'opaque' ? 180 : 0}
                        max={255}
                        step={5}
                        onChange={(alpha) => patchRule({ alpha })}
                        formatValue={(v) => `${Math.round((v / 255) * 100)}%`}
                        ariaLabel="Tint strength"
                      />
                    </SettingRow>
                  </>
                )}
                {!floating && (
                  <SettingRow label="Line along the top">
                    <CleanToggle
                      checked={rule.show_line}
                      onChange={(show_line) => patchRule({ show_line })}
                      label="Line along the top"
                    />
                  </SettingRow>
                )}
              </>
            )}

            <SettingRow
              id="row-taskbar-ignored"
              label="Ignore these apps"
              description="Their windows never change the taskbar. Separate names with commas."
              stacked
            >
              <div className="flex flex-wrap items-center gap-2">
                <input
                  type="text"
                  value={ignoredDraft}
                  onChange={(e) => setIgnoredDraft(e.target.value)}
                  placeholder="discord.exe, spotify.exe"
                  className="h-10 min-w-[220px] flex-1 rounded-full border border-edge bg-paper px-3.5 font-mono text-body text-ink focus:border-ink"
                />
                <ActionButton
                  size="sm"
                  onClick={() =>
                    update({
                      ignored_apps: ignoredDraft
                        .split(',')
                        .map((s) => s.trim())
                        .filter(Boolean),
                    })
                  }
                >
                  Save
                </ActionButton>
              </div>
            </SettingRow>
          </Disclosure>

          <Disclosure
            title="Launcher and reset"
            hint="Open the Drop launcher, or put everything back"
            rowIds={['row-start-launcher']}
          >
            <SettingRow
              id="row-start-launcher"
              label="Drop launcher"
              description="Find apps and settings, or do quick sums. Opens with Ctrl+Alt+Space."
            >
              <ActionButton size="sm" onClick={() => void toggleStartMenu()}>
                Open
              </ActionButton>
            </SettingRow>
            <SettingRow
              label="Original Windows taskbar"
              description="Works from anywhere with Ctrl+Alt+Shift+T. It also comes back when Drop closes."
            >
              <ActionButton size="sm" onClick={() => void restoreNativeTaskbar()}>
                Put it back
              </ActionButton>
            </SettingRow>
          </Disclosure>
        </div>
      </div>
    </div>
  );
};
