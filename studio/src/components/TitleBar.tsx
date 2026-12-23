import React from 'react';
import { Minus, Square, X } from 'lucide-react';
import { NAV_ITEMS } from '../lib/settingsIndex';
import {
  closeStudioWindow,
  minimizeStudioWindow,
  toggleMaximizeStudioWindow,
} from '../lib/tauriBridge';
import { useDropStore } from '../store/useDropStore';

export const TitleBar: React.FC = () => {
  const activeTab = useDropStore((s) => s.activeTab);
  const current = NAV_ITEMS.find((n) => n.id === activeTab);

  return (
    <div className="flex h-9 w-full shrink-0 select-none">
      {/* Left sidebar-matched header */}
      <div
        data-tauri-drag-region
        className="flex h-full w-[228px] shrink-0 items-center gap-2.5 border-r border-b border-white/[0.07] bg-[#0D0D10] px-4"
      >
        <svg
          width="15"
          height="15"
          viewBox="0 0 24 24"
          fill="none"
          className="shrink-0 text-[#F4F4F5]"
          aria-hidden="true"
        >
          <rect
            x="2.5"
            y="4.5"
            width="19"
            height="15"
            rx="4.5"
            stroke="currentColor"
            strokeWidth="1.75"
          />
          <rect x="8.5" y="4.5" width="7" height="3.2" rx="1.6" fill="currentColor" />
        </svg>
        <span className="text-[13px] font-semibold tracking-[-0.01em] text-[#F4F4F5]">
          Drop
        </span>
      </div>

      {/* Main canvas top strip */}
      <div
        data-tauri-drag-region
        className="flex flex-1 items-center justify-between border-b border-white/[0.07] bg-[#09090B] pl-6 pr-2"
      >
        <span
          data-tauri-drag-region
          className="text-[12px] font-medium text-[#686870]"
        >
          {current?.label ?? 'Drop'}
        </span>

        <div className="flex items-center gap-0.5">
          <button
            type="button"
            onClick={() => void minimizeStudioWindow()}
            className="flex h-7 w-8 items-center justify-center rounded-md text-[#8E8E96] transition hover:bg-white/[0.06] hover:text-[#F4F4F5]"
            aria-label="Minimize"
          >
            <Minus className="h-3.5 w-3.5" />
          </button>
          <button
            type="button"
            onClick={() => void toggleMaximizeStudioWindow()}
            className="flex h-7 w-8 items-center justify-center rounded-md text-[#8E8E96] transition hover:bg-white/[0.06] hover:text-[#F4F4F5]"
            aria-label="Maximize"
          >
            <Square className="h-2.5 w-2.5" />
          </button>
          <button
            type="button"
            onClick={() => void closeStudioWindow()}
            className="flex h-7 w-8 items-center justify-center rounded-md text-[#8E8E96] transition hover:bg-red-500/20 hover:text-red-300"
            aria-label="Close"
          >
            <X className="h-3.5 w-3.5" />
          </button>
        </div>
      </div>
    </div>
  );
};
