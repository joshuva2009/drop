import React from 'react';

interface PackArtworkProps {
  slug: string;
  className?: string;
  animated?: boolean;
}

export const PackArtwork: React.FC<PackArtworkProps> = ({
  slug,
  className = '',
  animated = false,
}) => {
  switch (slug) {
    case 'solitude':
      return (
        <div
          className={`relative overflow-hidden bg-[#070709] ${className}`}
          style={{
            backgroundImage:
              'radial-gradient(110% 85% at 72% 28%, rgba(255,255,255,0.13) 0%, rgba(161,161,170,0.05) 36%, rgba(7,7,9,0.96) 76%)',
          }}
        >
          <div
            className={`absolute inset-x-0 bottom-0 h-[44%] bg-gradient-to-t from-[#050507] via-[#0A0A0E]/85 to-transparent ${
              animated ? 'transition-transform duration-700 group-hover:scale-105' : ''
            }`}
          />
          <svg
            viewBox="0 0 800 450"
            preserveAspectRatio="xMidYMid slice"
            className="absolute inset-0 h-full w-full opacity-90"
          >
            <defs>
              <linearGradient id="sol-beam" x1="0%" y1="0%" x2="100%" y2="100%">
                <stop offset="0%" stopColor="#FFFFFF" stopOpacity="0.16" />
                <stop offset="100%" stopColor="#FFFFFF" stopOpacity="0" />
              </linearGradient>
              <linearGradient id="sol-horizon" x1="0%" y1="0%" x2="0%" y2="100%">
                <stop offset="0%" stopColor="#1E1E24" stopOpacity="0.9" />
                <stop offset="100%" stopColor="#070709" stopOpacity="1" />
              </linearGradient>
            </defs>
            <polygon points="480,0 740,0 440,450 220,450" fill="url(#sol-beam)" />
            <rect x="0" y="295" width="800" height="155" fill="url(#sol-horizon)" />
            <line x1="0" y1="295" x2="800" y2="295" stroke="rgba(255,255,255,0.14)" strokeWidth="1" />
            <rect x="520" y="135" width="76" height="160" fill="#0B0B0F" stroke="rgba(255,255,255,0.08)" />
          </svg>
        </div>
      );

    case 'quietude':
      return (
        <div
          className={`relative overflow-hidden bg-[#090A0D] ${className}`}
          style={{
            backgroundImage:
              'radial-gradient(90% 80% at 30% 25%, rgba(212,212,216,0.12) 0%, rgba(15,15,20,0.95) 75%)',
          }}
        >
          <svg
            viewBox="0 0 800 450"
            preserveAspectRatio="xMidYMid slice"
            className="absolute inset-0 h-full w-full"
          >
            <defs>
              <linearGradient id="qui-col" x1="0" y1="0" x2="0" y2="1">
                <stop offset="0%" stopColor="#FFFFFF" stopOpacity="0.14" />
                <stop offset="100%" stopColor="#090A0D" stopOpacity="0.1" />
              </linearGradient>
            </defs>
            <rect x="130" y="40" width="90" height="370" fill="url(#qui-col)" />
            <rect x="260" y="80" width="120" height="330" fill="rgba(255,255,255,0.03)" stroke="rgba(255,255,255,0.07)" />
            <rect x="430" y="110" width="180" height="300" fill="rgba(255,255,255,0.025)" />
            <circle cx="560" cy="140" r="90" fill="rgba(255,255,255,0.04)" />
          </svg>
        </div>
      );

    case 'obsidian-rain':
      return (
        <div
          className={`relative overflow-hidden bg-[#07080B] ${className}`}
          style={{
            backgroundImage:
              'linear-gradient(155deg, #15161B 0%, #09090D 52%, #060608 100%)',
          }}
        >
          <svg
            viewBox="0 0 800 450"
            preserveAspectRatio="xMidYMid slice"
            className="absolute inset-0 h-full w-full opacity-80"
          >
            {[90, 175, 240, 330, 415, 510, 620, 710].map((x, idx) => (
              <line
                key={x}
                x1={x}
                y1={(idx % 3) * 35}
                x2={x - 18}
                y2={310 + (idx % 4) * 32}
                stroke="rgba(255,255,255,0.12)"
                strokeWidth={idx % 2 === 0 ? '1' : '1.5'}
              />
            ))}
            <ellipse cx="400" cy="390" rx="280" ry="38" fill="rgba(255,255,255,0.04)" />
          </svg>
        </div>
      );

    case 'monolith':
      return (
        <div
          className={`relative overflow-hidden bg-[#08080A] ${className}`}
          style={{
            backgroundImage:
              'radial-gradient(80% 70% at 50% 35%, rgba(255,255,255,0.09) 0%, #070709 80%)',
          }}
        >
          <svg
            viewBox="0 0 800 450"
            preserveAspectRatio="xMidYMid slice"
            className="absolute inset-0 h-full w-full"
          >
            <rect
              x="325"
              y="70"
              width="150"
              height="310"
              fill="#0E0E12"
              stroke="rgba(255,255,255,0.15)"
              strokeWidth="1"
            />
            <line x1="200" y1="380" x2="600" y2="380" stroke="rgba(255,255,255,0.18)" />
            <rect x="360" y="130" width="80" height="1" fill="rgba(255,255,255,0.35)" />
          </svg>
        </div>
      );

    case 'kinetic-04':
      return (
        <div
          className={`relative overflow-hidden bg-[#0C0D10] ${className}`}
          style={{
            backgroundImage:
              'radial-gradient(90% 80% at 68% 35%, rgba(210,243,69,0.12) 0%, rgba(21,21,24,0.95) 55%, #070709 100%)',
          }}
        >
          <svg
            viewBox="0 0 800 450"
            preserveAspectRatio="xMidYMid slice"
            className="absolute inset-0 h-full w-full"
          >
            <circle
              cx="530"
              cy="225"
              r="142"
              fill="none"
              stroke="rgba(243,242,236,0.16)"
              strokeWidth="1.5"
            />
            <circle
              cx="530"
              cy="225"
              r="96"
              fill="#151518"
              stroke="rgba(210,243,69,0.55)"
              strokeWidth="2"
              strokeDasharray="8 10"
            />
            <rect
              x="110"
              y="165"
              width="210"
              height="120"
              rx="60"
              fill="rgba(243,242,236,0.06)"
              stroke="rgba(243,242,236,0.18)"
            />
            <circle cx="170" cy="225" r="22" fill="#D2F345" fillOpacity="0.82" />
          </svg>
        </div>
      );

    case 'pulse-02':
    default:
      return (
        <div
          className={`relative overflow-hidden bg-[#0A0D0D] ${className}`}
          style={{
            backgroundImage:
              'radial-gradient(85% 85% at 34% 40%, rgba(95,227,179,0.13) 0%, rgba(16,20,21,0.94) 56%, #070709 100%)',
          }}
        >
          <svg
            viewBox="0 0 800 450"
            preserveAspectRatio="xMidYMid slice"
            className="absolute inset-0 h-full w-full"
          >
            {[0, 1, 2, 3, 4].map((i) => (
              <path
                key={i}
                d={`M 0 ${160 + i * 32} Q 220 ${120 + i * 24}, 420 ${185 + i * 20} T 800 ${150 + i * 26}`}
                fill="none"
                stroke={i === 2 ? 'rgba(95,227,179,0.45)' : 'rgba(255,255,255,0.1)'}
                strokeWidth={i === 2 ? '2' : '1'}
              />
            ))}
          </svg>
        </div>
      );
  }
};
