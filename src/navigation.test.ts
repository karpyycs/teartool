import test from 'node:test';
import assert from 'node:assert/strict';
import {
  NAV_ITEM_GAP,
  NAV_ITEM_HEIGHT,
  computeLiquidIndicatorMetrics,
  getNavIndex,
} from './navigation';

test('getNavIndex maps each navigation section to its ordered slot', () => {
  assert.equal(getNavIndex('home'), 0);
  assert.equal(getNavIndex('general'), 1);
  assert.equal(getNavIndex('debloating'), 2);
  assert.equal(getNavIndex('networking'), 3);
  assert.equal(getNavIndex('services'), 4);
});

test('computeLiquidIndicatorMetrics computes exact vertical offset and liquid stretch', () => {
  const step = NAV_ITEM_HEIGHT + NAV_ITEM_GAP;

  const same = computeLiquidIndicatorMetrics('home', 'home');
  assert.equal(same.offsetY, 0);
  assert.equal(same.travelSteps, 0);
  assert.equal(same.stretchY, 1);

  const adjacent = computeLiquidIndicatorMetrics('home', 'general');
  assert.equal(adjacent.offsetY, step);
  assert.equal(adjacent.travelSteps, 1);
  assert.ok(adjacent.stretchY > 1.04 && adjacent.stretchY < 1.1);

  const far = computeLiquidIndicatorMetrics('home', 'services');
  assert.equal(far.offsetY, step * 4);
  assert.equal(far.travelSteps, 4);
  assert.ok(far.stretchY > adjacent.stretchY);
  assert.ok(far.durationMs > adjacent.durationMs);
});
