export type AppCategory = 'desktop' | 'store';

export interface InstalledApp {
  id: string;
  name: string;
  version: string;
  category: AppCategory;
  /** Size in megabytes, or null when Windows reports N/A */
  sizeMb: number | null;
  installedOn: string | null;
  /** Safe-to-remove Windows bloatware flagged by Auto Debloat */
  recommendedBloat?: boolean;
  /** Short 1-2 character monogram or named glyph */
  glyph:
    | '7z'
    | 'brave'
    | 'cs2'
    | 'git'
    | 'obs'
    | 'discord'
    | 'spotify'
    | 'steam'
    | 'onedrive'
    | 'xbox'
    | 'copilot'
    | 'clipchamp'
    | 'weather'
    | 'teams'
    | 'solitaire'
    | 'mail'
    | 'news'
    | 'phone'
    | 'monogram';
  monogram?: string;
  tint: string;
}

export const INITIAL_INSTALLED_APPS: readonly InstalledApp[] = [
  { id: '7zip', name: '7-Zip', version: '26.06', category: 'desktop', sizeMb: 5.6, installedOn: '2026-08-19', glyph: '7z', tint: '#D4D4D8' },
  { id: 'blender', name: 'Blender', version: '5.2.0', category: 'desktop', sizeMb: 1187.4, installedOn: '2026-10-05', glyph: 'monogram', monogram: 'B', tint: '#D4D4D8' },
  { id: 'discord', name: 'Discord', version: '1.0.9210', category: 'desktop', sizeMb: 398.2, installedOn: '2026-09-02', glyph: 'discord', tint: '#D4D4D8' },
  { id: 'epic-games', name: 'Epic Games Launcher', version: '18.9.1', category: 'desktop', sizeMb: 912.7, installedOn: '2026-09-14', glyph: 'monogram', monogram: 'E', tint: '#D4D4D8' },
  { id: 'chrome', name: 'Google Chrome', version: '147.0.7702.61', category: 'desktop', sizeMb: 684.3, installedOn: '2026-11-18', glyph: 'monogram', monogram: 'G', tint: '#D4D4D8' },
  { id: 'onedrive', name: 'Microsoft OneDrive', version: '26.205.1020', category: 'desktop', sizeMb: 291.8, installedOn: '2026-08-12', recommendedBloat: true, glyph: 'onedrive', tint: '#D4D4D8' },
  { id: 'teams-classic', name: 'Microsoft Teams', version: '26.290.1105', category: 'desktop', sizeMb: 243.5, installedOn: '2026-08-12', recommendedBloat: true, glyph: 'teams', tint: '#D4D4D8' },
  { id: 'firefox', name: 'Mozilla Firefox', version: '147.0', category: 'desktop', sizeMb: 262.1, installedOn: '2026-10-21', glyph: 'monogram', monogram: 'M', tint: '#D4D4D8' },
  { id: 'slack', name: 'Slack', version: '4.52.128', category: 'desktop', sizeMb: 331.6, installedOn: '2026-09-30', glyph: 'monogram', monogram: 'S', tint: '#D4D4D8' },
  { id: 'spotify', name: 'Spotify', version: '1.2.88.483', category: 'desktop', sizeMb: 274.9, installedOn: '2026-09-08', glyph: 'spotify', tint: '#D4D4D8' },
  { id: 'steam', name: 'Steam', version: '2.10.91.91', category: 'desktop', sizeMb: 846, installedOn: '2026-08-20', glyph: 'steam', tint: '#D4D4D8' },
  { id: 'telegram', name: 'Telegram Desktop', version: '6.7.2', category: 'desktop', sizeMb: 187.3, installedOn: '2026-10-11', glyph: 'monogram', monogram: 'T', tint: '#D4D4D8' },
  { id: 'vscode', name: 'Visual Studio Code', version: '1.121.0', category: 'desktop', sizeMb: 428.6, installedOn: '2026-11-06', glyph: 'monogram', monogram: 'V', tint: '#D4D4D8' },
  { id: 'zoom', name: 'Zoom Workplace', version: '6.9.5', category: 'desktop', sizeMb: 352.4, installedOn: '2026-09-25', glyph: 'monogram', monogram: 'Z', tint: '#D4D4D8' },
  { id: 'disney-plus', name: 'Disney+', version: '1.62.4.0', category: 'store', sizeMb: 74.6, installedOn: '2026-08-12', recommendedBloat: true, glyph: 'monogram', monogram: 'D', tint: '#D4D4D8' },
  { id: 'instagram', name: 'Instagram', version: '42.0.31.0', category: 'store', sizeMb: 58.3, installedOn: '2026-08-12', recommendedBloat: true, glyph: 'monogram', monogram: 'I', tint: '#D4D4D8' },
  { id: 'linkedin', name: 'LinkedIn', version: '3.0.44.0', category: 'store', sizeMb: 21.7, installedOn: '2026-08-12', recommendedBloat: true, glyph: 'monogram', monogram: 'L', tint: '#D4D4D8' },
  { id: 'microsoft-365', name: 'Microsoft 365', version: '18.2610.1201.0', category: 'store', sizeMb: 96.8, installedOn: '2026-08-12', recommendedBloat: true, glyph: 'monogram', monogram: 'M', tint: '#D4D4D8' },
  { id: 'bing', name: 'Microsoft Bing', version: '1.1.40.0', category: 'store', sizeMb: 33.9, installedOn: '2026-08-12', recommendedBloat: true, glyph: 'monogram', monogram: 'M', tint: '#D4D4D8' },
  { id: 'copilot', name: 'Microsoft Copilot', version: '1.26101.52.0', category: 'store', sizeMb: 128.2, installedOn: '2026-08-12', recommendedBloat: true, glyph: 'copilot', tint: '#D4D4D8' },
  { id: 'netflix', name: 'Netflix', version: '7.2.0.0', category: 'store', sizeMb: 41.5, installedOn: '2026-09-17', glyph: 'monogram', monogram: 'N', tint: '#D4D4D8' },
  { id: 'onenote', name: 'OneNote', version: '16.0.19328.0', category: 'store', sizeMb: 164, installedOn: '2026-08-12', recommendedBloat: true, glyph: 'monogram', monogram: 'O', tint: '#D4D4D8' },
  { id: 'outlook', name: 'Outlook', version: '1.2026.1104.0', category: 'store', sizeMb: 212.6, installedOn: '2026-08-12', recommendedBloat: true, glyph: 'monogram', monogram: 'O', tint: '#D4D4D8' },
  { id: 'power-automate', name: 'Power Automate', version: '11.2610.180.0', category: 'store', sizeMb: 405.3, installedOn: '2026-08-12', recommendedBloat: true, glyph: 'monogram', monogram: 'P', tint: '#D4D4D8' },
  { id: 'tiktok', name: 'TikTok', version: '2.9.6.0', category: 'store', sizeMb: 63.2, installedOn: '2026-08-12', recommendedBloat: true, glyph: 'monogram', monogram: 'T', tint: '#D4D4D8' },
  { id: 'whatsapp', name: 'WhatsApp', version: '2.2645.3.0', category: 'store', sizeMb: 176.4, installedOn: '2026-10-02', glyph: 'monogram', monogram: 'W', tint: '#D4D4D8' },
  { id: 'xbox', name: 'Xbox', version: '2611.1001.14.0', category: 'store', sizeMb: 238.1, installedOn: '2026-08-12', recommendedBloat: true, glyph: 'xbox', tint: '#D4D4D8' },
];

export function formatAppSize(sizeMb: number | null): string {
  if (sizeMb === null) return 'N/A';
  if (sizeMb >= 1024) {
    return `${(sizeMb / 1024).toFixed(2)} GB`;
  }
  return `${sizeMb.toFixed(2)} MB`;
}
