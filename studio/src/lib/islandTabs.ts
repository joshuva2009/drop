import {
  Bell,
  ArrowDownToLine,
  Camera,
  Clipboard,
  Globe,
  Headphones,
  LayoutGrid,
  Music,
  SlidersHorizontal,
  Sparkle,
  type LucideIcon,
} from 'lucide-react';

export interface IslandTabInfo {
  id: string;
  label: string;
  Icon: LucideIcon;
}

/** Ids match IslandTab in core-rs/src/island.rs. */
export const ISLAND_TABS: IslandTabInfo[] = [
  { id: 'music', label: 'Music', Icon: Music },
  { id: 'controls', label: 'Controls', Icon: SlidersHorizontal },
  { id: 'bento', label: 'Today', Icon: LayoutGrid },
  { id: 'shelf', label: 'Files', Icon: ArrowDownToLine },
  { id: 'clipboard', label: 'Clipboard', Icon: Clipboard },
  { id: 'audio', label: 'Sound', Icon: Headphones },
  { id: 'capture', label: 'Apps and capture', Icon: Camera },
  { id: 'agents', label: 'Agents', Icon: Sparkle },
  { id: 'alerts', label: 'Alerts', Icon: Bell },
  { id: 'web', label: 'Web and phone', Icon: Globe },
];

export const MAX_ISLAND_TABS = 10;
export const DEFAULT_ISLAND_TABS = ['music', 'controls', 'bento', 'shelf'];

export const MAX_TODAY_CARDS = 2;
export const DEFAULT_TODAY_CARDS = ['weather', 'calendar'];
