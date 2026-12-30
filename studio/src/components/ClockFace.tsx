import React, { useId } from 'react';
import type { WidgetLook } from '../lib/widgetLooks';
import { timeInWords } from '../lib/widgetLooks';

const DAYS = ['SUNDAY', 'MONDAY', 'TUESDAY', 'WEDNESDAY', 'THURSDAY', 'FRIDAY', 'SATURDAY'];
const DAYS_JP = ['日曜日', '月曜日', '火曜日', '水曜日', '木曜日', '金曜日', '土曜日'];
const MONTHS = [
  'JANUARY',
  'FEBRUARY',
  'MARCH',
  'APRIL',
  'MAY',
  'JUNE',
  'JULY',
  'AUGUST',
  'SEPTEMBER',
  'OCTOBER',
  'NOVEMBER',
  'DECEMBER',
];

const DOTS: Record<string, number[]> = {
  '0': [14, 17, 19, 21, 25, 17, 14],
  '1': [4, 12, 4, 4, 4, 4, 14],
  '2': [14, 17, 1, 6, 8, 16, 31],
  '3': [30, 1, 1, 14, 1, 1, 30],
  '4': [2, 6, 10, 18, 31, 2, 2],
  '5': [31, 16, 30, 1, 1, 17, 14],
  '6': [14, 16, 30, 17, 17, 17, 14],
  '7': [31, 1, 2, 4, 8, 8, 8],
  '8': [14, 17, 17, 14, 17, 17, 14],
  '9': [14, 17, 17, 15, 1, 2, 28],
  ':': [0, 4, 4, 0, 4, 4, 0],
};

const two = (n: number) => String(n).padStart(2, '0');

/** The signature clock on its 480 × 210 card. Mirrors render_clock_aesthetic in the engine. */
export const ClockFace: React.FC<{
  preset: string;
  look: WidgetLook;
  now: Date;
  settings?: Record<string, unknown>;
}> = ({ preset, look, now, settings = {} }) => {
  const cuts = useId();
  const dark = !look.light && settings.ink === 'dark';
  const ink = dark ? '#0F1115' : look.light ? look.fg : '#FFFFFF';
  const day = DAYS[now.getDay()];
  const month = MONTHS[now.getMonth()];
  const date = two(now.getDate());
  const h24 = now.getHours();
  const h12 = h24 % 12 || 12;
  const hour = settings.use_24h ? two(h24) : String(h12);
  const minute = two(now.getMinutes());
  const suffix = settings.use_24h ? '' : h24 >= 12 ? ' PM' : ' AM';
  const scale = Number(settings.scale ?? 1);

  const line = (
    y: number,
    size: number,
    text: string,
    extra: React.SVGProps<SVGTextElement> = {},
  ) => (
    <text x={240} y={y} fontSize={size} textAnchor="middle" fill={ink} {...extra}>
      {text}
    </text>
  );

  let face: React.ReactNode;
  switch (preset) {
    case 'milk_editorial':
      face = (
        <>
          <rect x={239.3} y={14} width={1.4} height={22} fill={ink} opacity={0.55} />
          {line(54, 9, h24 < 12 ? 'GOOD MORNING' : h24 < 17 ? 'GOOD AFTERNOON' : 'GOOD EVENING', {
            letterSpacing: '0.24em',
            fontWeight: 700,
          })}
          {line(110, 54, day.slice(0, 3), { fontWeight: 800, letterSpacing: '0.06em' })}
          {line(135, 13, `${date} ${month}`, { fontWeight: 600, letterSpacing: '0.22em' })}
          {line(158, 15, `${two(h24)}:${minute}`, { letterSpacing: '0.14em', opacity: 0.85 })}
          <rect x={239.3} y={174} width={1.4} height={22} fill={ink} opacity={0.55} />
        </>
      );
      break;
    case 'anime_glow':
      face = (
        <>
          {line(112, 44, day, {
            fontFamily: 'Georgia, serif',
            fontWeight: 600,
            letterSpacing: '0.2em',
            style: {
              filter:
                settings.glow === false
                  ? undefined
                  : `drop-shadow(0 0 5px ${String(settings.glow_color ?? ink)}) drop-shadow(0 0 12px ${String(settings.glow_color ?? ink)})`,
            },
          })}
          {line(142, 14, `${date} ${month.slice(0, 3)} ${now.getFullYear()}`, {
            fontWeight: 600,
            letterSpacing: '0.26em',
            opacity: 0.9,
          })}
          {line(166, 13, `-${two(h24)}:${minute}-`, { letterSpacing: '0.18em', opacity: 0.8 })}
        </>
      );
      break;
    case 'nothing_dots': {
      const step = 9;
      const chars = `${two(h24)}:${minute}`.split('');
      const total = chars.length * 5 * step + (chars.length - 1) * 1.6 * step;
      face = (
        <>
          {line(50, 15, day.slice(0, 3), { fontWeight: 700, letterSpacing: '0.3em', opacity: 0.82 })}
          {chars.flatMap((ch, c) =>
            DOTS[ch].flatMap((row, y) =>
              [0, 1, 2, 3, 4].map((x) => {
                const on = (row >> (4 - x)) & 1;
                return (
                  <circle
                    key={`${c}-${x}-${y}`}
                    cx={240 - total / 2 + c * 6.6 * step + x * step + step / 2}
                    cy={70 + y * step + step / 2}
                    r={on ? 3.3 : 2.3}
                    fill={ink}
                    opacity={on ? 1 : 0.1}
                  />
                );
              }),
            ),
          )}
          <rect x={192} y={150} width={96} height={22} rx={11} fill={ink} opacity={0.12} />
          {line(165, 11, `${date} ${month.slice(0, 3)}`, { fontWeight: 600, letterSpacing: '0.18em' })}
        </>
      );
      break;
    }
    case 'vogue_serif':
      face = (
        <>
          {line(112, 54, day, { fontFamily: 'Georgia, serif', letterSpacing: '0.1em' })}
          <rect x={154} y={130} width={172} height={1} fill={ink} opacity={0.42} />
          {line(155, 12, `${month.slice(0, 3)} ${date}, ${now.getFullYear()} · ${hour}:${minute}${suffix}`, {
            letterSpacing: '0.24em',
            opacity: 0.8,
          })}
        </>
      );
      break;
    case 'tokyo_vertical':
      face = (
        <>
          {DAYS_JP[now.getDay()].split('').map((ch, i) => (
            <text key={i} x={307} y={72 + i * 44} fontSize={32} fontWeight={600} textAnchor="middle" fill={ink}>
              {ch}
            </text>
          ))}
          <rect x={243} y={38} width={1.2} height={134} fill={ink} opacity={0.45} />
          <text x={228} y={92} fontSize={12} fontWeight={600} letterSpacing="0.2em" textAnchor="end" fill={ink} opacity={0.8}>
            {`${day.slice(0, 3)} · ${date} ${month.slice(0, 3)}`}
          </text>
          <text x={228} y={132} fontSize={32} fontWeight={600} letterSpacing="0.04em" textAnchor="end" fill={ink}>
            {`${two(h24)}:${minute}`}
          </text>
        </>
      );
      break;
    case 'words': {
      const [first, second] = timeInWords(h24, now.getMinutes());
      face = (
        <>
          {line(98, 50, first, { opacity: 0.62, letterSpacing: '-0.02em' })}
          {line(152, 50, second, { fontWeight: 700, letterSpacing: '-0.02em' })}
          {line(184, 11, `${day} ${date} ${month}`, { letterSpacing: '0.2em', opacity: 0.7 })}
        </>
      );
      break;
    }
    case 'stacked':
      face = (
        <>
          <text x={232} y={98} fontSize={104} fontWeight={800} textAnchor="end" letterSpacing="-0.04em" fill={ink}>
            {settings.use_24h ? two(h24) : two(h12)}
          </text>
          <text x={232} y={186} fontSize={104} fontWeight={800} textAnchor="end" letterSpacing="-0.04em" fill={dark ? ink : look.accent}>
            {minute}
          </text>
          <text x={256} y={98} fontSize={15} fontWeight={700} letterSpacing="0.14em" fill={ink}>
            {day}
          </text>
          <text x={256} y={122} fontSize={13} letterSpacing="0.14em" fill={ink} opacity={0.72}>
            {`${date} ${month}`}
          </text>
        </>
      );
      break;
    case 'orbit': {
      const spot = (turn: number, r: number): [number, number] => [
        240 + Math.sin(turn * Math.PI * 2) * r,
        105 - Math.cos(turn * Math.PI * 2) * r,
      ];
      const [mx, my] = spot(now.getMinutes() / 60, 88);
      const [hx, hy] = spot(((h24 % 12) + now.getMinutes() / 60) / 12, 64);
      face = (
        <>
          <circle cx={240} cy={105} r={88} fill="none" stroke={ink} strokeWidth={1.2} opacity={0.32} />
          <circle cx={240} cy={105} r={64} fill="none" stroke={ink} strokeWidth={1.2} opacity={0.32} />
          <circle cx={mx} cy={my} r={5} fill={ink} />
          <circle cx={hx} cy={hy} r={8} fill={dark ? ink : look.accent} />
          {line(113, 27, `${hour}:${minute}`, { fontWeight: 600 })}
          {line(131, 9.5, `${day.slice(0, 3)} ${date}`, { letterSpacing: '0.18em', opacity: 0.72 })}
        </>
      );
      break;
    }
    case 'hairline':
      face = (
        <>
          {line(124, 104, `${hour}:${minute}`, { fontWeight: 300, letterSpacing: '-0.03em' })}
          <rect x={120} y={147} width={240} height={1} fill={ink} opacity={0.4} />
          {line(172, 12, `${day}, ${date} ${month}`, { letterSpacing: '0.2em', opacity: 0.8 })}
        </>
      );
      break;
    default:
      face = (
        <>
          <mask id={cuts}>
            <rect width={480} height={210} fill="#fff" />
            <rect x={0} y={84} width={480} height={3.5} fill="#000" />
          </mask>
          <g mask={`url(#${cuts})`}>
            {line(104, 50, day, { fontWeight: 800, letterSpacing: '0.26em' })}
          </g>
          {line(138, 13, `${date} ${month}, ${now.getFullYear()}.`, {
            fontWeight: 500,
            letterSpacing: '0.28em',
            opacity: 0.88,
          })}
          {line(163, 12, `- ${hour}:${minute}${suffix} -`, { letterSpacing: '0.22em', opacity: 0.78 })}
        </>
      );
  }

  return (
    <g transform={scale === 1 ? undefined : `translate(240 105) scale(${scale}) translate(-240 -105)`}>
      {face}
    </g>
  );
};
