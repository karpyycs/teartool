export const UNGROUPED = 'Ungrouped';

export const WINDOW_SIZE = { width: 900, height: 680 } as const;
export const WINDOW_RADIUS = 14;
export const TITLEBAR_HEIGHT = 36;
export const GLASS_PANEL_WIDTH = 220;

export interface Instance {
  id: string;
  name: string;
  group?: string | null;
}

export interface GroupSection {
  name: string;
  collapsed: boolean;
  instances: Instance[];
}

export interface TearState {
  instances: Instance[];
  groups: string[];
  collapsed: ReadonlySet<string>;
}

export function createEmptyState(): TearState {
  return {
    instances: [],
    groups: [],
    collapsed: new Set<string>(),
  };
}

export function toggleGroup(collapsed: ReadonlySet<string>, name: string): Set<string> {
  const next = new Set(collapsed);
  if (!next.delete(name)) {
    next.add(name);
  }
  return next;
}

// Mirrors Prism Launcher's instgroups.json model: "Ungrouped" always leads, followed by named groups.
export function groupInstances(
  instances: readonly Instance[],
  groups: readonly string[],
  collapsed: ReadonlySet<string>,
): GroupSection[] {
  const ungrouped: Instance[] = [];
  const order: string[] = [...groups];
  const grouped = new Map<string, Instance[]>();

  for (const inst of instances) {
    const groupName = inst.group && inst.group.length > 0 ? inst.group : null;
    if (groupName === null) {
      ungrouped.push(inst);
    } else {
      if (!order.includes(groupName)) {
        order.push(groupName);
      }
      const list = grouped.get(groupName);
      if (list) {
        list.push(inst);
      } else {
        grouped.set(groupName, [inst]);
      }
    }
  }

  const sections: GroupSection[] = [
    {
      name: UNGROUPED,
      collapsed: collapsed.has(UNGROUPED),
      instances: ungrouped,
    },
  ];

  for (const name of order) {
    sections.push({
      name,
      collapsed: collapsed.has(name),
      instances: grouped.get(name) ?? [],
    });
  }

  return sections;
}
