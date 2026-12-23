import React from 'react';

export const WidgetThumbnail: React.FC<{ kind: string }> = ({ kind }) => {
  switch (kind) {
    case 'clock-depth':
      return (
        <div className="relative flex h-24 w-full flex-col items-center justify-center overflow-hidden rounded-xl border border-white/[0.08] bg-gradient-to-b from-[#16181E] to-[#0B0B0E]">
          <span className="font-mono text-[8.5px] uppercase tracking-[0.14em] text-[#8E8E96]">
            TUE · DEC 22
          </span>
          <span className="text-[30px] font-bold leading-none tracking-[-0.04em] text-white tabular-nums">
            9:41
          </span>
        </div>
      );

    case 'clock-flip':
      return (
        <div className="flex h-24 w-full items-center justify-center gap-2 rounded-xl border border-white/[0.08] bg-[#0B0B0E] px-4">
          {['09', '41'].map((n) => (
            <div
              key={n}
              className="relative flex h-14 w-14 items-center justify-center rounded-lg border border-white/10 bg-[#18181D] text-[22px] font-bold text-[#F4F4F5] tabular-nums"
            >
              {n}
              <div className="absolute inset-x-1 top-1/2 h-[1.5px] bg-black/80" />
            </div>
          ))}
        </div>
      );

    case 'clock-analog':
      return (
        <div className="flex h-24 w-full items-center justify-center rounded-xl border border-white/[0.08] bg-[#0B0B0E]">
          <svg viewBox="0 0 64 64" className="h-16 w-16">
            <circle cx="32" cy="32" r="27" fill="#141418" stroke="rgba(255,255,255,0.22)" strokeWidth="1.5" />
            <line x1="32" y1="32" x2="22" y2="22" stroke="#F4F4F5" strokeWidth="2.4" strokeLinecap="round" />
            <line x1="32" y1="32" x2="45" y2="19" stroke="#F4F4F5" strokeWidth="1.8" strokeLinecap="round" />
            <line x1="32" y1="36" x2="44" y2="45" stroke="#FF9F0A" strokeWidth="1.2" strokeLinecap="round" />
            <circle cx="32" cy="32" r="2.2" fill="#FF9F0A" />
          </svg>
        </div>
      );

    case 'clock-world':
      return (
        <div className="grid h-24 w-full grid-cols-3 gap-1.5 rounded-xl border border-white/[0.08] bg-[#0E0E12] p-3">
          {[
            ['MAA', '19:41', true],
            ['LON', '14:11', true],
            ['TYO', '23:11', false],
          ].map(([c, t, day]) => (
            <div key={String(c)} className="flex flex-col items-center justify-center rounded-lg bg-white/[0.03] px-1">
              <div className={`mb-1 h-3.5 w-3.5 rounded-full border ${day ? 'border-white/40 bg-white/90' : 'border-white/20 bg-[#18181D]'}`} />
              <span className="text-[8px] font-semibold tracking-wider text-[#8E8E96]">{c}</span>
              <span className="text-[10.5px] font-bold text-[#F4F4F5] tabular-nums">{t}</span>
            </div>
          ))}
        </div>
      );

    case 'calendar-month':
      return (
        <div className="flex h-24 w-full flex-col justify-between rounded-xl border border-white/[0.08] bg-[#0E0E12] p-2.5">
          <div className="flex items-center justify-between">
            <span className="text-[9px] font-bold tracking-wider text-white">DEC 2026</span>
            <span className="text-[8px] text-[#8E8E96]">TUE</span>
          </div>
          <div className="grid grid-cols-7 gap-0.5 text-center font-mono text-[8px] text-[#A1A1AA]">
            {[14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27].map((d) => (
              <span
                key={d}
                className={`rounded py-0.5 ${d === 22 ? 'bg-white font-bold text-[#09090B]' : ''}`}
              >
                {d}
              </span>
            ))}
          </div>
        </div>
      );

    case 'progress-time':
      return (
        <div className="flex h-24 w-full flex-col justify-center gap-2 rounded-xl border border-white/[0.08] bg-[#0E0E12] px-4">
          {[
            ['Year', '97%', '#FFFFFF'],
            ['Month', '71%', '#E4E4E7'],
            ['Day', '79%', '#A1A1AA'],
          ].map(([lbl, w, c]) => (
            <div key={String(lbl)}>
              <div className="mb-0.5 flex justify-between text-[8.5px] font-medium text-[#A1A1AA]">
                <span>{lbl}</span>
                <span className="font-mono">{w}</span>
              </div>
              <div className="h-1.5 w-full overflow-hidden rounded-full bg-white/10">
                <div className="h-full rounded-full" style={{ width: String(w), backgroundColor: String(c) }} />
              </div>
            </div>
          ))}
        </div>
      );

    case 'pomodoro-focus':
      return (
        <div className="flex h-24 w-full items-center justify-center gap-3 rounded-xl border border-white/[0.08] bg-[#0E0E12] px-4">
          <div className="relative flex h-12 w-12 items-center justify-center rounded-full border-[3.5px] border-white/15 border-t-white border-r-white">
            <span className="font-mono text-[10px] font-bold text-white">24:32</span>
          </div>
          <div>
            <div className="text-[8.5px] font-bold uppercase tracking-wider text-emerald-400">FOCUS</div>
            <div className="text-[11px] font-semibold text-white">Deep Work</div>
            <div className="mt-1 inline-block rounded-full bg-white px-2.5 py-0.5 text-[8.5px] font-bold text-[#09090B]">
              Pause
            </div>
          </div>
        </div>
      );

    case 'countdown-event':
      return (
        <div className="flex h-24 w-full flex-col justify-between rounded-xl border border-white/[0.08] bg-[#0E0E12] p-3">
          <span className="text-[8.5px] font-bold uppercase tracking-[0.12em] text-[#8E8E96]">LAUNCH DAY</span>
          <span className="text-[26px] font-bold leading-none tracking-tight text-white tabular-nums">D-10</span>
          <div className="h-1 w-full rounded-full bg-white/10">
            <div className="h-full w-3/4 rounded-full bg-white" />
          </div>
        </div>
      );

    case 'tasks-checklist':
      return (
        <div className="flex h-24 w-full flex-col justify-center gap-1.5 rounded-xl border border-white/[0.08] bg-[#0E0E12] px-3.5">
          {[
            ['Ship v1.6 widgets', true],
            ['Benchmark RAM < 25 MB', false],
            ['Evening walk', false],
          ].map(([txt, done]) => (
            <div key={String(txt)} className="flex items-center gap-2 text-[9.5px]">
              <span className={`h-2.5 w-2.5 rounded-full border ${done ? 'border-emerald-400 bg-emerald-400' : 'border-white/30'}`} />
              <span className={done ? 'text-[#686870] line-through' : 'text-[#F4F4F5]'}>{txt}</span>
            </div>
          ))}
        </div>
      );

    case 'notes-scratchpad':
      return (
        <div className="flex h-24 w-full flex-col justify-center rounded-xl border border-amber-300/15 bg-[#151410] px-3.5 py-2.5">
          <span className="mb-1 text-[8.5px] font-bold uppercase tracking-wider text-amber-200/70">SCRATCHPAD</span>
          <span className="text-[10px] font-semibold text-[#F4F4F5]"># Today&apos;s Focus</span>
          <span className="text-[9px] text-[#A1A1AA]">• Zero idle CPU</span>
          <span className="text-[9px] text-[#A1A1AA]">• Keep cards aligned</span>
        </div>
      );

    case 'habits-grid':
      return (
        <div className="flex h-24 w-full flex-col justify-center gap-2 rounded-xl border border-white/[0.08] bg-[#0E0E12] px-3.5">
          {[
            ['Workout', '#30D158', [1, 1, 0, 1, 1, 1, 1]],
            ['Deep Work', '#0A84FF', [1, 0, 1, 1, 1, 0, 1]],
          ].map(([name, col, bits]) => (
            <div key={String(name)}>
              <div className="mb-1 flex justify-between text-[8.5px] font-semibold text-[#E4E4E7]">
                <span>{name}</span>
                <span style={{ color: String(col) }}>4d</span>
              </div>
              <div className="flex gap-1">
                {(bits as number[]).map((on, i) => (
                  <span
                    key={i}
                    className="h-2.5 flex-1 rounded-[2px]"
                    style={{ backgroundColor: on ? String(col) : 'rgba(255,255,255,0.1)' }}
                  />
                ))}
              </div>
            </div>
          ))}
        </div>
      );

    case 'calendar-upnext':
      return (
        <div className="flex h-24 w-full items-center justify-between rounded-xl border border-white/[0.08] bg-[#0E0E12] px-3.5">
          <div>
            <div className="text-[8.5px] font-bold uppercase tracking-wider text-blue-400">IN 12 MIN · 10:00</div>
            <div className="mt-0.5 text-[11.5px] font-semibold text-white">Design Review</div>
            <div className="text-[9px] text-[#8E8E96]">14:00 Sync · 16:30 Demo</div>
          </div>
          <span className="rounded-full bg-white px-2.5 py-0.5 text-[9px] font-bold text-[#09090B]">Join</span>
        </div>
      );

    case 'quotes-daily':
      return (
        <div className="flex h-24 w-full flex-col justify-center rounded-xl border border-white/[0.08] bg-[#0E0E12] px-4">
          <p className="text-[10.5px] font-semibold leading-snug text-[#F4F4F5]">
            &ldquo;Less, but better.&rdquo;
          </p>
          <span className="mt-1.5 text-[8px] font-semibold uppercase tracking-[0.14em] text-[#8E8E96]">
            — DIETER RAMS
          </span>
        </div>
      );

    case 'media-vinyl':
      return (
        <div className="flex h-24 w-full items-center gap-3 rounded-xl border border-white/[0.08] bg-[#0E0E12] px-3.5">
          <div className="relative flex h-14 w-14 shrink-0 items-center justify-center rounded-full border border-white/15 bg-[#121216]">
            <div className="h-6 w-6 rounded-full bg-gradient-to-tr from-zinc-600 to-zinc-300" />
            <div className="absolute h-2 w-2 rounded-full bg-[#09090B]" />
          </div>
          <div className="min-w-0 flex-1">
            <div className="truncate text-[11px] font-semibold text-white">Nightlight</div>
            <div className="truncate text-[9px] text-[#8E8E96]">Midnight FM</div>
            <div className="mt-1.5 flex items-center gap-2 text-[9px] font-bold text-white/80">
              <span>⏮</span>
              <span className="rounded-full bg-white px-2 py-0.2 text-[#09090B]">▶</span>
              <span>⏭</span>
            </div>
          </div>
        </div>
      );

    case 'media-lyrics':
      return (
        <div className="flex h-24 w-full flex-col items-center justify-center gap-1 rounded-xl border border-white/[0.08] bg-[#0E0E12] px-4 text-center">
          <span className="text-[8.5px] text-white/35">Waiting for the sun to fade</span>
          <span className="text-[11px] font-bold text-white">Neon reflections across the glass</span>
          <span className="text-[8.5px] text-white/35">Silent engines hum tonight</span>
        </div>
      );

    case 'photo-frame':
      return (
        <div className="relative h-24 w-full overflow-hidden rounded-xl border border-white/[0.08] bg-gradient-to-tr from-[#181B22] via-[#272D3B] to-[#3B4254]">
          <div className="absolute inset-x-0 bottom-0 bg-gradient-to-t from-black/75 to-transparent px-3 py-1.5 text-[9.5px] font-medium text-white">
            Kyoto · Polaroid Frame
          </div>
        </div>
      );

    case 'weather-current':
      return (
        <div className="flex h-24 w-full items-center justify-between rounded-xl border border-white/[0.08] bg-gradient-to-br from-[#121622] to-[#0B0C10] px-4">
          <div>
            <div className="text-[8.5px] font-bold uppercase tracking-wider text-[#A1A1AA]">CHENNAI</div>
            <div className="text-[28px] font-bold leading-none text-white tabular-nums">29°</div>
            <div className="mt-1 text-[8.5px] text-[#8E8E96]">H:32° L:25°</div>
          </div>
          <svg viewBox="0 0 48 28" className="h-10 w-16">
            <path d="M 4 24 Q 24 0 44 24" fill="none" stroke="rgba(255,204,102,0.55)" strokeWidth="2" />
            <circle cx="31" cy="13" r="3.5" fill="#FFD676" />
          </svg>
        </div>
      );

    case 'weather-forecast':
      return (
        <div className="flex h-24 w-full flex-col justify-center gap-1.5 rounded-xl border border-white/[0.08] bg-[#0E0E12] px-3.5">
          {[
            ['Today', '25°', '32°', '60%'],
            ['Wed', '24°', '31°', '55%'],
            ['Thu', '24°', '30°', '48%'],
          ].map(([d, lo, hi, w]) => (
            <div key={String(d)} className="flex items-center gap-2 text-[9px]">
              <span className="w-8 font-medium text-[#E4E4E7]">{d}</span>
              <span className="text-[#8E8E96]">{lo}</span>
              <div className="h-1 flex-1 rounded-full bg-white/10">
                <div className="h-full rounded-full bg-amber-300" style={{ width: String(w) }} />
              </div>
              <span className="font-semibold text-white">{hi}</span>
            </div>
          ))}
        </div>
      );

    case 'batteries-ring':
      return (
        <div className="flex h-24 w-full items-center justify-center gap-3 rounded-xl border border-white/[0.08] bg-[#0E0E12]">
          {[
            ['84%', '#30D158'],
            ['62%', '#30D158'],
            ['18%', '#FF9F0A'],
          ].map(([pct, col]) => (
            <div key={String(pct)} className="flex flex-col items-center gap-1">
              <div
                className="flex h-10 w-10 items-center justify-center rounded-full border-[3px] text-[9px] font-bold text-white"
                style={{ borderColor: String(col) }}
              >
                {pct}
              </div>
            </div>
          ))}
        </div>
      );

    case 'system-telemetry':
      return (
        <div className="flex h-24 w-full items-center justify-center gap-3 rounded-xl border border-white/[0.08] bg-[#0E0E12]">
          {[
            ['CPU', '18%', '#0A84FF'],
            ['RAM', '6.4G', '#30D158'],
            ['VRAM', '12%', '#BF5AF2'],
          ].map(([lbl, val, col]) => (
            <div key={String(lbl)} className="flex flex-col items-center">
              <div
                className="flex h-11 w-11 items-center justify-center rounded-full border-[3px] text-[9px] font-bold text-white"
                style={{ borderColor: String(col) }}
              >
                {val}
              </div>
              <span className="mt-1 text-[8px] font-semibold text-[#8E8E96]">{lbl}</span>
            </div>
          ))}
        </div>
      );

    case 'network-speed':
      return (
        <div className="flex h-24 w-full flex-col justify-between rounded-xl border border-white/[0.08] bg-[#0E0E12] p-3">
          <div className="flex justify-between font-mono text-[9px] font-semibold">
            <span className="text-emerald-400">↓ 2.4 MB/s</span>
            <span className="text-blue-400">↑ 420 KB/s</span>
          </div>
          <svg viewBox="0 0 120 34" className="h-9 w-full">
            <polyline
              fill="none"
              stroke="#30D158"
              strokeWidth="2"
              points="0,28 18,22 36,24 54,11 72,18 90,8 108,14 120,6"
            />
          </svg>
        </div>
      );

    case 'storage-drives':
      return (
        <div className="flex h-24 w-full flex-col justify-center gap-2 rounded-xl border border-white/[0.08] bg-[#0E0E12] px-3.5">
          {[
            ['C: System', '64%', '#FFFFFF'],
            ['D: Media', '38%', '#30D158'],
          ].map(([lbl, w, c]) => (
            <div key={String(lbl)}>
              <div className="mb-0.5 flex justify-between text-[9px] text-[#E4E4E7]">
                <span>{lbl}</span>
                <span className="font-mono text-[#8E8E96]">{w}</span>
              </div>
              <div className="h-1.5 w-full rounded-full bg-white/10">
                <div className="h-full rounded-full" style={{ width: String(w), backgroundColor: String(c) }} />
              </div>
            </div>
          ))}
        </div>
      );

    case 'quick-launch':
      return (
        <div className="grid h-24 w-full grid-cols-4 gap-1.5 rounded-xl border border-white/[0.08] bg-[#0E0E12] p-3">
          {['>_', 'DIR', 'WEB', 'SET'].map((ic) => (
            <div
              key={ic}
              className="flex items-center justify-center rounded-lg border border-white/10 bg-white/[0.05] font-mono text-[9.5px] font-bold text-white"
            >
              {ic}
            </div>
          ))}
        </div>
      );

    case 'clock-aesthetic':
      return (
        <div className="flex h-24 w-full flex-col items-center justify-center rounded-xl border border-white/[0.08] bg-[#0B0B0F] px-3">
          <span className="font-mono text-[13px] font-bold tracking-[0.42em] text-white">
            F R I D A Y
          </span>
          <span className="mt-1.5 font-mono text-[7.5px] tracking-[0.26em] text-white/75">
            23 DECEMBER, 2026.
          </span>
          <span className="mt-0.5 font-mono text-[7px] tracking-[0.20em] text-white/55">
            - 11:30 AM -
          </span>
        </div>
      );

    case 'visualizer-edge':
      return (
        <div className="flex h-24 w-full items-start justify-center gap-1 rounded-xl border border-white/[0.08] bg-[#0E0E12] px-4 pt-3">
          {[18, 34, 52, 28, 44, 60, 38, 22, 48, 32, 56, 26, 40, 18, 36, 24].map((h, i) => (
            <span
              key={i}
              className="w-1.5 rounded-full bg-white/85"
              style={{ height: `${h}px` }}
            />
          ))}
        </div>
      );

    case 'media-badge':
      return (
        <div className="flex h-24 w-full items-center justify-start rounded-xl border border-white/[0.08] bg-[#0E0E12] px-4">
          <div className="flex items-center gap-2.5">
            <div className="flex h-7 w-7 items-center justify-center rounded-lg bg-white/10 font-mono text-[10px] text-white">
              ♪
            </div>
            <div className="flex flex-col">
              <span className="font-mono text-[8px] font-bold tracking-[0.14em] text-white">
                YOASOBI
              </span>
              <span className="text-[9.5px] text-white/70">夜に駆ける</span>
            </div>
          </div>
        </div>
      );

    default:
      // github-contrib
      return (
        <div className="flex h-24 w-full flex-col justify-center rounded-xl border border-white/[0.08] bg-[#0E0E12] px-3">
          <div className="mb-1.5 flex justify-between text-[8.5px] font-semibold text-[#E4E4E7]">
            <span>@github</span>
            <span className="text-emerald-400">214 contribs</span>
          </div>
          <div className="grid grid-cols-12 gap-1">
            {[0, 2, 3, 1, 0, 4, 2, 3, 1, 2, 4, 3, 1, 0, 2, 4, 3, 1, 2, 0, 3, 4, 2, 1].map((lvl, idx) => (
              <span
                key={idx}
                className="h-2.5 rounded-[2px]"
                style={{
                  backgroundColor:
                    lvl === 0
                      ? 'rgba(255,255,255,0.08)'
                      : lvl === 1
                        ? 'rgba(48,209,88,0.30)'
                        : lvl === 2
                          ? 'rgba(48,209,88,0.55)'
                          : '#30D158',
                }}
              />
            ))}
          </div>
        </div>
      );
  }
};
