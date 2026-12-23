//! Bufferbloat test simulation engine, DNS presets, latency statistics,
//! and connection readiness evaluator ported 1:1 from `networkTest.ts`.

use rune::Color;

use crate::data::telemetry::SimpleRng;
use crate::theme;

pub const TEST_DURATION_SECS: f64 = 6.2;
pub const PHASE_UNLOADED_END: f64 = 0.27;
pub const PHASE_DOWNLOAD_END: f64 = 0.64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DnsPresetId {
    Auto,
    Cloudflare,
    Google,
    Quad9,
}

#[derive(Clone, Copy, Debug)]
pub struct DnsPreset {
    pub id: DnsPresetId,
    pub primary: &'static str,
    pub provider: &'static str,
    pub latency_offset_ms: f32,
}

pub const DNS_PRESETS: [DnsPreset; 4] = [
    DnsPreset {
        id: DnsPresetId::Auto,
        primary: "ISP",
        provider: "ISP Resolver",
        latency_offset_ms: 3.5,
    },
    DnsPreset {
        id: DnsPresetId::Cloudflare,
        primary: "1.1.1.1",
        provider: "Cloudflare",
        latency_offset_ms: 0.0,
    },
    DnsPreset {
        id: DnsPresetId::Google,
        primary: "8.8.8.8",
        provider: "Google",
        latency_offset_ms: 1.4,
    },
    DnsPreset {
        id: DnsPresetId::Quad9,
        primary: "9.9.9.9",
        provider: "Quad9",
        latency_offset_ms: 2.1,
    },
];

pub fn dns_preset(id: DnsPresetId) -> DnsPreset {
    DNS_PRESETS
        .iter()
        .copied()
        .find(|p| p.id == id)
        .unwrap_or(DNS_PRESETS[1])
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BufferbloatGrade {
    APlus,
    A,
    B,
    C,
    D,
    F,
}

impl BufferbloatGrade {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::APlus => "A+",
            Self::A => "A",
            Self::B => "B",
            Self::C => "C",
            Self::D => "D",
            Self::F => "F",
        }
    }

    pub fn accent_color(grade: Option<Self>) -> Color {
        match grade {
            Some(Self::APlus) => theme::ACCENT_GPU,
            Some(Self::A) => theme::ACCENT_CPU,
            Some(Self::B) => theme::ACCENT_AMBER,
            Some(Self::C) => theme::ACCENT_ORANGE,
            Some(Self::D | Self::F) => theme::ACCENT_RED_SOFT,
            None => Color::WHITE.alpha(0.45),
        }
    }
}

pub fn grade_from_delta(added_latency_ms: f32) -> BufferbloatGrade {
    if added_latency_ms < 5.0 {
        BufferbloatGrade::APlus
    } else if added_latency_ms < 30.0 {
        BufferbloatGrade::A
    } else if added_latency_ms < 60.0 {
        BufferbloatGrade::B
    } else if added_latency_ms < 200.0 {
        BufferbloatGrade::C
    } else if added_latency_ms < 400.0 {
        BufferbloatGrade::D
    } else {
        BufferbloatGrade::F
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TestPhase {
    Idle,
    Unloaded,
    Download,
    Upload,
    Complete,
}

#[derive(Clone, Copy, Debug)]
pub struct LatencyStats {
    pub min: f32,
    pub p25: f32,
    pub median: f32,
    pub p75: f32,
    pub max: f32,
}

pub fn compute_latency_stats(samples: &[f32]) -> Option<LatencyStats> {
    if samples.is_empty() {
        return None;
    }
    let mut sorted = samples.to_vec();
    sorted.sort_by(|a, b| a.total_cmp(b));
    let pick = |p: f32| -> f32 {
        let idx = ((p * (sorted.len() - 1) as f32).round() as usize).min(sorted.len() - 1);
        sorted[idx]
    };
    Some(LatencyStats {
        min: sorted[0],
        p25: pick(0.25),
        median: pick(0.50),
        p75: pick(0.75),
        max: sorted[sorted.len() - 1],
    })
}

#[derive(Clone, Debug)]
pub struct NetworkTestSnapshot {
    pub phase: TestPhase,
    pub progress: f32,
    pub grade: Option<BufferbloatGrade>,
    pub download_mbps: f32,
    pub upload_mbps: f32,
    pub download_trace: Vec<f32>,
    pub upload_trace: Vec<f32>,
    pub unloaded_samples: Vec<f32>,
    pub download_samples: Vec<f32>,
    pub upload_samples: Vec<f32>,
    pub unloaded_ms: f32,
    pub download_active_delta_ms: f32,
    pub upload_active_delta_ms: f32,
    pub latency_share: f32,
}

impl Default for NetworkTestSnapshot {
    fn default() -> Self {
        Self {
            phase: TestPhase::Idle,
            progress: 0.0,
            grade: None,
            download_mbps: 0.0,
            upload_mbps: 0.0,
            download_trace: Vec::new(),
            upload_trace: Vec::new(),
            unloaded_samples: Vec::new(),
            download_samples: Vec::new(),
            upload_samples: Vec::new(),
            unloaded_ms: 0.0,
            download_active_delta_ms: 0.0,
            upload_active_delta_ms: 0.0,
            latency_share: 0.5,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActivityRating {
    Pending,
    Pass,
    Warn,
    Fail,
}

#[derive(Clone, Copy, Debug)]
pub struct ConnectionActivity {
    pub id: &'static str,
    pub label: &'static str,
    pub rating: ActivityRating,
    pub status_text: &'static str,
}

pub fn evaluate_connection_activities(snap: &NetworkTestSnapshot) -> [ConnectionActivity; 5] {
    let ready = snap.phase == TestPhase::Complete && snap.grade.is_some();
    let max_delta = snap
        .download_active_delta_ms
        .max(snap.upload_active_delta_ms);
    let total_loaded = snap.unloaded_ms + max_delta;

    let eval_rule = |pass_delta: f32, warn_delta: f32, pass_total: f32| -> (ActivityRating, &'static str) {
        if !ready {
            return (ActivityRating::Pending, "—");
        }
        if max_delta <= pass_delta && total_loaded <= pass_total {
            (ActivityRating::Pass, "Optimal")
        } else if max_delta <= warn_delta {
            (ActivityRating::Warn, "Spikes")
        } else {
            (ActivityRating::Fail, "Degraded")
        }
    };

    let (r0, t0) = eval_rule(80.0, 180.0, 140.0);
    let (r1, t1) = eval_rule(45.0, 95.0, 90.0);
    let (r2, t2) = if !ready {
        (ActivityRating::Pending, "—")
    } else if snap.download_mbps >= 45.0 {
        (ActivityRating::Pass, "Optimal")
    } else {
        (ActivityRating::Warn, "Limited")
    };
    let (r3, t3) = eval_rule(40.0, 75.0, 80.0);
    let (r4, t4) = eval_rule(14.0, 48.0, 36.0);

    [
        ConnectionActivity {
            id: "browsing",
            label: "Web Browsing",
            rating: r0,
            status_text: t0,
        },
        ConnectionActivity {
            id: "audio",
            label: "Audio Calls",
            rating: r1,
            status_text: t1,
        },
        ConnectionActivity {
            id: "streaming",
            label: "4K Video Streaming",
            rating: r2,
            status_text: t2,
        },
        ConnectionActivity {
            id: "conferencing",
            label: "Video Conferencing",
            rating: r3,
            status_text: t3,
        },
        ConnectionActivity {
            id: "gaming",
            label: "Low Latency Gaming",
            rating: r4,
            status_text: t4,
        },
    ]
}

#[derive(Clone, Debug)]
pub struct TestRunProfile {
    pub unloaded_samples: Vec<f32>,
    pub download_samples: Vec<f32>,
    pub upload_samples: Vec<f32>,
    pub download_trace: Vec<f32>,
    pub upload_trace: Vec<f32>,
    pub final_download_mbps: f32,
    pub final_upload_mbps: f32,
}

fn round1(v: f32) -> f32 {
    (v * 10.0).round() / 10.0
}

pub fn build_test_run_profile(
    optimized: bool,
    dns: DnsPreset,
    run_number: u32,
) -> TestRunProfile {
    let seed = 48271u32
        .wrapping_add(run_number.wrapping_mul(7919))
        .wrapping_add(if optimized { 997 } else { 13 });
    let mut rng = SimpleRng::new(seed);
    let jitter_noise = |r: &mut SimpleRng| r.next_f32() + r.next_f32() - 1.0;

    let base_ping =
        (if optimized { 10.6 } else { 13.8 }) + dns.latency_offset_ms + jitter_noise(&mut rng) * 1.1;

    let unloaded_samples: Vec<f32> = (0..22)
        .map(|_| {
            let spread = if optimized { 1.3 } else { 2.8 };
            round1((base_ping + jitter_noise(&mut rng) * spread).max(4.0))
        })
        .collect();

    let target_down = if optimized {
        865.0 + jitter_noise(&mut rng) * 24.0
    } else {
        745.0 + jitter_noise(&mut rng) * 32.0
    };
    let download_trace: Vec<f32> = (0..28)
        .map(|i| {
            let t = i as f32 / 27.0;
            let ramp = 1.0 - (-t * 5.8).exp();
            let ripple = (t * 14.5).sin() * (if optimized { 11.0 } else { 24.0 })
                + jitter_noise(&mut rng) * (if optimized { 12.0 } else { 28.0 });
            round1((target_down * ramp + ripple * ramp).max(24.0))
        })
        .collect();

    let down_bloat = if optimized {
        2.6 + rng.next_f32() * 1.1
    } else {
        31.0 + rng.next_f32() * 9.0
    };
    let download_samples: Vec<f32> = (0..26)
        .map(|i| {
            let t = i as f32 / 25.0;
            let ramp = (t * 2.4).min(1.0);
            let spike = if !optimized && rng.next_f32() > 0.84 {
                14.0 + rng.next_f32() * 16.0
            } else {
                0.0
            };
            let spread = if optimized { 1.8 } else { 9.5 };
            let val = base_ping + down_bloat * ramp + jitter_noise(&mut rng) * spread + spike;
            round1(val.max(base_ping + 0.4))
        })
        .collect();

    let target_up = if optimized {
        442.0 + jitter_noise(&mut rng) * 16.0
    } else {
        368.0 + jitter_noise(&mut rng) * 22.0
    };
    let upload_trace: Vec<f32> = (0..28)
        .map(|i| {
            let t = i as f32 / 27.0;
            let ramp = 1.0 - (-t * 5.2).exp();
            let ripple = (t * 13.2).cos() * (if optimized { 7.0 } else { 16.0 })
                + jitter_noise(&mut rng) * (if optimized { 8.0 } else { 19.0 });
            round1((target_up * ramp + ripple * ramp).max(18.0))
        })
        .collect();

    let up_bloat = if optimized {
        3.2 + rng.next_f32() * 1.2
    } else {
        38.0 + rng.next_f32() * 11.0
    };
    let upload_samples: Vec<f32> = (0..26)
        .map(|i| {
            let t = i as f32 / 25.0;
            let ramp = (t * 2.2).min(1.0);
            let spike = if !optimized && rng.next_f32() > 0.82 {
                18.0 + rng.next_f32() * 18.0
            } else {
                0.0
            };
            let spread = if optimized { 2.1 } else { 11.5 };
            let val = base_ping + up_bloat * ramp + jitter_noise(&mut rng) * spread + spike;
            round1(val.max(base_ping + 0.6))
        })
        .collect();

    let avg_tail = |arr: &[f32]| -> f32 {
        let start = (arr.len() * 3) / 5;
        let tail = &arr[start..];
        let sum: f32 = tail.iter().sum();
        round1(sum / tail.len().max(1) as f32)
    };

    TestRunProfile {
        final_download_mbps: avg_tail(&download_trace),
        final_upload_mbps: avg_tail(&upload_trace),
        unloaded_samples,
        download_samples,
        upload_samples,
        download_trace,
        upload_trace,
    }
}

pub fn snapshot_for_progress(profile: &TestRunProfile, progress: f64) -> NetworkTestSnapshot {
    let p = progress.clamp(0.0, 1.0);
    if p >= 1.0 {
        let u = compute_latency_stats(&profile.unloaded_samples);
        let d = compute_latency_stats(&profile.download_samples);
        let ul = compute_latency_stats(&profile.upload_samples);
        let unloaded_ms = u.map_or(12.0, |s| s.median);
        let down_delta = (d.map_or(unloaded_ms, |s| s.median) - unloaded_ms).max(0.0);
        let up_delta = (ul.map_or(unloaded_ms, |s| s.median) - unloaded_ms).max(0.0);
        let worst = down_delta.max(up_delta);
        return NetworkTestSnapshot {
            phase: TestPhase::Complete,
            progress: 1.0,
            grade: Some(grade_from_delta(worst)),
            download_mbps: profile.final_download_mbps,
            upload_mbps: profile.final_upload_mbps,
            download_trace: profile.download_trace.clone(),
            upload_trace: profile.upload_trace.clone(),
            unloaded_samples: profile.unloaded_samples.clone(),
            download_samples: profile.download_samples.clone(),
            upload_samples: profile.upload_samples.clone(),
            unloaded_ms,
            download_active_delta_ms: down_delta,
            upload_active_delta_ms: up_delta,
            latency_share: (0.24 + (worst / 85.0) * 0.54).clamp(0.18, 0.82),
        };
    }

    let (phase, u_cnt, d_cnt, dt_cnt, ul_cnt, ult_cnt) = if p < PHASE_UNLOADED_END {
        let sub = p / PHASE_UNLOADED_END;
        let uc = ((sub * profile.unloaded_samples.len() as f64).floor() as usize).max(1);
        (TestPhase::Unloaded, uc, 0, 0, 0, 0)
    } else if p < PHASE_DOWNLOAD_END {
        let sub = (p - PHASE_UNLOADED_END) / (PHASE_DOWNLOAD_END - PHASE_UNLOADED_END);
        let dc = ((sub * profile.download_samples.len() as f64).floor() as usize).max(1);
        let dtc = ((sub * profile.download_trace.len() as f64).floor() as usize).max(1);
        (
            TestPhase::Download,
            profile.unloaded_samples.len(),
            dc,
            dtc,
            0,
            0,
        )
    } else {
        let sub = (p - PHASE_DOWNLOAD_END) / (1.0 - PHASE_DOWNLOAD_END);
        let ulc = ((sub * profile.upload_samples.len() as f64).floor() as usize).max(1);
        let ultc = ((sub * profile.upload_trace.len() as f64).floor() as usize).max(1);
        (
            TestPhase::Upload,
            profile.unloaded_samples.len(),
            profile.download_samples.len(),
            profile.download_trace.len(),
            ulc,
            ultc,
        )
    };

    let cur_u = profile.unloaded_samples[..u_cnt.min(profile.unloaded_samples.len())].to_vec();
    let cur_d = profile.download_samples[..d_cnt.min(profile.download_samples.len())].to_vec();
    let cur_ul = profile.upload_samples[..ul_cnt.min(profile.upload_samples.len())].to_vec();
    let cur_dt = profile.download_trace[..dt_cnt.min(profile.download_trace.len())].to_vec();
    let cur_ult = profile.upload_trace[..ult_cnt.min(profile.upload_trace.len())].to_vec();

    let u_stats = compute_latency_stats(&cur_u);
    let d_stats = compute_latency_stats(&cur_d);
    let ul_stats = compute_latency_stats(&cur_ul);

    let unloaded_ms = u_stats.map_or(0.0, |s| s.median);
    let down_delta = match (d_stats, u_stats) {
        (Some(d), Some(u)) => (d.median - u.median).max(0.0),
        _ => 0.0,
    };
    let up_delta = match (ul_stats, u_stats) {
        (Some(ul), Some(u)) => (ul.median - u.median).max(0.0),
        _ => 0.0,
    };
    let worst = down_delta.max(up_delta);

    let share = if phase == TestPhase::Unloaded {
        0.36
    } else {
        (0.24 + (worst / 85.0) * 0.54).clamp(0.18, 0.82)
    };

    NetworkTestSnapshot {
        phase,
        progress: p as f32,
        grade: if phase == TestPhase::Unloaded {
            None
        } else {
            Some(grade_from_delta(worst))
        },
        download_mbps: cur_dt.last().copied().unwrap_or(0.0),
        upload_mbps: cur_ult.last().copied().unwrap_or(0.0),
        download_trace: cur_dt,
        upload_trace: cur_ult,
        unloaded_samples: cur_u,
        download_samples: cur_d,
        upload_samples: cur_ul,
        unloaded_ms,
        download_active_delta_ms: down_delta,
        upload_active_delta_ms: up_delta,
        latency_share: share,
    }
}
