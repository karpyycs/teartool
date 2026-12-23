import test from 'node:test';
import assert from 'node:assert/strict';
import {
  HISTORY_LENGTH,
  buildPolylinePaths,
  buildSparklinePaths,
  createInitialTelemetry,
  formatTemp,
  getOverallThermalLevel,
  getThermalLevel,
  stepTelemetry,
} from './telemetry';

test('formatTemp formats Celsius and Fahrenheit accurately', () => {
  assert.equal(formatTemp(50, 'C'), '50°C');
  assert.equal(formatTemp(50, 'F'), '122°F');
  assert.equal(formatTemp(0, 'F'), '32°F');
});

test('getThermalLevel classifies nominal, warm, and elevated thresholds', () => {
  assert.equal(getThermalLevel(54), 'Nominal');
  assert.equal(getThermalLevel(66), 'Warm');
  assert.equal(getThermalLevel(79), 'Warm');
  assert.equal(getThermalLevel(80), 'Elevated');
});

test('stepTelemetry preserves history length and valid bounds', () => {
  let state = createInitialTelemetry();
  let seed = 0.25;
  const deterministicRng = () => {
    seed = (seed * 1664525 + 1013904223) % 1;
    return Math.abs(seed);
  };

  for (let i = 0; i < 30; i++) {
    state = stepTelemetry(state, deterministicRng);
    assert.equal(state.cpuHistory.length, HISTORY_LENGTH);
    assert.equal(state.gpuHistory.length, HISTORY_LENGTH);
    assert.equal(state.ramHistory.length, HISTORY_LENGTH);
    assert.ok(state.cpuUsage >= 0 && state.cpuUsage <= 100);
    assert.ok(state.gpuUsage >= 0 && state.gpuUsage <= 100);
    assert.ok(state.ramUsage >= 0 && state.ramUsage <= 100);
    for (const sensor of state.sensors) {
      assert.ok(sensor.celsius >= 25 && sensor.celsius <= sensor.maxCelsius);
      assert.ok(sensor.peakCelsius >= sensor.celsius);
    }
  }
  assert.ok(['Nominal', 'Warm', 'Elevated'].includes(getOverallThermalLevel(state.sensors)));
});

test('buildSparklinePaths generates valid SVG line and closed area paths', () => {
  const { linePath, areaPath } = buildSparklinePaths([20, 50, 80, 40], 180, 48);
  assert.ok(linePath.startsWith('M 0 '));
  assert.ok(linePath.includes('C '));
  assert.ok(areaPath.endsWith('Z'));
});

test('buildPolylinePaths generates sharp linear SVG segments and closed fill area', () => {
  const { linePath, areaPath } = buildPolylinePaths([0, 50, 100], 100, 50, 0);
  assert.equal(linePath, 'M 0 50 L 50 25 L 100 0');
  assert.equal(areaPath, 'M 0 50 L 50 25 L 100 0 L 100 50 L 0 50 Z');
});
