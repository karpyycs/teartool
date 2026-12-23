import test from 'node:test';
import assert from 'node:assert/strict';
import {
  UNGROUPED,
  createEmptyState,
  groupInstances,
  toggleGroup,
} from './instances';

test('ungrouped always leads even when state is empty', () => {
  const state = createEmptyState();
  const sections = groupInstances(state.instances, state.groups, state.collapsed);

  assert.equal(sections.length, 1);
  assert.equal(sections[0].name, UNGROUPED);
  assert.equal(sections[0].collapsed, false);
  assert.deepEqual(sections[0].instances, []);
});

test('toggleGroup mirrors State::toggle_group and ungrouped_toggles test', () => {
  const initial = new Set<string>();
  const collapsedOnce = toggleGroup(initial, UNGROUPED);
  assert.equal(collapsedOnce.has(UNGROUPED), true);
  assert.equal(initial.has(UNGROUPED), false);

  const expandedAgain = toggleGroup(collapsedOnce, UNGROUPED);
  assert.equal(expandedAgain.has(UNGROUPED), false);
});

test('groupInstances preserves declared group order and appends undeclared groups', () => {
  const instances = [
    { id: '1', name: 'Vanilla', group: null },
    { id: '2', name: 'Blank Group', group: '' },
    { id: '3', name: 'Beta Pack', group: 'Beta' },
    { id: '4', name: 'Alpha Pack', group: 'Alpha' },
    { id: '5', name: 'Extra Pack', group: 'Extras' },
  ];
  const groups = ['Alpha', 'EmptyGroup', 'Beta'];
  const collapsed = new Set(['Beta']);

  const sections = groupInstances(instances, groups, collapsed);

  assert.deepEqual(
    sections.map((s) => s.name),
    [UNGROUPED, 'Alpha', 'EmptyGroup', 'Beta', 'Extras'],
  );
  assert.deepEqual(
    sections[0].instances.map((i) => i.id),
    ['1', '2'],
  );
  assert.deepEqual(
    sections[1].instances.map((i) => i.id),
    ['4'],
  );
  assert.deepEqual(sections[2].instances, []);
  assert.equal(sections[3].collapsed, true);
  assert.deepEqual(
    sections[4].instances.map((i) => i.id),
    ['5'],
  );
});
