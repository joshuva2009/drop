import type { SetupPack, VideoQuality } from '../types/drop';

export interface SelectedVideoTier {
  url: string;
  tierLabel: string;
  filename: string;
}

export function selectPackVideoUrl(
  pack: SetupPack,
  quality: VideoQuality,
  supportedCodecs: string[],
): SelectedVideoTier {
  if (quality === 'ultra') {
    if (pack.pc_video_av1_url && supportedCodecs.includes('av01.0.12M.10')) {
      return {
        url: pack.pc_video_av1_url,
        tierLabel: '4K AV1',
        filename: `${pack.slug}_av1.mp4`,
      };
    }
    if (pack.pc_video_hevc10_url && supportedCodecs.includes('hvc1.2.4.L150.B0')) {
      return {
        url: pack.pc_video_hevc10_url,
        tierLabel: '4K HEVC10',
        filename: `${pack.slug}_hevc10.mp4`,
      };
    }
    if (pack.pc_video_ultra_url) {
      const resPrefix = pack.pc_resolution.toUpperCase().includes('1440') ? '1440P' : '4K';
      return {
        url: pack.pc_video_ultra_url,
        tierLabel: `${resPrefix} H.264`,
        filename: `${pack.slug}_ultra.mp4`,
      };
    }
  }

  const isImageUrl = /\.(jpe?g|png|webp)(\?|$)/i.test(pack.pc_video_url) || /fm=(jpg|png|webp)/i.test(pack.pc_video_url);
  return {
    url: pack.pc_video_url,
    tierLabel: isImageUrl ? '8K' : '1080P',
    filename: `${pack.slug}.${isImageUrl ? 'jpg' : 'mp4'}`,
  };
}

export function formatResolutionBadge(width?: number, height?: number): string {
  if (!width || !height || width <= 0 || height <= 0) {
    return '';
  }
  if (width >= 3840 || height >= 2160) return '4K';
  if (width >= 2560 || height >= 1440) return '1440P';
  if (width >= 1920 || height >= 1080) return '1080P';
  return `${width}×${height}`;
}
