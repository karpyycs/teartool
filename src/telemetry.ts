export type TempUnit = 'C' | 'F';
export type ThermalLevel = 'Nominal' | 'Warm' | 'Elevated';

export interface ThermalSensor {
  id: string;
  label: string;
  detail: string;
  celsius: number;
  peakCelsius: number;
  maxCelsius: number;
}

export interface TelemetrySnapshot {
  cpuUsage: number;
  cpuClockGhz: number;
  cpuHistory: number[];
  gpuUsage: number;
  gpuClockMhz: number;
  vramUsedGb: number;
  vramTotalGb: number;
  gpuHistory: number[];
  ramUsage: number;
  ramUsedGb: number;
  ramTotalGb: number;
  ramHistory: number[];
  sensors: ThermalSensor[];
}

export const HISTORY_LENGTH = 24;

function clamp(value: number, min: number, max: number): number {
  return Math.min(max, Math.max(min, value));
}

function round1(value: number): number {
  return Math.round(value * 10) / 10;
}

export function celsiusToFahrenheit(celsius: number): number {
  return (celsius * 9) / 5 + 32;
}

export function formatTemp(celsius: number, unit: TempUnit): string {
  const val = unit === 'F' ? celsiusToFahrenheit(celsius) : celsius;
  return `${Math.round(val)}°${unit}`;
}

export function getThermalLevel(celsius: number): ThermalLevel {
  if (celsius >= 80) return 'Elevated';
  if (celsius >= 66) return 'Warm';
  return 'Nominal';
}

export function getOverallThermalLevel(sensors: readonly ThermalSensor[]): ThermalLevel {
  let highest = 0;
  for (const s of sensors) {
    if (s.celsius > highest) highest = s.celsius;
  }
  return getThermalLevel(highest);
}

export function createInitialTelemetry(): TelemetrySnapshot {
  const cpuHistory = [
    18, 21, 19, 24, 27, 25, 22, 26, 31, 29, 24, 23,
    25, 28, 26, 22, 21, 25, 27, 24, 23, 26, 25, 24,
  ];
  const gpuHistory = [
    31, 33, 35, 34, 38, 41, 39, 36, 35, 37, 40, 42,
    39, 37, 36, 38, 41, 40, 38, 37, 39, 41, 39, 38,
  ];
  const ramHistory = [
    28, 28, 29, 29, 29, 29, 29, 29, 29, 29, 29, 29,
    29, 29, 29, 29, 29, 29, 29, 29, 29, 29, 29, 29,
  ];

  const ramTotalGb = 32;
  const ramUsage = ramHistory[ramHistory.length - 1];

  return {
    cpuUsage: cpuHistory[cpuHistory.length - 1],
    cpuClockGhz: 4.62,
    cpuHistory,
    gpuUsage: gpuHistory[gpuHistory.length - 1],
    gpuClockMhz: 1845,
    vramUsedGb: 3.4,
    vramTotalGb: 12,
    gpuHistory,
    ramUsage,
    ramUsedGb: 9.2,
    ramTotalGb,
    ramHistory,
    sensors: [
      {
        id: 'cpu-pkg',
        label: 'CPU Package',
        detail: 'Tctl / Tdie',
        celsius: 54,
        peakCelsius: 61,
        maxCelsius: 95,
      },
      {
        id: 'gpu-core',
        label: 'GPU Core',
        detail: 'Die sensor',
        celsius: 49,
        peakCelsius: 56,
        maxCelsius: 90,
      },
      {
        id: 'gpu-hotspot',
        label: 'GPU Hotspot',
        detail: 'Junction',
        celsius: 60,
        peakCelsius: 68,
        maxCelsius: 100,
      },
      {
        id: 'nvme-0',
        label: 'NVMe Drive',
        detail: 'Composite',
        celsius: 41,
        peakCelsius: 45,
        maxCelsius: 80,
      },
    ],
  };
}

export function stepTelemetry(
  prev: TelemetrySnapshot,
  rng: () => number = Math.random,
): TelemetrySnapshot {
  const cpuDelta = (rng() - 0.5) * 4;
  const cpuUsage = Math.round(clamp(prev.cpuUsage + cpuDelta, 6, 94));
  const cpuClockGhz = round1(clamp(3.8 + (cpuUsage / 100) * 1.35 + (rng() - 0.5) * 0.08, 3.6, 5.25));

  const gpuDelta = (rng() - 0.5) * 4;
  const gpuUsage = Math.round(clamp(prev.gpuUsage + gpuDelta, 8, 96));
  const gpuClockMhz = Math.round(clamp(1420 + (gpuUsage / 100) * 920 + (rng() - 0.5) * 25, 1200, 2550));
  const vramUsedGb = round1(clamp(prev.vramUsedGb + (rng() - 0.5) * 0.15, 1.8, prev.vramTotalGb - 0.4));

  const ramGbDelta = (rng() - 0.5) * 0.3;
  const ramUsedGb = round1(clamp(prev.ramUsedGb + ramGbDelta, 6.0, prev.ramTotalGb - 2.0));
  const ramUsage = Math.round(clamp((ramUsedGb / prev.ramTotalGb) * 100, 18, 94));

  const nextSensors = prev.sensors.map((sensor) => {
    let target = sensor.celsius;
    if (sensor.id === 'cpu-pkg') {
      target = 42 + cpuUsage * 0.44 + (rng() - 0.5) * 2.5;
    } else if (sensor.id === 'gpu-core') {
      target = 37 + gpuUsage * 0.34 + (rng() - 0.5) * 2;
    } else if (sensor.id === 'gpu-hotspot') {
      target = 45 + gpuUsage * 0.42 + (rng() - 0.5) * 2.5;
    } else {
      target = sensor.celsius + (rng() - 0.5) * 1.4;
    }
    const smoothed = sensor.celsius * 0.65 + target * 0.35;
    const celsius = Math.round(clamp(smoothed, 32, sensor.maxCelsius - 3));
    return {
      ...sensor,
      celsius,
      peakCelsius: Math.max(sensor.peakCelsius, celsius),
    };
  });

  return {
    ...prev,
    cpuUsage,
    cpuClockGhz,
    cpuHistory: [...prev.cpuHistory.slice(-(HISTORY_LENGTH - 1)), cpuUsage],
    gpuUsage,
    gpuClockMhz,
    vramUsedGb,
    gpuHistory: [...prev.gpuHistory.slice(-(HISTORY_LENGTH - 1)), gpuUsage],
    ramUsage,
    ramUsedGb,
    ramHistory: [...prev.ramHistory.slice(-(HISTORY_LENGTH - 1)), ramUsage],
    sensors: nextSensors,
  };
}

export interface SparklinePaths {
  linePath: string;
  areaPath: string;
}

export function buildSparklinePaths(
  values: readonly number[],
  width: number,
  height: number,
  paddingY = 4,
): SparklinePaths {
  if (values.length === 0) {
    return { linePath: '', areaPath: '' };
  }

  const usableHeight = Math.max(1, height - paddingY * 2);
  const stepX = values.length > 1 ? width / (values.length - 1) : 0;

  const points = values.map((raw, i) => {
    const clamped = clamp(raw, 0, 100);
    const x = round1(i * stepX);
    const y = round1(paddingY + usableHeight * (1 - clamped / 100));
    return { x, y };
  });

  if (points.length === 1) {
    const { x, y } = points[0];
    return {
      linePath: `M ${x} ${y} L ${width} ${y}`,
      areaPath: `M ${x} ${height} L ${x} ${y} L ${width} ${y} L ${width} ${height} Z`,
    };
  }

  const lineParts = [`M ${points[0].x} ${points[0].y}`];
  for (let i = 1; i < points.length; i++) {
    const prev = points[i - 1];
    const curr = points[i];
    const midX = round1((prev.x + curr.x) / 2);
    lineParts.push(`C ${midX} ${prev.y}, ${midX} ${curr.y}, ${curr.x} ${curr.y}`);
  }

  const linePath = lineParts.join(' ');
  const last = points[points.length - 1];
  const areaPath = `${linePath} L ${last.x} ${height} L ${points[0].x} ${height} Z`;

  return { linePath, areaPath };
}

// Sharp linear segments matching a Windows Task Manager-style telemetry grid graph
export function buildPolylinePaths(
  values: readonly number[],
  width: number,
  height: number,
  paddingTop = 2,
): SparklinePaths {
  if (values.length === 0) {
    return { linePath: '', areaPath: '' };
  }

  const usableHeight = Math.max(1, height - paddingTop);
  const stepX = values.length > 1 ? width / (values.length - 1) : 0;

  const points = values.map((raw, i) => {
    const clamped = clamp(raw, 0, 100);
    const x = round1(i * stepX);
    const y = round1(paddingTop + usableHeight * (1 - clamped / 100));
    return { x, y };
  });

  if (points.length === 1) {
    const { x, y } = points[0];
    return {
      linePath: `M ${x} ${y} L ${width} ${y}`,
      areaPath: `M ${x} ${height} L ${x} ${y} L ${width} ${y} L ${width} ${height} Z`,
    };
  }

  const lineParts = [`M ${points[0].x} ${points[0].y}`];
  for (let i = 1; i < points.length; i++) {
    lineParts.push(`L ${points[i].x} ${points[i].y}`);
  }

  const linePath = lineParts.join(' ');
  const last = points[points.length - 1];
  const areaPath = `${linePath} L ${last.x} ${height} L ${points[0].x} ${height} Z`;

  return { linePath, areaPath };
}
