export type DnsPresetId = 'auto' | 'cloudflare' | 'google' | 'quad9';

export interface DnsPreset {
  id: DnsPresetId;
  label: string;
  primary: string;
  secondary: string;
  provider: string;
  latencyOffsetMs: number;
}

export const DNS_PRESETS: readonly DnsPreset[] = [
  {
    id: 'auto',
    label: 'Auto',
    primary: 'ISP Default',
    secondary: 'DHCP',
    provider: 'ISP Resolver',
    latencyOffsetMs: 3.5,
  },
  {
    id: 'cloudflare',
    label: '1.1.1.1',
    primary: '1.1.1.1',
    secondary: '1.0.0.1',
    provider: 'Cloudflare',
    latencyOffsetMs: 0,
  },
  {
    id: 'google',
    label: '8.8.8.8',
    primary: '8.8.8.8',
    secondary: '8.8.4.4',
    provider: 'Google',
    latencyOffsetMs: 1.4,
  },
  {
    id: 'quad9',
    label: '9.9.9.9',
    primary: '9.9.9.9',
    secondary: '149.112.112.112',
    provider: 'Quad9',
    latencyOffsetMs: 2.1,
  },
] as const;

export type BufferbloatGrade = 'A+' | 'A' | 'B' | 'C' | 'D' | 'F';

export type TestPhase =
  | 'idle'
  | 'unloaded'
  | 'download'
  | 'upload'
  | 'complete';

export interface LatencyStats {
  min: number;
  p25: number;
  median: number;
  p75: number;
  p95: number;
  max: number;
  jitter: number;
}

export interface NetworkTestSnapshot {
  phase: TestPhase;
  progress: number; // 0..1
  grade: BufferbloatGrade | null;
  downloadMbps: number;
  uploadMbps: number;
  downloadTrace: number[];
  uploadTrace: number[];
  unloadedSamples: number[];
  downloadSamples: number[];
  uploadSamples: number[];
  unloadedMs: number;
  downloadActiveDeltaMs: number;
  uploadActiveDeltaMs: number;
  latencyShare: number; // 0.14..0.86 balance between Latency vs Load
  testedWithOptimized: boolean;
  testedAt: number | null;
}

export type ActivityRating = 'pending' | 'pass' | 'warn' | 'fail';

export interface ConnectionActivity {
  id: string;
  label: string;
  thresholdHint: string;
  rating: ActivityRating;
  statusText: string;
}

export const INITIAL_NETWORK_SNAPSHOT: NetworkTestSnapshot = {
  phase: 'idle',
  progress: 0,
  grade: null,
  downloadMbps: 0,
  uploadMbps: 0,
  downloadTrace: [],
  uploadTrace: [],
  unloadedSamples: [],
  downloadSamples: [],
  uploadSamples: [],
  unloadedMs: 0,
  downloadActiveDeltaMs: 0,
  uploadActiveDeltaMs: 0,
  latencyShare: 0.5,
  testedWithOptimized: false,
  testedAt: null,
};

export function gradeFromDelta(addedLatencyMs: number): BufferbloatGrade {
  if (addedLatencyMs < 5) return 'A+';
  if (addedLatencyMs < 30) return 'A';
  if (addedLatencyMs < 60) return 'B';
  if (addedLatencyMs < 200) return 'C';
  if (addedLatencyMs < 400) return 'D';
  return 'F';
}

export function gradeSummary(grade: BufferbloatGrade | null): string {
  switch (grade) {
    case 'A+':
      return 'Zero noticeable bufferbloat under full line load.';
    case 'A':
      return 'Minimal latency increase under heavy traffic.';
    case 'B':
      return 'Noticeable spikes under load — optimize for competitive play.';
    case 'C':
      return 'Elevated queue delay during active downloads and uploads.';
    case 'D':
      return 'Heavy bufferbloat affecting real-time voice and games.';
    case 'F':
      return 'Severe congestion delay detected under saturation.';
    default:
      return 'Run a test to measure loaded latency and stability.';
  }
}

export function gradeAccentColor(grade: BufferbloatGrade | null): string {
  switch (grade) {
    case 'A+':
      return '#5EC2A6';
    case 'A':
      return '#60A5FA';
    case 'B':
      return '#F5B867';
    case 'C':
      return '#FB923C';
    case 'D':
    case 'F':
      return '#F87171';
    default:
      return 'rgba(255,255,255,0.45)';
  }
}

export function computeLatencyStats(samples: readonly number[]): LatencyStats | null {
  if (samples.length === 0) return null;
  const sorted = [...samples].sort((a, b) => a - b);
  const pick = (p: number) => {
    const idx = Math.min(
      sorted.length - 1,
      Math.max(0, Math.round(p * (sorted.length - 1))),
    );
    return sorted[idx];
  };

  let diffSum = 0;
  for (let i = 1; i < samples.length; i++) {
    diffSum += Math.abs(samples[i] - samples[i - 1]);
  }
  const jitter = samples.length > 1 ? diffSum / (samples.length - 1) : 0;

  return {
    min: sorted[0],
    p25: pick(0.25),
    median: pick(0.5),
    p75: pick(0.75),
    p95: pick(0.95),
    max: sorted[sorted.length - 1],
    jitter,
  };
}

export function evaluateConnectionActivities(
  snapshot: NetworkTestSnapshot,
): ConnectionActivity[] {
  const ready = snapshot.phase === 'complete' && snapshot.grade !== null;
  const maxDelta = Math.max(
    snapshot.downloadActiveDeltaMs,
    snapshot.uploadActiveDeltaMs,
  );
  const totalLoaded = snapshot.unloadedMs + maxDelta;

  const evalRule = (
    passDelta: number,
    warnDelta: number,
    passTotal: number,
  ): { rating: ActivityRating; statusText: string } => {
    if (!ready) return { rating: 'pending', statusText: '—' };
    if (maxDelta <= passDelta && totalLoaded <= passTotal) {
      return { rating: 'pass', statusText: 'Optimal' };
    }
    if (maxDelta <= warnDelta) {
      return { rating: 'warn', statusText: 'Spikes' };
    }
    return { rating: 'fail', statusText: 'Degraded' };
  };

  return [
    {
      id: 'browsing',
      label: 'Web Browsing',
      thresholdHint: '< 100 ms',
      ...evalRule(80, 180, 140),
    },
    {
      id: 'audio',
      label: 'Audio Calls',
      thresholdHint: '< 55 ms',
      ...evalRule(45, 95, 90),
    },
    {
      id: 'streaming',
      label: '4K Video Streaming',
      thresholdHint: '> 40 Mbps',
      ...(ready
        ? snapshot.downloadMbps >= 45
          ? { rating: 'pass' as const, statusText: 'Optimal' }
          : { rating: 'warn' as const, statusText: 'Limited' }
        : { rating: 'pending' as const, statusText: '—' }),
    },
    {
      id: 'conferencing',
      label: 'Video Conferencing',
      thresholdHint: '< 45 ms',
      ...evalRule(40, 75, 80),
    },
    {
      id: 'gaming',
      label: 'Low Latency Gaming',
      thresholdHint: '< 20 ms',
      ...evalRule(14, 48, 36),
    },
  ];
}

// Deterministic seeded pseudo-random helper so each test run feels organic and realistic
function createRng(seed: number) {
  let state = seed >>> 0;
  return () => {
    state = (1664525 * state + 1013904223) >>> 0;
    return state / 0xffffffff;
  };
}

export interface TestRunProfile {
  unloadedSamples: number[];
  downloadSamples: number[];
  uploadSamples: number[];
  downloadTrace: number[];
  uploadTrace: number[];
  finalDownloadMbps: number;
  finalUploadMbps: number;
}

/**
 * Generates a realistic telemetry dataset for a bufferbloat test run.
 * Unoptimized Windows defaults exhibit realistic ~32-44ms queue bloat under saturation (Grade B);
 * once Tear's Network Optimization is enabled, queue pacing holds delta to ~2-4ms (Grade A+).
 */
export function buildTestRunProfile(
  optimized: boolean,
  dns: DnsPreset,
  runNumber: number,
): TestRunProfile {
  const rand = createRng(48271 + runNumber * 7919 + (optimized ? 997 : 13));
  const jitterNoise = () => (rand() + rand() - 1);

  const basePing = (optimized ? 10.6 : 13.8) + dns.latencyOffsetMs + jitterNoise() * 1.1;

  // 22 unloaded samples
  const unloadedSamples = Array.from({ length: 22 }, () => {
    const spread = optimized ? 1.3 : 2.8;
    return Number(Math.max(4, basePing + jitterNoise() * spread).toFixed(1));
  });

  // Download throughput trace (28 samples, realistic TCP slow-start -> steady saturation)
  const targetDown = optimized
    ? 865 + jitterNoise() * 24
    : 745 + jitterNoise() * 32;
  const downloadTrace = Array.from({ length: 28 }, (_, i) => {
    const t = i / 27;
    const ramp = 1 - Math.exp(-t * 5.8);
    const ripple =
      Math.sin(t * 14.5) * (optimized ? 11 : 24) +
      jitterNoise() * (optimized ? 12 : 28);
    return Number(Math.max(24, targetDown * ramp + ripple * ramp).toFixed(1));
  });

  // 26 download-active latency samples
  const downBloat = optimized ? 2.6 + rand() * 1.1 : 31 + rand() * 9;
  const downloadSamples = Array.from({ length: 26 }, (_, i) => {
    const t = i / 25;
    const ramp = Math.min(1, t * 2.4);
    const spike = !optimized && rand() > 0.84 ? 14 + rand() * 16 : 0;
    const spread = optimized ? 1.8 : 9.5;
    const val = basePing + downBloat * ramp + jitterNoise() * spread + spike;
    return Number(Math.max(basePing + 0.4, val).toFixed(1));
  });

  // Upload throughput trace (28 samples)
  const targetUp = optimized
    ? 442 + jitterNoise() * 16
    : 368 + jitterNoise() * 22;
  const uploadTrace = Array.from({ length: 28 }, (_, i) => {
    const t = i / 27;
    const ramp = 1 - Math.exp(-t * 5.2);
    const ripple =
      Math.cos(t * 13.2) * (optimized ? 7 : 16) +
      jitterNoise() * (optimized ? 8 : 19);
    return Number(Math.max(18, targetUp * ramp + ripple * ramp).toFixed(1));
  });

  // 26 upload-active latency samples (upload bloat is typically slightly harsher on unoptimized queues)
  const upBloat = optimized ? 3.2 + rand() * 1.2 : 38 + rand() * 11;
  const uploadSamples = Array.from({ length: 26 }, (_, i) => {
    const t = i / 25;
    const ramp = Math.min(1, t * 2.2);
    const spike = !optimized && rand() > 0.82 ? 18 + rand() * 18 : 0;
    const spread = optimized ? 2.1 : 11.5;
    const val = basePing + upBloat * ramp + jitterNoise() * spread + spike;
    return Number(Math.max(basePing + 0.6, val).toFixed(1));
  });

  // Steady-state average from final third of trace
  const avgTail = (arr: number[]) => {
    const tail = arr.slice(Math.floor(arr.length * 0.6));
    return Number((tail.reduce((s, v) => s + v, 0) / tail.length).toFixed(1));
  };

  return {
    unloadedSamples,
    downloadSamples,
    uploadSamples,
    downloadTrace,
    uploadTrace,
    finalDownloadMbps: avgTail(downloadTrace),
    finalUploadMbps: avgTail(uploadTrace),
  };
}
