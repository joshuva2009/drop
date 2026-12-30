import React, { useId } from 'react';
import type { WidgetLook } from '../lib/widgetLooks';
import { WIDGET_DIMS } from '../lib/widgetLooks';
import type { IslandScrubberStyle } from '../types/drop';
import { ClockFace } from './ClockFace';
import { MusicBar, usePhase } from './MusicBar';

type Settings = Record<string, unknown>;

/** The size each face is drawn at; other sizes scale it to fit. */
const NATURAL: Record<string, [number, number]> = {
  'clock-aesthetic': WIDGET_DIMS.hero,
  'clock-depth': WIDGET_DIMS.hero,
  'visualizer-edge': WIDGET_DIMS.wide,
  'media-lyrics': WIDGET_DIMS.wide,
  'clock-analog': WIDGET_DIMS.small,
  'calendar-month': WIDGET_DIMS.small,
  'countdown-event': WIDGET_DIMS.small,
  'photo-frame': WIDGET_DIMS.small,
  'weather-current': WIDGET_DIMS.small,
  'gaming-audio-reactive': WIDGET_DIMS.small,
  'gaming-quick-launch': WIDGET_DIMS.wide,
};

const Label: React.FC<
  { x: number; y: number; size: number; children: React.ReactNode } & Omit<
    React.SVGProps<SVGTextElement>,
    'x' | 'y' | 'children'
  >
> = ({ size, children, ...rest }) => (
  <text fontSize={size} {...rest}>
    {children}
  </text>
);

const Ring: React.FC<{
  cx: number;
  cy: number;
  r: number;
  value: number;
  width: number;
  track: string;
  color: string;
}> = ({ cx, cy, r, value, width, track, color }) => (
  <>
    <circle cx={cx} cy={cy} r={r} fill="none" stroke={track} strokeWidth={width} />
    <circle
      cx={cx}
      cy={cy}
      r={r}
      fill="none"
      stroke={color}
      strokeWidth={width}
      strokeLinecap="round"
      pathLength={100}
      strokeDasharray={`${value * 100} 100`}
      transform={`rotate(-90 ${cx} ${cy})`}
    />
  </>
);

/** Mirrors render_visualizer_edge in core-rs/src/widgets/render_aesthetic.rs. */
export const VisualizerFace: React.FC<{
  settings: Settings;
  look: WidgetLook;
  moving?: boolean;
}> = ({ settings, look, moving = false }) => {
  const phase = usePhase(moving);
  const style = String(settings.shape ?? 'bars');
  const anchor = String(settings.anchor ?? 'top_hanging');
  const color =
    settings.ink === 'accent'
      ? look.accent
      : look.light
        ? look.fg
        : settings.ink === 'dark'
          ? '#0F1115'
          : '#FFFFFF';
  const [W, H] = WIDGET_DIMS.wide;
  const count = 48;
  const amp = (t: number, lag = 0) => {
    const swell = 0.5 + 0.5 * Math.sin(t * 11 + phase * 0.5 - lag);
    const detail = 0.5 + 0.5 * Math.sin(t * 29 - phase * 0.8 + 1.4 + lag);
    return (0.16 + 0.54 * swell + 0.3 * detail) * (0.45 + 0.55 * Math.sin(Math.PI * t));
  };
  const at = (i: number) => 4 + ((i + 0.5) * (W - 8)) / count;
  const top = (size: number) =>
    anchor === 'bottom_rising' ? H - 2 - size : anchor === 'center_mirror' ? H / 2 - size / 2 : 2;

  if (style === 'wave' || style === 'ribbon') {
    const lines = style === 'wave' ? [1] : [1, 0.62, 0.3];
    return (
      <>
        {lines.map((strength, n) => {
          const points = Array.from({ length: 97 }, (_, i) => {
            const t = i / 96;
            const size = amp(t, n * 0.7) * strength * (H - 10);
            const y =
              anchor === 'center_mirror'
                ? H / 2 + Math.sin(i * 0.42 + n * 0.6) * size * 0.5
                : anchor === 'bottom_rising'
                  ? H - 5 - size
                  : 5 + size;
            return `${(4 + t * (W - 8)).toFixed(1)},${y.toFixed(1)}`;
          }).join(' ');
          return (
            <polyline
              key={strength}
              points={points}
              fill="none"
              stroke={color}
              strokeWidth={style === 'wave' ? 3 : 2}
              strokeLinecap="round"
              strokeLinejoin="round"
              opacity={[0.92, 0.55, 0.3][n]}
            />
          );
        })}
      </>
    );
  }

  if (style === 'dots') {
    const rows = 11;
    return (
      <>
        {Array.from({ length: count }, (_, i) => {
          const lit = Math.max(1, Math.round(amp(i / (count - 1)) * rows));
          const start =
            anchor === 'bottom_rising'
              ? rows - lit
              : anchor === 'center_mirror'
                ? Math.floor((rows - lit) / 2)
                : 0;
          return Array.from({ length: lit }, (_, r) => (
            <circle
              key={`${i}-${r}`}
              cx={at(i)}
              cy={8 + (start + r) * 12}
              r={2.6}
              fill={color}
              opacity={0.92}
            />
          ));
        })}
      </>
    );
  }

  return (
    <>
      {Array.from({ length: count }, (_, i) => {
        const size = 3 + amp(i / (count - 1)) * (H - 7);
        return (
          <rect
            key={i}
            x={at(i) - 2}
            y={top(size)}
            width={4}
            height={size}
            rx={2}
            fill={color}
            opacity={0.92}
          />
        );
      })}
    </>
  );
};

const MediaFace: React.FC<{ settings: Settings; look: WidgetLook; moving: boolean }> = ({
  settings,
  look,
  moving,
}) => {
  const id = useId();
  const cover = settings.art_style === 'cover';
  const disc = look.light ? '#FBFBFC' : '#101014';
  return (
    <>
      <defs>
        <linearGradient id={id} x1="0" y1="0" x2="1" y2="1">
          <stop offset="0" stopColor="#F0A27E" />
          <stop offset="1" stopColor="#4A5FC1" />
        </linearGradient>
      </defs>
      {cover ? (
        <rect x={16} y={16} width={132} height={132} rx={14} fill={`url(#${id})`} />
      ) : (
        <>
          <circle cx={82} cy={82} r={65.5} fill={disc} stroke={look.faint} />
          {[0.84, 0.72, 0.6].map((f) => (
            <circle key={f} cx={82} cy={82} r={66 * f} fill="none" stroke={look.faint} opacity={0.6} />
          ))}
          <circle cx={82} cy={82} r={29} fill={`url(#${id})`} />
          <circle cx={82} cy={82} r={4} fill={disc} />
        </>
      )}
      <Label x={164} y={27} size={10} fontWeight={700} letterSpacing="0.08em" fill={look.accent}>
        NOW PLAYING
      </Label>
      <Label x={164} y={49} size={15.5} fontWeight={700} fill={look.fg}>
        Solitude
      </Label>
      <Label x={164} y={67} size={12} fill={look.muted}>
        Ryuichi Sakamoto
      </Label>
      {settings.show_scrubber !== false && (
        <g transform="translate(164 70)">
          <MusicBar
            style={(settings.bar_style as IslandScrubberStyle | undefined) ?? 'bar'}
            width={164}
            progress={0.58}
            moving={moving}
            fill={look.fg}
            empty={look.faint}
          />
        </g>
      )}
      <circle cx={216} cy={133} r={15} fill={look.fg} />
      <rect x={211} y={127} width={3.4} height={12} rx={1} fill={look.inverse} />
      <rect x={217.6} y={127} width={3.4} height={12} rx={1} fill={look.inverse} />
      <path d="M184 127v12l-9-6zM173 127h2v12h-2z" fill={look.fg} opacity={0.85} />
      <path d="M248 127v12l9-6zM257 127h2v12h-2z" fill={look.fg} opacity={0.85} />
    </>
  );
};

const Bars: React.FC<{ rows: [string, string, number][]; look: WidgetLook }> = ({ rows, look }) => {
  const step = 132 / rows.length;
  return (
    <>
      {rows.map(([name, text, value], i) => {
        const y = 24 + i * step;
        return (
          <g key={name}>
            <Label x={18} y={y + 6} size={12} fontWeight={600} fill={look.fg}>
              {name}
            </Label>
            <Label x={326} y={y + 6} size={11} textAnchor="end" fill={look.muted}>
              {text}
            </Label>
            <rect x={18} y={y + 14} width={308} height={6} rx={3} fill={look.faint} />
            <rect
              x={18}
              y={y + 14}
              width={308 * value}
              height={6}
              rx={3}
              fill={i === 0 ? look.accent : look.fg}
            />
          </g>
        );
      })}
    </>
  );
};

function plainFace(kind: string, settings: Settings, look: WidgetLook, now: Date): React.ReactNode {
  const { fg, muted, faint, accent, inverse } = look;
  const h24 = now.getHours();
  const minute = String(now.getMinutes()).padStart(2, '0');
  const time = `${settings.use_24h ? String(h24).padStart(2, '0') : h24 % 12 || 12}:${minute}`;

  switch (kind) {
    case 'clock-depth':
      return (
        <>
          <Label x={240} y={56} size={17} fontWeight={600} textAnchor="middle" fill={fg} opacity={0.85}>
            {now.toLocaleDateString('en-US', { weekday: 'long', month: 'long', day: 'numeric' })}
          </Label>
          <Label
            x={240}
            y={156}
            size={112}
            fontWeight={700}
            textAnchor="middle"
            letterSpacing="-0.04em"
            fill={fg}
          >
            {time}
          </Label>
        </>
      );
    case 'clock-flip':
      return [String(h24 % 12 || 12).padStart(2, '0'), minute].map((n, i) => (
        <g key={i} transform={`translate(${i ? 178 : 58} 28)`}>
          <rect width={108} height={108} rx={14} fill={faint} />
          <Label x={54} y={79} size={70} fontWeight={700} textAnchor="middle" fill={fg}>
            {n}
          </Label>
          <rect y={53} width={108} height={2} fill={look.light ? '#fff' : '#000'} opacity={0.55} />
        </g>
      ));
    case 'clock-analog': {
      const m = now.getMinutes() * 6;
      const h = ((h24 % 12) + now.getMinutes() / 60) * 30;
      return (
        <>
          <circle cx={82} cy={82} r={64} fill="none" stroke={faint} strokeWidth={1.5} />
          {Array.from({ length: 12 }, (_, i) => (
            <rect
              key={i}
              x={81}
              y={24}
              width={2}
              height={i % 3 ? 5 : 9}
              rx={1}
              fill={fg}
              opacity={i % 3 ? 0.4 : 0.9}
              transform={`rotate(${i * 30} 82 82)`}
            />
          ))}
          <rect x={79.5} y={48} width={5} height={36} rx={2.5} fill={fg} transform={`rotate(${h} 82 82)`} />
          <rect x={80.5} y={32} width={3} height={52} rx={1.5} fill={fg} transform={`rotate(${m} 82 82)`} />
          <rect x={81.3} y={30} width={1.4} height={64} fill={accent} transform="rotate(150 82 82)" />
          <circle cx={82} cy={82} r={4} fill={accent} />
        </>
      );
    }
    case 'clock-world':
      return (
        [
          ['Chennai', 0],
          ['London', -5.5],
          ['New York', -10.5],
          ['Tokyo', 3.5],
        ] as [string, number][]
      ).map(([city, shift], i) => {
        const there = new Date(now.getTime() + shift * 3600000);
        const x = 50 + i * 81.5;
        const h = there.getHours();
        const day = h >= 6 && h < 18;
        const hands = (h % 12) * 30 + there.getMinutes() / 2;
        return (
          <g key={city}>
            <circle cx={x} cy={62} r={28} fill={day ? fg : faint} />
            <rect x={x - 1.4} y={46} width={2.8} height={17} rx={1.4} fill={day ? inverse : fg} transform={`rotate(${hands} ${x} 62)`} />
            <rect x={x - 0.9} y={39} width={1.8} height={24} rx={0.9} fill={day ? inverse : fg} transform={`rotate(${there.getMinutes() * 6} ${x} 62)`} />
            <Label x={x} y={112} size={12} fontWeight={600} textAnchor="middle" fill={fg}>
              {city}
            </Label>
            <Label x={x} y={130} size={12} textAnchor="middle" fill={muted}>
              {`${String(h).padStart(2, '0')}:${String(there.getMinutes()).padStart(2, '0')}`}
            </Label>
          </g>
        );
      });
    case 'calendar-month': {
      const first = (new Date(now.getFullYear(), now.getMonth(), 1).getDay() + 6) % 7;
      const days = new Date(now.getFullYear(), now.getMonth() + 1, 0).getDate();
      return (
        <>
          <Label x={16} y={27} size={11} fontWeight={700} letterSpacing="0.06em" fill={accent}>
            {now.toLocaleDateString('en-US', { month: 'long' }).toUpperCase()}
          </Label>
          {Array.from({ length: days }, (_, i) => {
            const cell = first + i;
            const x = 22 + (cell % 7) * 20;
            const y = 50 + Math.floor(cell / 7) * 18.5;
            const today = i + 1 === now.getDate();
            return (
              <g key={i}>
                {today && <circle cx={x} cy={y - 3.4} r={8.8} fill={accent} />}
                <Label
                  x={x}
                  y={y}
                  size={9.5}
                  fontWeight={today ? 700 : 500}
                  textAnchor="middle"
                  fill={today ? (look.light ? '#fff' : '#0A0A0C') : fg}
                  opacity={!today && cell % 7 > 4 ? 0.5 : 1}
                >
                  {i + 1}
                </Label>
              </g>
            );
          })}
        </>
      );
    }
    case 'progress-time':
      return (
        <Bars
          look={look}
          rows={[
            ['Year', '97%', 0.97],
            ['Month', '71%', 0.71],
            ['Day', '46%', 0.46],
          ]}
        />
      );
    case 'pomodoro-focus':
      return (
        <>
          <Ring cx={82} cy={82} r={54} value={0.62} width={8} track={faint} color={accent} />
          <Label x={82} y={90} size={24} fontWeight={700} textAnchor="middle" fill={fg}>
            24:32
          </Label>
          <Label x={168} y={62} size={11} fontWeight={700} letterSpacing="0.08em" fill={accent}>
            FOCUS
          </Label>
          <Label x={168} y={84} size={18} fontWeight={700} fill={fg}>
            {String(settings.label ?? 'Deep Work')}
          </Label>
          <rect x={168} y={100} width={76} height={28} rx={14} fill={fg} />
          <Label x={206} y={118.5} size={12} fontWeight={600} textAnchor="middle" fill={inverse}>
            Pause
          </Label>
        </>
      );
    case 'countdown-event':
      return (
        <>
          <Label x={18} y={32} size={11} fontWeight={600} letterSpacing="0.08em" fill={muted}>
            {String(settings.title ?? 'Launch Day').toUpperCase().slice(0, 16)}
          </Label>
          <Label x={16} y={102} size={62} fontWeight={700} letterSpacing="-0.04em" fill={fg}>
            9
          </Label>
          <Label x={18} y={126} size={13} fill={muted}>
            days left
          </Label>
          <rect x={18} y={140} width={128} height={5} rx={2.5} fill={faint} />
          <rect x={18} y={140} width={98} height={5} rx={2.5} fill={accent} />
        </>
      );
    case 'tasks-checklist':
      return (
        <>
          <Label x={18} y={32} size={14} fontWeight={700} fill={fg}>
            {String(settings.title ?? 'Today')}
          </Label>
          <Label x={326} y={32} size={11} textAnchor="end" fill={muted}>
            1 of 3
          </Label>
          {(
            [
              ['Send the proofs', true],
              ['Call the printer', false],
              ['Evening walk', false],
            ] as [string, boolean][]
          ).map(([text, done], i) => (
            <g key={text} opacity={done ? 0.55 : 1}>
              <circle
                cx={27}
                cy={60 + i * 32}
                r={8.5}
                fill={done ? accent : 'none'}
                stroke={done ? accent : muted}
                strokeWidth={1.5}
              />
              <Label
                x={46}
                y={64.5 + i * 32}
                size={13.5}
                fill={fg}
                textDecoration={done ? 'line-through' : undefined}
              >
                {text}
              </Label>
            </g>
          ))}
        </>
      );
    case 'notes-scratchpad':
      return (
        <>
          <Label x={18} y={32} size={14} fontWeight={700} fill={fg}>
            {String(settings.title ?? 'Scratchpad')}
          </Label>
          {['Ask about the corner table', 'Two rolls of film', 'Book by the window'].map((t, i) => (
            <Label key={t} x={18} y={62 + i * 26} size={13} fill={muted}>
              {`•  ${t}`}
            </Label>
          ))}
        </>
      );
    case 'habits-grid':
      return (
        <>
          {['Workout', 'Reading'].map((name, r) => (
            <g key={name} transform={`translate(18 ${r * 66})`}>
              <Label x={0} y={36} size={13} fontWeight={600} fill={fg}>
                {name}
              </Label>
              <Label x={308} y={36} size={11} textAnchor="end" fill={muted}>
                {r ? '3 days' : '4 days'}
              </Label>
              {Array.from({ length: 14 }, (_, i) => (
                <rect
                  key={i}
                  x={i * 22.2}
                  y={46}
                  width={18}
                  height={18}
                  rx={5}
                  fill={(i * 5 + r * 3) % 7 < 5 ? accent : faint}
                />
              ))}
            </g>
          ))}
        </>
      );
    case 'calendar-upnext':
      return (
        <>
          <Label x={18} y={34} size={11} fontWeight={700} letterSpacing="0.08em" fill={accent}>
            IN 12 MIN
          </Label>
          <Label x={18} y={62} size={20} fontWeight={700} fill={fg}>
            Design review
          </Label>
          <Label x={18} y={84} size={13} fill={muted}>
            10:00 to 10:30
          </Label>
          <rect x={18} y={106} width={308} height={1} fill={faint} />
          <Label x={18} y={134} size={12} fill={muted}>
            14:00  Studio visit
          </Label>
          <rect x={262} y={40} width={64} height={28} rx={14} fill={fg} />
          <Label x={294} y={58.5} size={12} fontWeight={600} textAnchor="middle" fill={inverse}>
            Join
          </Label>
        </>
      );
    case 'quotes-daily':
      return (
        <>
          <Label x={18} y={80} size={24} fontWeight={600} letterSpacing="-0.01em" fill={fg}>
            “Less, but better.”
          </Label>
          <Label x={18} y={106} size={11} fontWeight={600} letterSpacing="0.14em" fill={muted}>
            DIETER RAMS
          </Label>
        </>
      );
    case 'media-lyrics':
      return (
        <>
          <Label x={262} y={36} size={14} textAnchor="middle" fill={fg} opacity={0.42}>
            The line before this one
          </Label>
          <Label x={262} y={74} size={23} fontWeight={700} textAnchor="middle" fill={fg}>
            The line being sung now
          </Label>
          <Label x={262} y={108} size={14} textAnchor="middle" fill={fg} opacity={0.42}>
            And the one coming next
          </Label>
        </>
      );
    case 'weather-current':
      return (
        <>
          <Label x={18} y={32} size={12.5} fontWeight={600} fill={fg}>
            {String(settings.city ?? 'Chennai')}
          </Label>
          <Label x={15} y={82} size={48} fontWeight={300} letterSpacing="-0.03em" fill={fg}>
            {settings.unit === 'F' ? '84°' : '29°'}
          </Label>
          <circle cx={128} cy={62} r={12} fill={look.light ? '#D28A16' : '#FFCC66'} />
          <path d="M18 128 Q82 88 146 128" fill="none" stroke={faint} strokeWidth={2} />
          <circle cx={98} cy={110} r={5} fill={look.light ? '#D28A16' : '#FFCC66'} />
          <Label x={18} y={148} size={11} fill={muted}>
            Clear, feels like 31°
          </Label>
        </>
      );
    case 'weather-forecast':
      return ['Now', '1 PM', '2 PM', '3 PM', '4 PM', '5 PM'].map((t, i) => {
        const x = 40 + i * 53;
        return (
          <g key={t}>
            <Label x={x} y={42} size={11} textAnchor="middle" fill={muted}>
              {t}
            </Label>
            <circle cx={x} cy={74} r={i % 3 === 2 ? 7 : 10} fill={i % 3 === 2 ? muted : look.light ? '#D28A16' : '#FFCC66'} />
            <Label x={x} y={122} size={16} fontWeight={600} textAnchor="middle" fill={fg}>
              {`${29 + [0, 1, 2, 2, 1, 0][i]}°`}
            </Label>
          </g>
        );
      });
    case 'batteries-ring':
      return (
        [
          ['Laptop', 0.84],
          ['Buds', 0.62],
          ['Mouse', 0.18],
        ] as [string, number][]
      ).map(([name, v], i) => {
        const x = 68 + i * 104;
        const color = v < 0.2 ? (look.light ? '#B4540A' : '#FF9F0A') : look.light ? '#1E8E4A' : '#30D158';
        return (
          <g key={name}>
            <Ring cx={x} cy={68} r={34} value={v} width={7} track={faint} color={color} />
            <Label x={x} y={73.5} size={15} fontWeight={700} textAnchor="middle" fill={fg}>
              {`${v * 100}%`}
            </Label>
            <Label x={x} y={134} size={12} textAnchor="middle" fill={muted}>
              {name}
            </Label>
          </g>
        );
      });
    case 'system-telemetry': {
      const rows: [string, string, number][] = [
        ['CPU', '18%', 0.18],
        ['RAM', '6.4 GB', 0.41],
        ['GPU', '12%', 0.12],
      ];
      if (settings.style === 'bars') return <Bars look={look} rows={rows} />;
      return rows.map(([name, text, v], i) => (
        <g key={name}>
          <Ring
            cx={68 + i * 104}
            cy={68}
            r={34}
            value={v}
            width={7}
            track={faint}
            color={i === 0 ? accent : fg}
          />
          <Label x={68 + i * 104} y={73} size={12.5} fontWeight={700} textAnchor="middle" fill={fg}>
            {text}
          </Label>
          <Label x={68 + i * 104} y={134} size={12} textAnchor="middle" fill={muted}>
            {name}
          </Label>
        </g>
      ));
    }
    case 'network-speed':
      return (
        <>
          <Label x={18} y={36} size={11} fill={muted}>
            Down
          </Label>
          <Label x={18} y={60} size={20} fontWeight={700} fill={fg}>
            2.4 MB/s
          </Label>
          <Label x={190} y={36} size={11} fill={muted}>
            Up
          </Label>
          <Label x={190} y={60} size={20} fontWeight={700} fill={fg}>
            420 KB/s
          </Label>
          <polyline
            points="18,138 52,122 86,128 120,98 154,114 188,92 222,108 256,90 290,102 326,86"
            fill="none"
            stroke={accent}
            strokeWidth={2.5}
            strokeLinejoin="round"
          />
          <polyline
            points="18,144 60,140 102,143 144,132 186,138 228,130 270,136 326,128"
            fill="none"
            stroke={muted}
            strokeWidth={1.8}
            strokeLinejoin="round"
          />
        </>
      );
    case 'storage-drives':
      return (
        <Bars
          look={look}
          rows={[
            ['C:', '182 GB free', 0.64],
            ['D:', '620 GB free', 0.38],
          ]}
        />
      );
    case 'quick-launch':
      return ['Terminal', 'Files', 'Browser', 'Settings'].map((name, i) => (
        <g key={name} transform={`translate(${20 + i * 78} 34)`}>
          <rect width={68} height={68} rx={16} fill={faint} />
          <circle cx={34} cy={34} r={11} fill="none" stroke={fg} strokeWidth={2} />
          <Label x={34} y={90} size={11} textAnchor="middle" fill={muted}>
            {name}
          </Label>
        </g>
      ));
    case 'media-badge': {
      const ink = !look.light && settings.ink === 'dark' ? '#0F1115' : look.light ? fg : '#FFFFFF';
      return (
        <>
          <path d="M22 74v16a5 5 0 1 1-2.4-4.3V68l12-2.6v20.2a5 5 0 1 1-2.4-4.3V72.4z" fill={ink} transform="translate(-2 2)" />
          <Label x={42} y={78} size={10.5} fontWeight={700} letterSpacing="0.14em" fill={ink}>
            RYUICHI SAKAMOTO
          </Label>
          <Label x={42} y={95} size={13} fill={ink} opacity={0.72}>
            Solitude
          </Label>
        </>
      );
    }
    case 'gaming-fps-hud':
      return (
        <>
          <Label x={16} y={24} size={10} fontWeight={700} fill={muted}>
            PERFORMANCE HUD
          </Label>
          <Label x={328} y={24} size={10.5} fontWeight={600} textAnchor="end" fill={look.accent}>
            6.9 ms
          </Label>
          <Label x={16} y={66} size={34} fontWeight={700} fill={fg}>
            144
          </Label>
          <Label x={82} y={64} size={11} fontWeight={700} fill={muted}>
            FPS
          </Label>
          {[
            { label: 'GPU', val: '42%', col: '#5EEAD4', x: 148 },
            { label: 'CPU', val: '28%', col: '#93C5FD', x: 210 },
            { label: 'RAM', val: '46%', col: '#FDE047', x: 272 },
          ].map((m) => (
            <g key={m.label}>
              <rect x={m.x} y={34} width={56} height={40} rx={8} fill={faint} />
              <Label x={m.x + 28} y={48} size={9} fontWeight={700} textAnchor="middle" fill={muted}>
                {m.label}
              </Label>
              <Label x={m.x + 28} y={66} size={13} fontWeight={700} textAnchor="middle" fill={m.col}>
                {m.val}
              </Label>
            </g>
          ))}
          {Array.from({ length: 28 }, (_, i) => {
            const hBar = 10 + ((i * 11) % 34);
            return (
              <rect
                key={i}
                x={16 + i * 11.2}
                y={148 - hBar}
                width={8}
                height={hBar}
                rx={2}
                fill={look.accent}
                opacity={0.35 + (i / 28) * 0.55}
              />
            );
          })}
        </>
      );
    case 'gaming-system-rings':
      return (
        <>
          {[
            { label: 'CPU · 28%', pct: 0.28, col: look.accent, cx: 66 },
            { label: 'GPU · 42%', pct: 0.42, col: '#5EEAD4', cx: 172 },
            { label: 'RAM · 14G', pct: 0.48, col: '#93C5FD', cx: 278 },
          ].map((ring) => (
            <g key={ring.label}>
              <Ring cx={ring.cx} cy={72} r={34} value={ring.pct} width={6.5} track={faint} color={ring.col} />
              <Label x={ring.cx} y={77} size={14} fontWeight={700} textAnchor="middle" fill={fg}>
                {`${Math.round(ring.pct * 100)}%`}
              </Label>
              <Label x={ring.cx} y={132} size={11} fontWeight={600} textAnchor="middle" fill={muted}>
                {ring.label}
              </Label>
            </g>
          ))}
        </>
      );
    case 'gaming-audio-reactive': {
      const barCol =
        settings.ink === 'dark' ? '#0F1115' : settings.ink === 'light' ? '#FFFFFF' : look.accent;
      return (
        <>
          {Array.from({ length: 32 }, (_, i) => {
            const a = (i / 32) * Math.PI * 2 - Math.PI / 2;
            const len = 8 + (0.35 + 0.65 * Math.abs(Math.sin(i * 0.7))) * 22;
            return (
              <line
                key={i}
                x1={82 + Math.cos(a) * 42}
                y1={82 + Math.sin(a) * 42}
                x2={82 + Math.cos(a) * (42 + len)}
                y2={82 + Math.sin(a) * (42 + len)}
                stroke={barCol}
                strokeWidth={2.4}
                strokeLinecap="round"
              />
            );
          })}
          <circle cx={82} cy={82} r={38} fill="rgb(12 13 18 / 0.72)" />
          <Label x={82} y={88} size={15} fontWeight={700} textAnchor="middle" fill="#FFFFFF">
            {`${now.getHours() % 12 || 12}:${String(now.getMinutes()).padStart(2, '0')}`}
          </Label>
        </>
      );
    }
    case 'gaming-quick-launch':
      return (
        <>
          {[
            { name: 'Steam', code: 'ST' },
            { name: 'Discord', code: 'DC' },
            { name: 'Spotify', code: 'SP' },
            { name: 'Browser', code: 'WB' },
            { name: 'Terminal', code: 'WT' },
          ].map((app, i) => {
            const x = 14 + i * 100;
            return (
              <g key={app.name}>
                <rect x={x} y={14} width={90} height={108} rx={14} fill={faint} />
                <circle cx={x + 45} cy={54} r={18} fill="rgb(255 255 255 / 0.12)" />
                <Label x={x + 45} y={59} size={11.5} fontWeight={700} textAnchor="middle" fill={fg}>
                  {app.code}
                </Label>
                <Label x={x + 45} y={102} size={10.5} fontWeight={600} textAnchor="middle" fill={muted}>
                  {app.name}
                </Label>
              </g>
            );
          })}
        </>
      );
    case 'github-contrib':
      return (
        <>
          <Label x={18} y={30} size={12} fontWeight={600} fill={fg}>
            {`@${String(settings.username || 'yourname')}`}
          </Label>
          <Label x={326} y={30} size={11} textAnchor="end" fill={muted}>
            214 this year
          </Label>
          {Array.from({ length: 23 * 7 }, (_, i) => {
            const level = (i * 7 + Math.floor(i / 5) * 3) % 5;
            const col =
              settings.theme === 'mono' ? fg : settings.theme === 'amber' ? '#F59E0B' : '#30B45A';
            return (
              <rect
                key={i}
                x={18 + Math.floor(i / 7) * 13.5}
                y={46 + (i % 7) * 14.5}
                width={10.5}
                height={10.5}
                rx={2.5}
                fill={level ? col : faint}
                opacity={level ? 0.25 + level * 0.18 : 1}
              />
            );
          })}
        </>
      );
    default:
      return null;
  }
}

export const WidgetFace: React.FC<{
  kind: string;
  look: WidgetLook;
  settings?: Settings;
  now: Date;
  moving?: boolean;
}> = ({ kind, look, settings = {}, now, moving = false }) => {
  const photo = useId();
  const [w, h] = NATURAL[kind] ?? WIDGET_DIMS.medium;
  return (
    <svg
      viewBox={`0 0 ${w} ${h}`}
      className="block h-full w-full overflow-visible tabular-nums"
      style={
        look.bare && settings.ink !== 'dark'
          ? { filter: 'drop-shadow(0 1px 3px rgb(0 0 0 / 0.35))' }
          : undefined
      }
      aria-hidden
    >
      {kind === 'clock-aesthetic' ? (
        <ClockFace
          preset={String(settings.preset ?? 'mond_stencil')}
          look={look}
          now={now}
          settings={settings}
        />
      ) : kind === 'visualizer-edge' ? (
        <VisualizerFace settings={settings} look={look} moving={moving} />
      ) : kind === 'media-vinyl' ? (
        <MediaFace settings={settings} look={look} moving={moving} />
      ) : kind === 'photo-frame' ? (
        <>
          <linearGradient id={photo} x1="0" y1="0" x2="0.4" y2="1">
            <stop offset="0" stopColor="#F2C9A5" />
            <stop offset="0.55" stopColor="#B98796" />
            <stop offset="1" stopColor="#3F4C73" />
          </linearGradient>
          <rect x={10} y={10} width={144} height={144} rx={14} fill={`url(#${photo})`} />
          <circle cx={112} cy={62} r={16} fill="#FFF3DC" />
          <path d="M10 124 52 88l30 26 26-18 46 34v10a14 14 0 0 1-14 14H24a14 14 0 0 1-14-14z" fill="#2B3352" />
        </>
      ) : (
        plainFace(kind, settings, look, now)
      )}
    </svg>
  );
};
