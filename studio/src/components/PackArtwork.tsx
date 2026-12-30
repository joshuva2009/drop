import React from 'react';
import kinetic from '../assets/wallpapers/kinetic.jpg';
import monolith from '../assets/wallpapers/monolith.jpg';
import obsidian from '../assets/wallpapers/obsidian.jpg';
import pulse from '../assets/wallpapers/pulse.jpg';
import quietude from '../assets/wallpapers/quietude.jpg';
import solitude from '../assets/wallpapers/solitude.jpg';

const ART: Record<string, string> = {
  solitude,
  quietude,
  'obsidian-rain': obsidian,
  monolith,
  'kinetic-04': kinetic,
  'pulse-02': pulse,
};

/** Cover picture for a setup pack. Decorative: the pack's name is always shown next to it. */
export const PackArtwork: React.FC<{ slug: string; className?: string }> = ({
  slug,
  className = '',
}) => (
  <img
    src={ART[slug] ?? pulse}
    alt=""
    draggable={false}
    className={`block object-cover ${className}`}
  />
);
