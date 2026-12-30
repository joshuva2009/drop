import React from 'react';
import { WidgetsPreviewStage } from '../components/LivePreviewStage';
import {
  ActionButton,
  PageHeader,
  SectionGroup,
  SegmentedPill,
  SettingRow,
} from '../components/SettingRow';
import { PLAY_PALETTES } from '../data/mockCatalog';
import { useDropStore } from '../store/useDropStore';
import type { FontFamilyOption, MonoSurface, PlayShape } from '../types/drop';

export const AppearanceSection: React.FC = () => {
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
    <div className="animate-page-enter mx-auto max-w-[1120px] pt-6 pb-16">
      <PageHeader
        title="Appearance"
        subtitle="How your widgets and their text look on the desktop."
      />

      <WidgetsPreviewStage />

      <SectionGroup
        title="Font"
        right={
          <ActionButton size="sm" onClick={() => void openFontsFolder()}>
            Open fonts folder
          </ActionButton>
        }
      >
        <SettingRow
          id="row-typography"
          label="Island and widget font"
          description={`Using ${activeFontName}.${sfProInstalled ? '' : ' To use SF Pro, put its files in the fonts folder.'}`}
        >
          <SegmentedPill<FontFamilyOption>
            size="sm"
            value={fontFamily}
            onChange={(v) => void setFontFamily(v)}
            options={[
              { value: 'apple_auto', label: 'Automatic' },
              { value: 'sf_pro', label: 'SF Pro' },
              { value: 'geist', label: 'Geist' },
              { value: 'segoe_variable', label: 'Segoe' },
            ]}
          />
        </SettingRow>
      </SectionGroup>

      <SectionGroup
        title="Widget style"
        right={
          <ActionButton
            size="sm"
            variant="primary"
            onClick={() => void applyStudioToDesktop()}
          >
            Apply to desktop
          </ActionButton>
        }
      >
        <SettingRow
          id="row-widget-skin"
          label="Style"
          description="Mono is quiet and thin. Play is bold and colorful."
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
            label="Background"
            description="Used behind every Mono widget."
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
              label="Shape"
              description="The outline of Play widgets."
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
            <SettingRow label="Colors" stacked>
              <div className="flex flex-wrap gap-1.5">
                {PLAY_PALETTES.map((pal) => {
                  const active = pal.id === playPaletteId;
                  return (
                    <button
                      key={pal.id}
                      type="button"
                      onClick={() => setPlayPaletteId(pal.id)}
                      className={`inline-flex items-center gap-2 rounded-full border h-9 px-3.5 text-body transition ${
                        active
                          ? 'border-ink bg-ink font-medium text-paper'
                          : 'border-line bg-paper text-mute hover:text-ink'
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
