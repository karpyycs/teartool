export type NavSectionId =
  | 'home'
  | 'general'
  | 'debloating'
  | 'networking'
  | 'services';

export interface NavItem {
  id: NavSectionId;
  label: string;
}

export const NAV_ITEMS: readonly NavItem[] = [
  { id: 'home', label: 'Home' },
  { id: 'general', label: 'General' },
  { id: 'debloating', label: 'Debloating' },
  { id: 'networking', label: 'Networking' },
  { id: 'services', label: 'Services' },
] as const;

export const NAV_ITEM_HEIGHT = 34;
export const NAV_ITEM_GAP = 3;

export interface LiquidIndicatorMetrics {
  index: number;
  offsetY: number;
  travelSteps: number;
  stretchY: number;
  durationMs: number;
}

export function getNavIndex(id: NavSectionId): number {
  const idx = NAV_ITEMS.findIndex((item) => item.id === id);
  return idx >= 0 ? idx : 0;
}

export function computeLiquidIndicatorMetrics(
  previousId: NavSectionId,
  nextId: NavSectionId,
): LiquidIndicatorMetrics {
  const prevIndex = getNavIndex(previousId);
  const nextIndex = getNavIndex(nextId);
  const travelSteps = Math.abs(nextIndex - prevIndex);
  const offsetY = nextIndex * (NAV_ITEM_HEIGHT + NAV_ITEM_GAP);

  // Longer jumps stretch the liquid glass slightly more and take slightly longer to settle
  const stretchY = travelSteps === 0 ? 1 : Math.min(1.16, 1.04 + travelSteps * 0.03);
  const durationMs = travelSteps === 0 ? 0 : Math.min(440, 290 + travelSteps * 35);

  return {
    index: nextIndex,
    offsetY,
    travelSteps,
    stretchY,
    durationMs,
  };
}
