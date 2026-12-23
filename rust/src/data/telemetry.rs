//! Live CPU, GPU, RAM, and dual thermal sensor telemetry simulation
//! ported 1:1 from `src/telemetry.ts` and `src/components/TemperatureCard.tsx`.

pub const HISTORY_LENGTH: usize = 24;
pub const STEP_DURATION_SECS: f64 = 1.6;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TempUnit {
    C,
    F,
}

#[derive(Clone, Debug)]
pub struct ThermalSensor {
    pub id: &'static str,
    pub celsius: f32,
    pub peak_celsius: f32,
    pub max_celsius: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct LiveTelemetrySample {
    pub cpu_usage: f32,
    pub gpu_usage: Option<f32>,
    pub ram_used_gb: f32,
    pub ram_total_gb: f32,
    pub ram_usage: f32,
    pub cpu_temp_c: Option<f32>,
    pub gpu_temp_c: Option<f32>,
    pub vram_used_gb: f32,
    pub vram_total_gb: f32,
}

#[derive(Clone, Debug)]
pub struct TelemetrySnapshot {
    pub cpu_usage: f32,
    pub cpu_clock_ghz: f32,
    pub cpu_history: Vec<f32>,
    pub gpu_usage: Option<f32>,
    pub vram_used_gb: f32,
    pub vram_total_gb: f32,
    pub gpu_history: Vec<f32>,
    pub ram_used_gb: f32,
    pub ram_total_gb: f32,
    pub ram_history: Vec<f32>,
    pub cpu_temp_c: Option<f32>,
    pub gpu_temp_c: Option<f32>,
    pub cpu_temp_history: Vec<f32>,
    pub gpu_temp_history: Vec<f32>,
    pub sensors: Vec<ThermalSensor>,
}

/// Deterministic LCG RNG so simulations stay smooth, lightweight, and dependency-free.
#[derive(Clone, Debug)]
pub struct SimpleRng {
    state: u32,
}

impl SimpleRng {
    pub const fn new(seed: u32) -> Self {
        Self { state: seed }
    }

    pub fn next_f32(&mut self) -> f32 {
        self.state = self.state.wrapping_mul(1664525).wrapping_add(1013904223);
        (self.state as f32) / (u32::MAX as f32)
    }
}

pub fn celsius_to_fahrenheit(c: f32) -> f32 {
    c * 9.0 / 5.0 + 32.0
}

pub fn format_temp(celsius: f32, unit: TempUnit) -> String {
    let v = match unit {
        TempUnit::C => celsius,
        TempUnit::F => celsius_to_fahrenheit(celsius),
    };
    let suffix = match unit {
        TempUnit::C => "°C",
        TempUnit::F => "°F",
    };
    format!("{}{}", v.round() as i32, suffix)
}

fn round1(v: f32) -> f32 {
    (v * 10.0).round() / 10.0
}

fn micro_sample(base_c: f32, tick: u64, seed: f32) -> f32 {
    let t = tick as f32;
    let wave = (t * 0.72 + seed).sin() * 0.72
        + (t * 1.41 + seed * 1.7).cos() * 0.44
        + (t * 2.13 + seed * 0.6).sin() * 0.22;
    base_c + wave
}

pub fn create_initial_telemetry() -> TelemetrySnapshot {
    let cpu_history = vec![
        18.0, 21.0, 19.0, 24.0, 27.0, 25.0, 22.0, 26.0, 31.0, 29.0, 24.0, 23.0,
        25.0, 28.0, 26.0, 22.0, 21.0, 25.0, 27.0, 24.0, 23.0, 26.0, 25.0, 24.0,
    ];
    let gpu_history = vec![
        31.0, 33.0, 35.0, 34.0, 38.0, 41.0, 39.0, 36.0, 35.0, 37.0, 40.0, 42.0,
        39.0, 37.0, 36.0, 38.0, 41.0, 40.0, 38.0, 37.0, 39.0, 41.0, 39.0, 38.0,
    ];
    let ram_history = vec![
        28.0, 28.0, 29.0, 29.0, 29.0, 29.0, 29.0, 29.0, 29.0, 29.0, 29.0, 29.0,
        29.0, 29.0, 29.0, 29.0, 29.0, 29.0, 29.0, 29.0, 29.0, 29.0, 29.0, 29.0,
    ];

    let cpu_offsets = [
        -1.6, -0.7, -1.2, 0.3, 1.5, 0.9, -0.3, 0.6, 2.0, 1.1, -0.4, -1.0,
        -0.1, 1.2, 0.8, -0.6, -1.1, 0.4, 1.4, 0.5, -0.3, 0.9, 0.3, 0.0,
    ];
    let gpu_offsets = [
        -1.0, -0.3, 0.8, 0.1, 1.3, 1.8, 0.9, -0.4, -0.9, 0.0, 1.1, 1.4,
        0.5, -0.3, -0.7, 0.3, 1.2, 0.8, -0.1, -0.4, 0.6, 0.9, 0.2, 0.0,
    ];

    let cpu_temp_history = cpu_offsets.iter().map(|d| 54.0 + *d).collect();
    let gpu_temp_history = gpu_offsets.iter().map(|d| 49.0 + *d).collect();

    TelemetrySnapshot {
        cpu_usage: 24.0,
        cpu_clock_ghz: 4.62,
        cpu_history,
        gpu_usage: Some(38.0),
        vram_used_gb: 3.4,
        vram_total_gb: 12.0,
        gpu_history,
        ram_used_gb: 9.2,
        ram_total_gb: 32.0,
        ram_history,
        cpu_temp_c: Some(54.0),
        gpu_temp_c: Some(49.0),
        cpu_temp_history,
        gpu_temp_history,
        sensors: vec![
            ThermalSensor {
                id: "cpu-pkg",
                celsius: 54.0,
                peak_celsius: 61.0,
                max_celsius: 95.0,
            },
            ThermalSensor {
                id: "gpu-core",
                celsius: 49.0,
                peak_celsius: 56.0,
                max_celsius: 90.0,
            },
            ThermalSensor {
                id: "gpu-hotspot",
                celsius: 60.0,
                peak_celsius: 68.0,
                max_celsius: 100.0,
            },
            ThermalSensor {
                id: "nvme-0",
                celsius: 41.0,
                peak_celsius: 45.0,
                max_celsius: 80.0,
            },
        ],
    }
}

pub fn step_telemetry(
    prev: &TelemetrySnapshot,
    tick: u64,
    rng: &mut SimpleRng,
) -> TelemetrySnapshot {
    let cpu_usage = (prev.cpu_usage + (rng.next_f32() - 0.5) * 4.0)
        .clamp(6.0, 94.0)
        .round();
    let cpu_clock_ghz = round1(
        (3.8 + (cpu_usage / 100.0) * 1.35 + (rng.next_f32() - 0.5) * 0.08).clamp(3.6, 5.25),
    );

    let gpu_usage = (prev.gpu_usage.unwrap_or(38.0) + (rng.next_f32() - 0.5) * 4.0)
        .clamp(8.0, 96.0)
        .round();
    let vram_used_gb = round1(
        (prev.vram_used_gb + (rng.next_f32() - 0.5) * 0.15).clamp(1.8, prev.vram_total_gb - 0.4),
    );

    let ram_used_gb = round1(
        (prev.ram_used_gb + (rng.next_f32() - 0.5) * 0.3).clamp(6.0, prev.ram_total_gb - 2.0),
    );
    let ram_usage = ((ram_used_gb / prev.ram_total_gb) * 100.0)
        .clamp(18.0, 94.0)
        .round();

    let next_sensors: Vec<ThermalSensor> = prev
        .sensors
        .iter()
        .map(|s| {
            let target = match s.id {
                "cpu-pkg" => 42.0 + cpu_usage * 0.44 + (rng.next_f32() - 0.5) * 2.5,
                "gpu-core" => 37.0 + gpu_usage * 0.34 + (rng.next_f32() - 0.5) * 2.0,
                "gpu-hotspot" => 45.0 + gpu_usage * 0.42 + (rng.next_f32() - 0.5) * 2.5,
                _ => s.celsius + (rng.next_f32() - 0.5) * 1.4,
            };
            let celsius = (s.celsius * 0.65 + target * 0.35)
                .clamp(32.0, s.max_celsius - 3.0)
                .round();
            ThermalSensor {
                id: s.id,
                celsius,
                peak_celsius: s.peak_celsius.max(celsius),
                max_celsius: s.max_celsius,
            }
        })
        .collect();

    let push_ring = |hist: &[f32], val: f32| -> Vec<f32> {
        let mut v = Vec::with_capacity(HISTORY_LENGTH);
        let start = hist.len().saturating_sub(HISTORY_LENGTH - 1);
        v.extend_from_slice(&hist[start..]);
        v.push(val);
        v
    };

    let cpu_c = next_sensors[0].celsius;
    let gpu_c = next_sensors[1].celsius;

    TelemetrySnapshot {
        cpu_usage,
        cpu_clock_ghz,
        cpu_history: push_ring(&prev.cpu_history, cpu_usage),
        gpu_usage: Some(gpu_usage),
        vram_used_gb,
        vram_total_gb: prev.vram_total_gb,
        gpu_history: push_ring(&prev.gpu_history, gpu_usage),
        ram_used_gb,
        ram_total_gb: prev.ram_total_gb,
        ram_history: push_ring(&prev.ram_history, ram_usage),
        cpu_temp_c: Some(cpu_c),
        gpu_temp_c: Some(gpu_c),
        cpu_temp_history: push_ring(&prev.cpu_temp_history, micro_sample(cpu_c, tick, 0.8)),
        gpu_temp_history: push_ring(&prev.gpu_temp_history, micro_sample(gpu_c, tick, 2.9)),
        sensors: next_sensors,
    }
}

impl TelemetrySnapshot {
    /// True when every value Home shows is unchanged in `sample`.
    pub fn matches_sample(&self, sample: &LiveTelemetrySample) -> bool {
        self.cpu_usage == sample.cpu_usage
            && self.ram_used_gb == sample.ram_used_gb
            && self.gpu_usage == sample.gpu_usage
            && self.cpu_temp_c == sample.cpu_temp_c
            && self.gpu_temp_c == sample.gpu_temp_c
    }
}

pub fn snapshot_from_first_sample(sample: LiveTelemetrySample) -> TelemetrySnapshot {
    let cpu_history = vec![sample.cpu_usage; HISTORY_LENGTH];
    let gpu_history = match sample.gpu_usage {
        Some(v) => vec![v; HISTORY_LENGTH],
        None => Vec::new(),
    };
    let ram_history = vec![sample.ram_usage; HISTORY_LENGTH];
    let cpu_temp_history = match sample.cpu_temp_c {
        Some(v) => vec![v; HISTORY_LENGTH],
        None => Vec::new(),
    };
    let gpu_temp_history = match sample.gpu_temp_c {
        Some(v) => vec![v; HISTORY_LENGTH],
        None => Vec::new(),
    };
    TelemetrySnapshot {
        cpu_usage: sample.cpu_usage,
        cpu_clock_ghz: 0.0,
        cpu_history,
        gpu_usage: sample.gpu_usage,
        vram_used_gb: sample.vram_used_gb,
        vram_total_gb: sample.vram_total_gb,
        gpu_history,
        ram_used_gb: sample.ram_used_gb,
        ram_total_gb: sample.ram_total_gb,
        ram_history,
        cpu_temp_c: sample.cpu_temp_c,
        gpu_temp_c: sample.gpu_temp_c,
        cpu_temp_history,
        gpu_temp_history,
        sensors: Vec::new(),
    }
}

pub fn push_live_sample(prev: &TelemetrySnapshot, sample: LiveTelemetrySample) -> TelemetrySnapshot {
    let push_ring = |hist: &[f32], val: f32| -> Vec<f32> {
        let mut v = Vec::with_capacity(HISTORY_LENGTH);
        let start = hist.len().saturating_sub(HISTORY_LENGTH - 1);
        v.extend_from_slice(&hist[start..]);
        v.push(val);
        v
    };
    let cpu_history = push_ring(&prev.cpu_history, sample.cpu_usage);
    let gpu_history = match sample.gpu_usage {
        Some(v) => push_ring(&prev.gpu_history, v),
        None => prev.gpu_history.clone(),
    };
    let ram_history = push_ring(&prev.ram_history, sample.ram_usage);
    let cpu_temp_history = match sample.cpu_temp_c {
        Some(v) => push_ring(&prev.cpu_temp_history, v),
        None => prev.cpu_temp_history.clone(),
    };
    let gpu_temp_history = match sample.gpu_temp_c {
        Some(v) => push_ring(&prev.gpu_temp_history, v),
        None => prev.gpu_temp_history.clone(),
    };
    TelemetrySnapshot {
        cpu_usage: sample.cpu_usage,
        cpu_clock_ghz: prev.cpu_clock_ghz,
        cpu_history,
        gpu_usage: sample.gpu_usage,
        vram_used_gb: sample.vram_used_gb,
        vram_total_gb: sample.vram_total_gb,
        gpu_history,
        ram_used_gb: sample.ram_used_gb,
        ram_total_gb: sample.ram_total_gb,
        ram_history,
        cpu_temp_c: sample.cpu_temp_c,
        gpu_temp_c: sample.gpu_temp_c,
        cpu_temp_history,
        gpu_temp_history,
        sensors: prev.sensors.clone(),
    }
}

pub fn ease_in_out_quad(t: f32) -> f32 {
    if t < 0.5 {
        2.0 * t * t
    } else {
        1.0 - (-2.0 * t + 2.0).powi(2) * 0.5
    }
}

pub fn ease_out_cubic(t: f32) -> f32 {
    let c = t.clamp(0.0, 1.0);
    1.0 - (1.0 - c).powi(3)
}

#[derive(Clone, Debug)]
pub struct StorageSegment {
    pub id: &'static str,
    pub label: &'static str,
    pub gb: f32,
}

/// C: size used until the real one has been read.
pub const TOTAL_DISK_GB: f32 = 954.0;

pub fn initial_disk_segments() -> Vec<StorageSegment> {
    vec![
        StorageSegment {
            id: "system",
            label: "SYSTEM",
            gb: 696.0,
        },
        StorageSegment {
            id: "files",
            label: "FILES",
            gb: 78.0,
        },
        StorageSegment {
            id: "apps",
            label: "APPS",
            gb: 82.0,
        },
        StorageSegment {
            id: "cache",
            label: "CACHE",
            gb: 72.0,
        },
    ]
}
