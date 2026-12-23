#![cfg(windows)]
#![allow(unsafe_code)]
#![allow(unsafe_op_in_unsafe_fn)]

use std::collections::VecDeque;
use std::sync::mpsc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

pub struct LiveNetHandle {
    pub rx: mpsc::Receiver<crate::data::network_test::NetworkTestSnapshot>,
    pub cancel: Arc<AtomicBool>,
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub fn probe_rtt_ms(addr: &str) -> Option<f32> {
    let parts: Vec<&str> = addr.split(':').collect();
    let host = parts.first().copied().unwrap_or(addr);
    let port: u16 = parts.get(1).and_then(|s| s.parse().ok()).unwrap_or(443);
    let start = Instant::now();
    match std::net::TcpStream::connect_timeout(
        &format!("{host}:{port}").parse().ok()?,
        Duration::from_millis(800),
    ) {
        Ok(_) => Some(start.elapsed().as_secs_f32() * 1000.0),
        Err(_) => None,
    }
}

fn dns_host(dns: crate::data::network_test::DnsPresetId) -> &'static str {
    match dns {
        crate::data::network_test::DnsPresetId::Google => "8.8.8.8",
        crate::data::network_test::DnsPresetId::Quad9 => "9.9.9.9",
        _ => "1.1.1.1",
    }
}

unsafe fn winhttp_get_worker(
    shared: &Arc<AtomicU64>,
    phase_done: &Arc<AtomicBool>,
    cancel: &Arc<AtomicBool>,
) {
    use windows_sys::Win32::Networking::WinHttp::*;
    let agent: Vec<u16> = wide("Mozilla/5.0 (Windows NT 10.0; Win64; x64) TearSpeedTest/1.0");
    let mut session = WinHttpOpen(agent.as_ptr(), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, std::ptr::null(), std::ptr::null(), 0);
    if session.is_null() {
        session = WinHttpOpen(agent.as_ptr(), WINHTTP_ACCESS_TYPE_NO_PROXY, std::ptr::null(), std::ptr::null(), 0);
    }
    if session.is_null() { return; }
    WinHttpSetTimeouts(session, 4000, 4000, 4000, 4000);
    let host: Vec<u16> = wide("speed.cloudflare.com");
    let conn = WinHttpConnect(session, host.as_ptr(), INTERNET_DEFAULT_HTTPS_PORT, 0);
    if conn.is_null() { WinHttpCloseHandle(session); return; }
    let mut tried_fallback = false;
    loop {
        if phase_done.load(Ordering::Relaxed) || cancel.load(Ordering::Relaxed) { break; }
        let path_str = if tried_fallback { "/__down?bytes=10000000" } else { "/__down?bytes=25000000" };
        let path: Vec<u16> = wide(path_str);
        let req = WinHttpOpenRequest(conn, wide("GET").as_ptr(), path.as_ptr(), wide("HTTP/1.1").as_ptr(), std::ptr::null(), std::ptr::null_mut(), WINHTTP_FLAG_SECURE);
        if req.is_null() { std::thread::sleep(Duration::from_millis(150)); continue; }
        let headers: Vec<u16> = wide("Accept: */*\r\nCache-Control: no-cache\r\nReferer: https://speed.cloudflare.com/\r\n");
        let sr = WinHttpSendRequest(req, headers.as_ptr(), headers.len() as u32 - 1, std::ptr::null_mut(), 0, 0, 0);
        let rr = WinHttpReceiveResponse(req, std::ptr::null_mut());
        let mut status: u32 = 0;
        let mut status_size = std::mem::size_of::<u32>() as u32;
        WinHttpQueryHeaders(req, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, std::ptr::null_mut(), &mut status as *mut u32 as *mut core::ffi::c_void, &mut status_size, std::ptr::null_mut());
        if sr == 0 || rr == 0 || status != 200 {
            WinHttpCloseHandle(req);
            std::thread::sleep(Duration::from_millis(150));
            if !tried_fallback {
                tried_fallback = true;
                std::thread::sleep(Duration::from_millis(100));
            }
            continue;
        }
        let mut buf = vec![0u8; 65536];
        loop {
            if phase_done.load(Ordering::Relaxed) || cancel.load(Ordering::Relaxed) { break; }
            let mut read = 0u32;
            let rd = WinHttpReadData(req, buf.as_mut_ptr() as *mut core::ffi::c_void, 65536, &mut read);
            if rd == 0 || read == 0 { break; }
            shared.fetch_add(read as u64, Ordering::Relaxed);
        }
        WinHttpCloseHandle(req);
        if shared.load(Ordering::Relaxed) == 0 && !tried_fallback {
            tried_fallback = true;
            std::thread::sleep(Duration::from_millis(100));
        }
    }
    WinHttpCloseHandle(conn);
    WinHttpCloseHandle(session);
}

unsafe fn winhttp_post_worker(
    shared: &Arc<AtomicU64>,
    phase_done: &Arc<AtomicBool>,
    cancel: &Arc<AtomicBool>,
) {
    use windows_sys::Win32::Networking::WinHttp::*;
    let agent: Vec<u16> = wide("Mozilla/5.0 (Windows NT 10.0; Win64; x64) TearSpeedTest/1.0");
    let mut session = WinHttpOpen(agent.as_ptr(), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, std::ptr::null(), std::ptr::null(), 0);
    if session.is_null() {
        session = WinHttpOpen(agent.as_ptr(), WINHTTP_ACCESS_TYPE_NO_PROXY, std::ptr::null(), std::ptr::null(), 0);
    }
    if session.is_null() { return; }
    WinHttpSetTimeouts(session, 4000, 4000, 4000, 4000);
    let host: Vec<u16> = wide("speed.cloudflare.com");
    let conn = WinHttpConnect(session, host.as_ptr(), INTERNET_DEFAULT_HTTPS_PORT, 0);
    if conn.is_null() { WinHttpCloseHandle(session); return; }
    loop {
        if phase_done.load(Ordering::Relaxed) || cancel.load(Ordering::Relaxed) { break; }
        let path: Vec<u16> = wide("/__up");
        let req = WinHttpOpenRequest(conn, wide("POST").as_ptr(), path.as_ptr(), wide("HTTP/1.1").as_ptr(), std::ptr::null(), std::ptr::null_mut(), WINHTTP_FLAG_SECURE);
        if req.is_null() { std::thread::sleep(Duration::from_millis(150)); continue; }
        let headers: Vec<u16> = wide("Content-Type: application/octet-stream\r\nAccept: */*\r\nReferer: https://speed.cloudflare.com/\r\n");
        let sr = WinHttpSendRequest(req, headers.as_ptr(), headers.len() as u32 - 1, std::ptr::null_mut(), 0, 8 * 1024 * 1024, 0);
        if sr != 0 {
            let chunk = vec![0x41u8; 65536];
            let mut sent = 0u64;
            while sent < 8 * 1024 * 1024 {
                if phase_done.load(Ordering::Relaxed) || cancel.load(Ordering::Relaxed) { break; }
                let room = ((8 * 1024 * 1024) - sent).min(65536) as u32;
                let mut written = 0u32;
                let wd = WinHttpWriteData(req, chunk.as_ptr() as *const core::ffi::c_void, room, &mut written);
                if wd == 0 { break; }
                sent += written as u64;
                shared.fetch_add(written as u64, Ordering::Relaxed);
            }
            let _ = WinHttpReceiveResponse(req, std::ptr::null_mut());
        }
        WinHttpCloseHandle(req);
    }
    WinHttpCloseHandle(conn);
    WinHttpCloseHandle(session);
}

fn median(vals: &[f32]) -> f32 {
    if vals.is_empty() { return 0.0; }
    let mut s = vals.to_vec();
    s.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let mid = s.len() / 2;
    if s.len().is_multiple_of(2) { (s[mid - 1] + s[mid]) / 2.0 } else { s[mid] }
}

fn mean_last_60(trace: &[f32]) -> f32 {
    if trace.is_empty() { return 0.0; }
    let keep = (trace.len() as f32 * 0.6).ceil() as usize;
    let keep = keep.max(1).min(trace.len());
    let sum: f32 = trace[trace.len() - keep..].iter().sum();
    sum / keep as f32
}

#[cfg(test)]
pub fn smoke_download_bytes() -> (u32, u64) {
    unsafe {
        use windows_sys::Win32::Networking::WinHttp::*;
        let agent: Vec<u16> = wide("Mozilla/5.0 (Windows NT 10.0; Win64; x64) TearSpeedTest/1.0");
        let mut session = WinHttpOpen(agent.as_ptr(), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, std::ptr::null(), std::ptr::null(), 0);
        if session.is_null() {
            session = WinHttpOpen(agent.as_ptr(), WINHTTP_ACCESS_TYPE_NO_PROXY, std::ptr::null(), std::ptr::null(), 0);
        }
        if session.is_null() { return (0, 0); }
        WinHttpSetTimeouts(session, 4000, 4000, 4000, 4000);
        let host: Vec<u16> = wide("speed.cloudflare.com");
        let conn = WinHttpConnect(session, host.as_ptr(), INTERNET_DEFAULT_HTTPS_PORT, 0);
        if conn.is_null() { WinHttpCloseHandle(session); return (0, 0); }
        let path: Vec<u16> = wide("/__down?bytes=500000");
        let req = WinHttpOpenRequest(conn, wide("GET").as_ptr(), path.as_ptr(), wide("HTTP/1.1").as_ptr(), std::ptr::null(), std::ptr::null_mut(), WINHTTP_FLAG_SECURE);
        if req.is_null() { WinHttpCloseHandle(conn); WinHttpCloseHandle(session); return (0, 0); }
        let headers: Vec<u16> = wide("Accept: */*\r\nCache-Control: no-cache\r\nReferer: https://speed.cloudflare.com/\r\n");
        let sr = WinHttpSendRequest(req, headers.as_ptr(), headers.len() as u32 - 1, std::ptr::null_mut(), 0, 0, 0);
        let rr = WinHttpReceiveResponse(req, std::ptr::null_mut());
        let mut status: u32 = 0;
        let mut status_size = std::mem::size_of::<u32>() as u32;
        WinHttpQueryHeaders(req, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, std::ptr::null_mut(), &mut status as *mut u32 as *mut core::ffi::c_void, &mut status_size, std::ptr::null_mut());
        let mut total = 0u64;
        if sr != 0 && rr != 0 && status == 200 {
            let mut buf = vec![0u8; 65536];
            loop {
                let mut read = 0u32;
                let rd = WinHttpReadData(req, buf.as_mut_ptr() as *mut core::ffi::c_void, 65536, &mut read);
                if rd == 0 || read == 0 { break; }
                total += read as u64;
            }
        }
        WinHttpCloseHandle(req);
        WinHttpCloseHandle(conn);
        WinHttpCloseHandle(session);
        (status, total)
    }
}

pub fn start_real_network_test(dns: crate::data::network_test::DnsPresetId) -> LiveNetHandle {
    let (tx, rx) = mpsc::channel();
    let cancel = Arc::new(AtomicBool::new(false));
    let cancel_w = Arc::clone(&cancel);
    std::thread::spawn(move || {
        unsafe {
            let host = dns_host(dns);
            let un_addr = format!("{host}:443");
            let mut unloaded_samples: Vec<f32> = Vec::new();
            for i in 0..16 {
                if cancel_w.load(Ordering::Relaxed) { break; }
                if let Some(ms) = probe_rtt_ms(&un_addr) { unloaded_samples.push(ms); }
                let snap = crate::data::network_test::NetworkTestSnapshot {
                    phase: crate::data::network_test::TestPhase::Unloaded,
                    progress: (i + 1) as f32 / 16.0 * 0.27,
                    grade: None,
                    download_mbps: 0.0,
                    upload_mbps: 0.0,
                    download_trace: Vec::new(),
                    upload_trace: Vec::new(),
                    unloaded_samples: unloaded_samples.clone(),
                    download_samples: Vec::new(),
                    upload_samples: Vec::new(),
                    unloaded_ms: median(&unloaded_samples),
                    download_active_delta_ms: 0.0,
                    upload_active_delta_ms: 0.0,
                    latency_share: 0.36,
                };
                let _ = tx.send(snap);
                std::thread::sleep(Duration::from_millis(120));
            }
            let un_med = median(&unloaded_samples);

            let dl_shared = Arc::new(AtomicU64::new(0));
            let dl_done = Arc::new(AtomicBool::new(false));
            let mut dl_handles = Vec::new();
            for _ in 0..4 {
                let s = Arc::clone(&dl_shared);
                let d = Arc::clone(&dl_done);
                let c = Arc::clone(&cancel_w);
                dl_handles.push(std::thread::spawn(move || {
                    winhttp_get_worker(&s, &d, &c);
                }));
            }
            let dl_start = Instant::now();
            let mut dl_rtt: Vec<f32> = Vec::new();
            let (rtt_tx, rtt_rx) = mpsc::channel::<f32>();
            {
                let tx = rtt_tx.clone();
                let d = Arc::clone(&dl_done);
                let c = Arc::clone(&cancel_w);
                let addr = un_addr.clone();
                std::thread::spawn(move || {
                    while !d.load(Ordering::Relaxed) && !c.load(Ordering::Relaxed) {
                        if let Some(ms) = probe_rtt_ms(&addr) { let _ = tx.send(ms); }
                        std::thread::sleep(Duration::from_millis(160));
                    }
                });
            }
            let mut dl_trace: Vec<f32> = Vec::new();
            let mut dl_samples_deque: VecDeque<(Instant, u64)> = VecDeque::new();
            dl_samples_deque.push_back((Instant::now(), 0));
            while dl_start.elapsed().as_secs_f32() < 4.5 {
                if cancel_w.load(Ordering::Relaxed) { break; }
                while let Ok(ms) = rtt_rx.try_recv() { dl_rtt.push(ms); }
                let now_total = dl_shared.load(Ordering::Relaxed);
                dl_samples_deque.push_back((Instant::now(), now_total));
                while dl_samples_deque.len() > 2 {
                    if let Some(front) = dl_samples_deque.front() {
                        if front.0.elapsed().as_secs_f32() > 0.60 {
                            dl_samples_deque.pop_front();
                        } else { break; }
                    } else { break; }
                }
                let mut smooth = 0.0f32;
                if let (Some(first), Some(last)) = (dl_samples_deque.front(), dl_samples_deque.back()) {
                    let dt = last.0.duration_since(first.0).as_secs_f32().max(0.05);
                    let bytes = (last.1.saturating_sub(first.1)) as f32;
                    smooth = bytes * 8.0 / 1_000_000.0 / dt;
                }
                if smooth <= 0.0 {
                    let now_total = dl_shared.load(Ordering::Relaxed);
                    if now_total > 0 {
                        smooth = dl_trace.last().copied().unwrap_or(0.0);
                        if smooth <= 0.0 {
                            smooth = now_total as f32 * 8.0 / 1_000_000.0 / dl_start.elapsed().as_secs_f32().max(0.1);
                        }
                    }
                }
                dl_trace.push(smooth);
                if dl_trace.len() > 28 { dl_trace.remove(0); }
                let down_delta = (median(&dl_rtt) - un_med).max(0.0);
                let grade = Some(crate::data::network_test::grade_from_delta(down_delta));
                let share = (0.24 + (down_delta / 85.0) * 0.54).clamp(0.18, 0.82);
                let elapsed = dl_start.elapsed().as_secs_f32();
                let progress = 0.27 + (elapsed / 4.5).clamp(0.0, 1.0) * 0.37;
                let snap = crate::data::network_test::NetworkTestSnapshot {
                    phase: crate::data::network_test::TestPhase::Download,
                    progress,
                    grade,
                    download_mbps: smooth,
                    upload_mbps: 0.0,
                    download_trace: dl_trace.clone(),
                    upload_trace: Vec::new(),
                    unloaded_samples: unloaded_samples.clone(),
                    download_samples: dl_rtt.clone(),
                    upload_samples: Vec::new(),
                    unloaded_ms: un_med,
                    download_active_delta_ms: down_delta,
                    upload_active_delta_ms: 0.0,
                    latency_share: share,
                };
                let _ = tx.send(snap);
                std::thread::sleep(Duration::from_millis(160));
            }
            dl_done.store(true, Ordering::Relaxed);
            for h in dl_handles { let _ = h.join(); }
            let dl_elapsed = dl_start.elapsed().as_secs_f32().max(0.1);
            let mut dl_total_mbps = mean_last_60(&dl_trace);
            if dl_total_mbps <= 0.1 {
                dl_total_mbps = dl_shared.load(Ordering::Relaxed) as f32 * 8.0 / 1_000_000.0 / dl_elapsed;
            }

            let up_host = match dns {
                crate::data::network_test::DnsPresetId::Google => "8.8.8.8",
                crate::data::network_test::DnsPresetId::Quad9 => "9.9.9.9",
                _ => "1.1.1.1",
            };
            let up_addr = format!("{up_host}:443");
            let up_shared = Arc::new(AtomicU64::new(0));
            let up_done = Arc::new(AtomicBool::new(false));
            let mut up_handles = Vec::new();
            for _ in 0..4 {
                let s = Arc::clone(&up_shared);
                let d = Arc::clone(&up_done);
                let c = Arc::clone(&cancel_w);
                up_handles.push(std::thread::spawn(move || {
                    winhttp_post_worker(&s, &d, &c);
                }));
            }
            let up_start = Instant::now();
            let mut up_rtt: Vec<f32> = Vec::new();
            let (u_rtt_tx, u_rtt_rx) = mpsc::channel::<f32>();
            {
                let tx = u_rtt_tx.clone();
                let d = Arc::clone(&up_done);
                let c = Arc::clone(&cancel_w);
                let addr = up_addr.clone();
                std::thread::spawn(move || {
                    while !d.load(Ordering::Relaxed) && !c.load(Ordering::Relaxed) {
                        if let Some(ms) = probe_rtt_ms(&addr) { let _ = tx.send(ms); }
                        std::thread::sleep(Duration::from_millis(160));
                    }
                });
            }
            let mut up_trace: Vec<f32> = Vec::new();
            let mut up_samples_deque: VecDeque<(Instant, u64)> = VecDeque::new();
            up_samples_deque.push_back((Instant::now(), 0));
            while up_start.elapsed().as_secs_f32() < 4.5 {
                if cancel_w.load(Ordering::Relaxed) { break; }
                while let Ok(ms) = u_rtt_rx.try_recv() { up_rtt.push(ms); }
                let now_total = up_shared.load(Ordering::Relaxed);
                up_samples_deque.push_back((Instant::now(), now_total));
                while up_samples_deque.len() > 2 {
                    if let Some(front) = up_samples_deque.front() {
                        if front.0.elapsed().as_secs_f32() > 0.60 {
                            up_samples_deque.pop_front();
                        } else { break; }
                    } else { break; }
                }
                let mut smooth = 0.0f32;
                if let (Some(first), Some(last)) = (up_samples_deque.front(), up_samples_deque.back()) {
                    let dt = last.0.duration_since(first.0).as_secs_f32().max(0.05);
                    let bytes = (last.1.saturating_sub(first.1)) as f32;
                    smooth = bytes * 8.0 / 1_000_000.0 / dt;
                }
                if smooth <= 0.0 {
                    let now_total = up_shared.load(Ordering::Relaxed);
                    if now_total > 0 {
                        smooth = up_trace.last().copied().unwrap_or(0.0);
                        if smooth <= 0.0 {
                            smooth = now_total as f32 * 8.0 / 1_000_000.0 / up_start.elapsed().as_secs_f32().max(0.1);
                        }
                    }
                }
                up_trace.push(smooth);
                if up_trace.len() > 28 { up_trace.remove(0); }
                let up_delta = (median(&up_rtt) - un_med).max(0.0);
                let down_delta_final = (median(&dl_rtt) - un_med).max(0.0);
                let worst = down_delta_final.max(up_delta);
                let grade = Some(crate::data::network_test::grade_from_delta(worst));
                let share = (0.24 + (worst / 85.0) * 0.54).clamp(0.18, 0.82);
                let elapsed = up_start.elapsed().as_secs_f32();
                let progress = 0.64 + (elapsed / 4.5).clamp(0.0, 1.0) * 0.36;
                let snap = crate::data::network_test::NetworkTestSnapshot {
                    phase: crate::data::network_test::TestPhase::Upload,
                    progress,
                    grade,
                    download_mbps: dl_total_mbps,
                    upload_mbps: smooth,
                    download_trace: dl_trace.clone(),
                    upload_trace: up_trace.clone(),
                    unloaded_samples: unloaded_samples.clone(),
                    download_samples: dl_rtt.clone(),
                    upload_samples: up_rtt.clone(),
                    unloaded_ms: un_med,
                    download_active_delta_ms: down_delta_final,
                    upload_active_delta_ms: up_delta,
                    latency_share: share,
                };
                let _ = tx.send(snap);
                std::thread::sleep(Duration::from_millis(160));
            }
            up_done.store(true, Ordering::Relaxed);
            for h in up_handles { let _ = h.join(); }
            let up_elapsed = up_start.elapsed().as_secs_f32().max(0.1);
            let mut up_total_mbps = mean_last_60(&up_trace);
            if up_total_mbps <= 0.1 {
                up_total_mbps = up_shared.load(Ordering::Relaxed) as f32 * 8.0 / 1_000_000.0 / up_elapsed;
            }
            let up_delta_final = (median(&up_rtt) - un_med).max(0.0);
            let down_delta_final2 = (median(&dl_rtt) - un_med).max(0.0);
            let worst_final = down_delta_final2.max(up_delta_final);
            let final_snap = crate::data::network_test::NetworkTestSnapshot {
                phase: crate::data::network_test::TestPhase::Complete,
                progress: 1.0,
                grade: Some(crate::data::network_test::grade_from_delta(worst_final)),
                download_mbps: dl_total_mbps,
                upload_mbps: up_total_mbps,
                download_trace: dl_trace.clone(),
                upload_trace: up_trace.clone(),
                unloaded_samples: unloaded_samples.clone(),
                download_samples: dl_rtt.clone(),
                upload_samples: up_rtt.clone(),
                unloaded_ms: un_med,
                download_active_delta_ms: down_delta_final2,
                upload_active_delta_ms: up_delta_final,
                latency_share: (0.24 + (worst_final / 85.0) * 0.54).clamp(0.18, 0.82),
            };
            let _ = tx.send(final_snap);
        }
    });
    LiveNetHandle { rx, cancel }
}

// ---------------------------------------------------------------------------- DNS and adapter tuning

use crate::data::network_test::DnsPresetId;
use crate::sys::backup::{BackupJournal, Hive, NetworkBackup, RegKey, RegOriginalValue, parse_guid};
use crate::sys::reg_win::{WinReg, read_dword, read_string, read_value, subkeys};
use crate::sys::{live, query_hidden, run_hidden, win_error};

const NET_CLASS: &str = r"SYSTEM\CurrentControlSet\Control\Class\{4d36e972-e325-11ce-bfc1-08002be10318}";
const MULTIMEDIA: &str = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Multimedia\SystemProfile";
const THROTTLING: &str = "NetworkThrottlingIndex";
/// Driver keywords that let the adapter doze off, and the value that stops it. Only keywords the
/// driver already has are changed. Checksum and segmentation offloads are deliberately absent.
const NIC_KEYWORDS: [(&str, &str); 20] = [
    ("*EEE", "0"),
    ("EnableGreenEthernet", "0"),
    ("AdvancedEEE", "0"),
    ("GigaLite", "0"),
    ("PowerSavingMode", "0"),
    ("*NicAutoPowerSaver", "0"),
    ("*SelectiveSuspend", "0"),
    ("*DeviceSleepOnDisconnect", "0"),
    ("*EnableDynamicPowerGating", "0"),
    ("EnableDynamicPowerGating", "0"),
    ("EnableConnectedPowerGating", "0"),
    ("AutoPowerSaveModeEnabled", "0"),
    ("SavePowerNowEnabled", "0"),
    ("EnableSavePowerNow", "0"),
    ("EEELinkAdvertisement", "0"),
    ("EeePhyEnable", "0"),
    ("PowerDownPll", "0"),
    ("ULPMode", "0"),
    ("DMACoalescing", "0"),
    ("*RSS", "1"),
];

/// GUID (`{…}`) of the wired or Wi-Fi adapter that carries the default route.
pub fn active_adapter() -> Option<String> {
    use windows_sys::Win32::NetworkManagement::IpHelper::*;
    use windows_sys::Win32::NetworkManagement::Ndis::IfOperStatusUp;
    use windows_sys::Win32::Networking::WinSock::AF_UNSPEC;
    let flags = GAA_FLAG_INCLUDE_GATEWAYS | GAA_FLAG_SKIP_ANYCAST | GAA_FLAG_SKIP_MULTICAST | GAA_FLAG_SKIP_DNS_SERVER;
    let mut size = 32 * 1024u32;
    for _ in 0..4 {
        // `u64` keeps the buffer aligned for the adapter structs.
        let mut buf = vec![0u64; (size as usize).div_ceil(8)];
        let head = buf.as_mut_ptr().cast::<IP_ADAPTER_ADDRESSES_LH>();
        // SAFETY: the buffer is aligned and `size` bytes long.
        let rc = unsafe { GetAdaptersAddresses(u32::from(AF_UNSPEC), flags, std::ptr::null(), head, &mut size) };
        match rc {
            0 => {}
            111 => continue, // ERROR_BUFFER_OVERFLOW: `size` now holds what is needed.
            _ => return None,
        }
        let mut best: Option<(u32, String)> = None;
        let mut next: *const IP_ADAPTER_ADDRESSES_LH = head;
        // SAFETY: the list and its strings live inside `buf`, which outlives this loop.
        unsafe {
            while !next.is_null() {
                let a = &*next;
                next = a.Next;
                let physical = a.IfType == IF_TYPE_ETHERNET_CSMACD || a.IfType == IF_TYPE_IEEE80211;
                if a.OperStatus != IfOperStatusUp || !physical || a.FirstGatewayAddress.is_null() {
                    continue;
                }
                let name = std::ffi::CStr::from_ptr(a.AdapterName.cast()).to_string_lossy().into_owned();
                if best.as_ref().is_none_or(|(metric, _)| a.Ipv4Metric < *metric) {
                    best = Some((a.Ipv4Metric, name));
                }
            }
        }
        return best.map(|(_, name)| name);
    }
    None
}

/// The adapter's own DNS list; empty when it gets DNS from DHCP.
fn static_dns(adapter: &str, v6: bool) -> String {
    let stack = if v6 { "Tcpip6" } else { "Tcpip" };
    let key = format!(r"SYSTEM\CurrentControlSet\Services\{stack}\Parameters\Interfaces\{adapter}");
    read_string(Hive::Hklm, &key, "NameServer").unwrap_or_default()
}

fn dns_servers(dns: DnsPresetId) -> (&'static str, &'static str) {
    match dns {
        DnsPresetId::Auto => ("", ""),
        DnsPresetId::Cloudflare => ("1.1.1.1,1.0.0.1", "2606:4700:4700::1111,2606:4700:4700::1001"),
        DnsPresetId::Google => ("8.8.8.8,8.8.4.4", "2001:4860:4860::8888,2001:4860:4860::8844"),
        DnsPresetId::Quad9 => ("9.9.9.9,149.112.112.112", "2620:fe::fe,2620:fe::9"),
    }
}

/// The preset now in use, or `None` for a custom DNS server.
pub fn current_dns() -> Option<DnsPresetId> {
    let servers = static_dns(&active_adapter()?, false);
    let first = servers.split([',', ' ']).next().unwrap_or("").trim();
    [DnsPresetId::Auto, DnsPresetId::Cloudflare, DnsPresetId::Google, DnsPresetId::Quad9]
        .into_iter()
        .find(|p| dns_servers(*p).0.split(',').next() == Some(first))
}

fn set_dns(adapter: &str, servers: &str, v6: bool) -> Result<(), String> {
    use windows_sys::Win32::NetworkManagement::IpHelper::{
        DNS_INTERFACE_SETTINGS, DNS_INTERFACE_SETTINGS_VERSION1, DNS_SETTING_IPV6, DNS_SETTING_NAMESERVER,
    };
    use windows_sys::core::GUID;
    type SetFn = unsafe extern "system" fn(GUID, *const DNS_INTERFACE_SETTINGS) -> u32;
    if !live() {
        return Ok(());
    }
    let guid = parse_guid(adapter).ok_or("The network adapter could not be identified")?;
    // Resolved at runtime because Windows builds before 2004 do not have it.
    let set = crate::sys::admin::load_proc("iphlpapi.dll", c"SetInterfaceDnsSettings")
        .ok_or("Changing DNS needs Windows 10 version 2004 or newer")?;
    let mut list = wide(servers);
    let mut settings = DNS_INTERFACE_SETTINGS {
        Version: DNS_INTERFACE_SETTINGS_VERSION1,
        Flags: u64::from(DNS_SETTING_NAMESERVER),
        NameServer: list.as_mut_ptr(),
        ..Default::default()
    };
    if v6 {
        settings.Flags |= u64::from(DNS_SETTING_IPV6);
    }
    // SAFETY: the export has this documented signature; `list` outlives the call.
    let rc = unsafe {
        let set: SetFn = std::mem::transmute(set);
        set(GUID::from_u128(guid), &settings)
    };
    if rc == 0 { Ok(()) } else { Err(win_error("Changing DNS", rc)) }
}

fn flush_dns() {
    let _ = run_hidden("ipconfig.exe", &["/flushdns"]);
}

/// Points the active adapter at a DNS preset; `Auto` goes back to the router's DNS.
pub fn apply_dns_preset(dns: DnsPresetId, journal: &mut BackupJournal) -> Result<(), String> {
    let adapter = active_adapter().ok_or("No active network adapter found")?;
    if !journal.original_network.iter().any(|b| b.adapter_guid == adapter) {
        journal.original_network.push(NetworkBackup {
            dns_v4: static_dns(&adapter, false),
            dns_v6: static_dns(&adapter, true),
            adapter_guid: adapter.clone(),
        });
        journal.save()?;
    }
    let (v4, v6) = dns_servers(dns);
    set_dns(&adapter, v4, false)?;
    // IPv6 can be unbound from the adapter, in which case nothing resolves through it anyway.
    let _ = set_dns(&adapter, v6, true);
    flush_dns();
    Ok(())
}

/// Registry key of the adapter's driver settings.
fn driver_key(adapter: &str) -> Option<String> {
    subkeys(Hive::Hklm, NET_CLASS)
        .into_iter()
        .map(|k| format!("{NET_CLASS}\\{k}"))
        .find(|k| read_string(Hive::Hklm, k, "NetCfgInstanceId").is_some_and(|id| id.eq_ignore_ascii_case(adapter)))
}

/// New driver settings are read when the adapter starts, which drops the connection briefly.
fn restart_adapter(driver: &str) {
    if let Some(device) = read_string(Hive::Hklm, driver, "DeviceInstanceID") {
        let _ = run_hidden("pnputil.exe", &["/restart-device", &device]);
    }
}

fn autotuning_level() -> Option<String> {
    let out = query_hidden(
        "powershell.exe",
        &["-NoProfile", "-NonInteractive", "-Command", "(Get-NetTCPSetting -SettingName Internet).AutoTuningLevelLocal"],
    )
    .ok()?;
    let level = String::from_utf8_lossy(&out.stdout).trim().to_lowercase();
    ["disabled", "highlyrestricted", "restricted", "normal", "experimental"]
        .contains(&level.as_str())
        .then_some(level)
}

fn set_autotuning(level: &str) -> Result<(), String> {
    run_hidden("netsh.exe", &["int", "tcp", "set", "global", &format!("autotuninglevel={level}")])
}

fn write_network_reg(journal: &mut BackupJournal, key: &RegKey, value: &RegOriginalValue) -> Result<(), String> {
    let id = key.journal_key();
    if !journal.network_keys.contains(&id) {
        journal.network_keys.push(id);
    }
    journal.write_reg(&WinReg, key, value)
}

pub fn network_optimized() -> bool {
    read_dword(Hive::Hklm, MULTIMEDIA, THROTTLING) == Some(u32::MAX)
}

/// Lifts the multimedia packet throttle, keeps TCP window scaling on, and stops the active
/// adapter's power saving features.
pub fn apply_network_optimizations(journal: &mut BackupJournal) -> Result<(), String> {
    write_network_reg(journal, &RegKey::new(Hive::Hklm, MULTIMEDIA, THROTTLING), &RegOriginalValue::Dword(u32::MAX))?;
    if let Some(level) = autotuning_level().filter(|l| l != "normal") {
        if journal.original_tcp_autotuning.is_none() {
            journal.original_tcp_autotuning = Some(level);
            journal.save()?;
        }
        set_autotuning("normal")?;
    }
    let Some(driver) = active_adapter().and_then(|a| driver_key(&a)) else { return Ok(()) };
    let mut changed = false;
    for (keyword, want) in NIC_KEYWORDS {
        let target = match read_value(Hive::Hklm, &driver, keyword) {
            Ok(RegOriginalValue::String(v)) if v != want => RegOriginalValue::String(want.into()),
            Ok(RegOriginalValue::Dword(v)) if v.to_string() != want => {
                RegOriginalValue::Dword(want.parse().unwrap_or(0))
            }
            _ => continue,
        };
        write_network_reg(journal, &RegKey::new(Hive::Hklm, driver.as_str(), keyword), &target)?;
        changed = true;
    }
    if changed {
        restart_adapter(&driver);
    }
    Ok(())
}

// ---------------------------------------------------------------- General cards about the network

const TCP_INTERFACES: &str = r"SYSTEM\CurrentControlSet\Services\Tcpip\Parameters\Interfaces";
const ACK: &str = "TcpAckFrequency";
const MODERATION: &str = "*InterruptModeration";

/// Values called `name` below `parent` that Tear changed, whichever adapter they belong to. The
/// Network tab's own values live in `network_keys` and are not listed.
pub fn changed_values(journal: &BackupJournal, parent: &str, name: &str) -> Vec<RegKey> {
    journal
        .registry_originals
        .keys()
        .filter(|id| !journal.network_keys.contains(id))
        .filter_map(|id| RegKey::parse(id))
        .filter(|k| k.name == name && k.subkey.starts_with(parent))
        .collect()
}

/// Acknowledges every TCP packet at once on all adapters. Windows reads this when it starts.
/// The `TCPNoDelay` value guides pair with it is not read by the Windows 11 network driver.
pub fn set_instant_ack(on: bool, journal: &mut BackupJournal) -> Result<(), String> {
    if on {
        for interface in subkeys(Hive::Hklm, TCP_INTERFACES) {
            let key = RegKey::new(Hive::Hklm, format!("{TCP_INTERFACES}\\{interface}"), ACK);
            journal.write_reg(&WinReg, &key, &RegOriginalValue::Dword(1))?;
        }
    } else {
        for key in changed_values(journal, TCP_INTERFACES, ACK) {
            journal.restore_reg(&WinReg, &key)?;
        }
    }
    Ok(())
}

/// Back to how Windows ships, for values another tool set.
pub fn reset_instant_ack(journal: &mut BackupJournal) -> Result<(), String> {
    for interface in subkeys(Hive::Hklm, TCP_INTERFACES) {
        let key = RegKey::new(Hive::Hklm, format!("{TCP_INTERFACES}\\{interface}"), ACK);
        if read_dword(key.hive, &key.subkey, ACK) == Some(1) {
            journal.write_reg(&WinReg, &key, &RegOriginalValue::Absent)?;
        }
    }
    Ok(())
}

/// Looks at the adapter in use, or at any of them while the PC is offline.
pub fn instant_ack_on() -> bool {
    let on = |interface: &str| read_dword(Hive::Hklm, &format!("{TCP_INTERFACES}\\{interface}"), ACK) == Some(1);
    match active_adapter() {
        Some(adapter) => on(&adapter),
        None => subkeys(Hive::Hklm, TCP_INTERFACES).iter().any(|i| on(i)),
    }
}

pub fn instant_ack_changed(journal: &BackupJournal) -> bool {
    !changed_values(journal, TCP_INTERFACES, ACK).is_empty()
}

/// The active adapter's interrupt moderation, or `None` when its driver has no such setting.
pub fn interrupt_moderation() -> Option<String> {
    let driver = active_adapter().and_then(|a| driver_key(&a))?;
    match read_value(Hive::Hklm, &driver, MODERATION).ok()? {
        RegOriginalValue::String(v) => Some(v),
        RegOriginalValue::Dword(v) => Some(v.to_string()),
        _ => None,
    }
}

pub fn set_interrupt_moderation_off(off: bool, journal: &mut BackupJournal) -> Result<(), String> {
    if !off {
        for key in changed_values(journal, NET_CLASS, MODERATION) {
            journal.restore_reg(&WinReg, &key)?;
            restart_adapter(&key.subkey);
        }
        return Ok(());
    }
    write_interrupt_moderation(0, journal)
}

/// Every driver that has this setting ships with it on.
pub fn reset_interrupt_moderation(journal: &mut BackupJournal) -> Result<(), String> {
    write_interrupt_moderation(1, journal)
}

fn write_interrupt_moderation(value: u32, journal: &mut BackupJournal) -> Result<(), String> {
    let driver = active_adapter().and_then(|a| driver_key(&a)).ok_or("No active network adapter found")?;
    let target = match read_value(Hive::Hklm, &driver, MODERATION)? {
        RegOriginalValue::String(_) => RegOriginalValue::String(value.to_string()),
        RegOriginalValue::Dword(_) => RegOriginalValue::Dword(value),
        _ => return Err("This network adapter's driver does not offer this setting".into()),
    };
    journal.write_reg(&WinReg, &RegKey::new(Hive::Hklm, driver.as_str(), MODERATION), &target)?;
    restart_adapter(&driver);
    Ok(())
}

pub fn interrupt_moderation_changed(journal: &BackupJournal) -> bool {
    !changed_values(journal, NET_CLASS, MODERATION).is_empty()
}

/// Puts back DNS, TCP and adapter settings. Returns how many things were restored.
pub fn reset_network(journal: &mut BackupJournal) -> Result<usize, String> {
    let mut undone = 0;
    let mut drivers: Vec<String> = Vec::new();
    for id in journal.network_keys.clone() {
        if let Some(key) = RegKey::parse(&id) {
            undone += usize::from(journal.restore_reg(&WinReg, &key)?);
            if key.subkey.starts_with(NET_CLASS) && !drivers.contains(&key.subkey) {
                drivers.push(key.subkey);
            }
        }
        journal.network_keys.retain(|k| *k != id);
    }
    if let Some(level) = journal.original_tcp_autotuning.clone() {
        set_autotuning(&level)?;
        journal.original_tcp_autotuning = None;
        undone += 1;
    }
    for backup in journal.original_network.clone() {
        set_dns(&backup.adapter_guid, &backup.dns_v4, false)?;
        let _ = set_dns(&backup.adapter_guid, &backup.dns_v6, true);
        journal.original_network.retain(|b| b.adapter_guid != backup.adapter_guid);
        undone += 1;
    }
    journal.save()?;
    drivers.iter().for_each(|d| restart_adapter(d));
    if undone > 0 {
        flush_dns();
    }
    Ok(undone)
}
