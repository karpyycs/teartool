//! Real live Windows PC telemetry: CPU %, RAM GB, NVML GPU %/temp/VRAM (PDH without
//! NVML), and CPU temperature from one streaming PowerShell child. Unsafe Win32 calls are
//! confined here.
#![allow(unsafe_code)]
#![allow(unsafe_op_in_unsafe_fn)]

use std::os::windows::process::CommandExt;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Receiver;
use std::time::Duration;

use crate::data::telemetry::LiveTelemetrySample;

pub const LIVE_STEP_SECS: f64 = 1.0;

#[repr(C)]
struct NvmlUtilization {
    gpu: u32,
    memory: u32,
}

#[repr(C)]
struct NvmlMemory {
    total: u64,
    free: u64,
    used: u64,
}

struct CpuTimes {
    idle: u64,
    kernel: u64,
    user: u64,
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

unsafe fn read_cpu_times() -> Option<CpuTimes> {
    use windows_sys::Win32::System::Threading::GetSystemTimes;
    let mut idle: windows_sys::Win32::Foundation::FILETIME = std::mem::zeroed();
    let mut kernel: windows_sys::Win32::Foundation::FILETIME = std::mem::zeroed();
    let mut user: windows_sys::Win32::Foundation::FILETIME = std::mem::zeroed();
    if GetSystemTimes(&mut idle, &mut kernel, &mut user) == 0 {
        return None;
    }
    let ft = |f: &windows_sys::Win32::Foundation::FILETIME| -> u64 {
        (f.dwLowDateTime as u64) | ((f.dwHighDateTime as u64) << 32)
    };
    Some(CpuTimes {
        idle: ft(&idle),
        kernel: ft(&kernel),
        user: ft(&user),
    })
}

unsafe fn cpu_usage_percent(base: &CpuTimes) -> f32 {
    let now = read_cpu_times();
    let Some(cur) = now else { return 0.0 };
    let idle_d = cur.idle.saturating_sub(base.idle) as f64;
    let kernel_d = cur.kernel.saturating_sub(base.kernel) as f64;
    let user_d = cur.user.saturating_sub(base.user) as f64;
    let total_d = kernel_d + user_d;
    if total_d <= 0.0 { return 0.0; }
    let busy = total_d - idle_d;
    ((busy / total_d) * 100.0).clamp(0.0, 100.0) as f32
}

unsafe fn read_ram() -> (f32, f32, f32) {
    use windows_sys::Win32::System::SystemInformation::*;
    let mut mem: MEMORYSTATUSEX = std::mem::zeroed();
    mem.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as u32;
    if GlobalMemoryStatusEx(&mut mem) == 0 {
        return (0.0, 0.0, 0.0);
    }
    let total_gb = mem.ullTotalPhys as f32 / 1024.0 / 1024.0 / 1024.0;
    let avail_gb = mem.ullAvailPhys as f32 / 1024.0 / 1024.0 / 1024.0;
    let used_gb = (total_gb - avail_gb).max(0.0);
    let usage = if total_gb > 0.0 { used_gb / total_gb * 100.0 } else { 0.0 };
    (used_gb, total_gb, usage as f32)
}

type NvmlFn0 = unsafe extern "system" fn() -> i32;
type NvmlHandleFn = unsafe extern "system" fn(u32, *mut usize) -> i32;
type NvmlTempFn = unsafe extern "system" fn(usize, i32, *mut u32) -> i32;
type NvmlUtilFn = unsafe extern "system" fn(usize, *mut NvmlUtilization) -> i32;
type NvmlMemFn = unsafe extern "system" fn(usize, *mut NvmlMemory) -> i32;

/// One NVML session, opened once and closed on drop.
struct Nvml {
    lib: windows_sys::Win32::Foundation::HMODULE,
    dev: usize,
    get_temperature: Option<NvmlTempFn>,
    get_utilization: Option<NvmlUtilFn>,
    get_memory: Option<NvmlMemFn>,
    shutdown: NvmlFn0,
}

impl Drop for Nvml {
    fn drop(&mut self) {
        // SAFETY: `load_nvml` only builds an `Nvml` after `nvmlInit_v2` succeeded on this library.
        unsafe {
            (self.shutdown)();
            windows_sys::Win32::Foundation::FreeLibrary(self.lib);
        }
    }
}

struct GpuSample {
    usage: Option<f32>,
    temp_c: Option<f32>,
    vram_used_gb: f32,
    vram_total_gb: f32,
}

unsafe fn load_nvml() -> Option<Nvml> {
    use windows_sys::Win32::Foundation::FreeLibrary;
    use windows_sys::Win32::System::LibraryLoader::*;
    let candidates = [
        wide("nvml.dll"),
        wide("C:\\Program Files\\NVIDIA Corporation\\NVSMI\\nvml.dll"),
    ];
    let lib = candidates
        .iter()
        .map(|c| LoadLibraryW(c.as_ptr()))
        .find(|h| !h.is_null())?;
    let init = GetProcAddress(lib, c"nvmlInit_v2".as_ptr().cast());
    let by_index = GetProcAddress(lib, c"nvmlDeviceGetHandleByIndex_v2".as_ptr().cast());
    let shutdown = GetProcAddress(lib, c"nvmlShutdown".as_ptr().cast());
    let (Some(init), Some(by_index), Some(shutdown)) = (init, by_index, shutdown) else {
        FreeLibrary(lib);
        return None;
    };
    let init: NvmlFn0 = std::mem::transmute(init);
    let by_index: NvmlHandleFn = std::mem::transmute(by_index);
    let shutdown: NvmlFn0 = std::mem::transmute(shutdown);
    if init() != 0 {
        FreeLibrary(lib);
        return None;
    }
    let proc = |name: &std::ffi::CStr| GetProcAddress(lib, name.as_ptr().cast());
    let mut nvml = Nvml {
        lib,
        dev: 0,
        get_temperature: proc(c"nvmlDeviceGetTemperature")
            .map(|f| std::mem::transmute::<_, NvmlTempFn>(f)),
        get_utilization: proc(c"nvmlDeviceGetUtilizationRates")
            .map(|f| std::mem::transmute::<_, NvmlUtilFn>(f)),
        get_memory: proc(c"nvmlDeviceGetMemoryInfo")
            .map(|f| std::mem::transmute::<_, NvmlMemFn>(f)),
        shutdown,
    };
    // Dropping `nvml` on failure shuts the session down.
    (by_index(0, &mut nvml.dev) == 0).then_some(nvml)
}

unsafe fn nvml_poll(nvml: &Nvml) -> GpuSample {
    const GB: f32 = 1024.0 * 1024.0 * 1024.0;
    let mut temp: u32 = 0;
    let mut util = NvmlUtilization { gpu: 0, memory: 0 };
    let mut mem = NvmlMemory { total: 0, free: 0, used: 0 };
    let temp_ok = nvml.get_temperature.is_some_and(|f| f(nvml.dev, 0, &mut temp) == 0);
    let util_ok = nvml.get_utilization.is_some_and(|f| f(nvml.dev, &mut util) == 0);
    let mem_ok = nvml.get_memory.is_some_and(|f| f(nvml.dev, &mut mem) == 0);
    GpuSample {
        usage: util_ok.then_some(util.gpu as f32),
        temp_c: temp_ok.then_some(temp as f32),
        vram_used_gb: if mem_ok { mem.used as f32 / GB } else { 0.0 },
        vram_total_gb: if mem_ok { mem.total as f32 / GB } else { 0.0 },
    }
}

/// In-process GPU 3D utilization for PCs without NVML (AMD/Intel).
struct PdhGpu {
    query: windows_sys::Win32::System::Performance::PDH_HQUERY,
    counter: windows_sys::Win32::System::Performance::PDH_HCOUNTER,
}

impl Drop for PdhGpu {
    fn drop(&mut self) {
        // SAFETY: `query` came from a successful `PdhOpenQueryW`.
        unsafe {
            windows_sys::Win32::System::Performance::PdhCloseQuery(self.query);
        }
    }
}

impl PdhGpu {
    unsafe fn open() -> Option<Self> {
        use windows_sys::Win32::System::Performance::*;
        let mut query = std::ptr::null_mut();
        if PdhOpenQueryW(std::ptr::null(), 0, &mut query) != 0 {
            return None;
        }
        let mut gpu = Self { query, counter: std::ptr::null_mut() };
        let path = wide("\\GPU Engine(*engtype_3D)\\Utilization Percentage");
        if PdhAddEnglishCounterW(query, path.as_ptr(), 0, &mut gpu.counter) != 0 {
            return None;
        }
        // Rate counters need two collections; this first one only sets the baseline.
        PdhCollectQueryData(query);
        Some(gpu)
    }

    unsafe fn poll(&self) -> Option<f32> {
        use windows_sys::Win32::System::Performance::*;
        if PdhCollectQueryData(self.query) != 0 {
            return None;
        }
        let (mut bytes, mut count) = (0u32, 0u32);
        PdhGetFormattedCounterArrayW(self.counter, PDH_FMT_DOUBLE, &mut bytes, &mut count, std::ptr::null_mut());
        if bytes == 0 {
            return None;
        }
        // The item array is followed by its strings, so size by bytes but align for the items.
        let item = std::mem::size_of::<PDH_FMT_COUNTERVALUE_ITEM_W>();
        let mut buf: Vec<PDH_FMT_COUNTERVALUE_ITEM_W> = Vec::with_capacity((bytes as usize).div_ceil(item));
        if PdhGetFormattedCounterArrayW(self.counter, PDH_FMT_DOUBLE, &mut bytes, &mut count, buf.as_mut_ptr()) != 0 {
            return None;
        }
        let items = std::slice::from_raw_parts(buf.as_ptr(), count as usize);
        let sum: f64 = items
            .iter()
            .filter(|i| i.FmtValue.CStatus == PDH_CSTATUS_VALID_DATA || i.FmtValue.CStatus == PDH_CSTATUS_NEW_DATA)
            .map(|i| i.FmtValue.Anonymous.doubleValue)
            .sum();
        Some(sum.clamp(0.0, 100.0) as f32)
    }
}

/// Reads sensors every 3 s and prints `cpu;gpu`, either side empty when unknown.
const TEMP_SCRIPT: &str = r#"
$ErrorActionPreference = 'Stop'
[System.Threading.Thread]::CurrentThread.CurrentCulture = [System.Globalization.CultureInfo]::InvariantCulture
function Max-Sensor($pattern) {
  foreach ($ns in 'root\LibreHardwareMonitor', 'root\OpenHardwareMonitor') {
    try {
      $v = (Get-WmiObject -Namespace $ns -Class Sensor | Where-Object { $_.SensorType -eq 'Temperature' -and $_.Name -match $pattern } | Measure-Object -Property Value -Maximum).Maximum
      if ($null -ne $v) { return [math]::Round($v, 1) }
    } catch {}
  }
}
while ($true) {
  $cpu = Max-Sensor 'CPU Package|Core \(Tctl/Tdie\)|Tctl|^CPU|Core Average'
  if ($null -eq $cpu) {
    try {
      $z = Get-WmiObject -Namespace root\wmi -Class MSAcpi_ThermalZoneTemperature | Select-Object -First 1
      if ($null -ne $z) { $cpu = [math]::Round(($z.CurrentTemperature / 10.0) - 273.15, 1) }
    } catch {}
  }
  $gpu = Max-Sensor 'GPU'
  try { [Console]::Out.WriteLine("$cpu;$gpu"); [Console]::Out.Flush() } catch { exit }
  Start-Sleep -Seconds 3
}
"#;

/// One long-lived hidden PowerShell that streams temperatures, instead of a process per sample.
/// It is killed on drop, and exits by itself if Tear goes away and the pipe breaks.
struct TempProbe {
    child: std::process::Child,
    lines: Receiver<(Option<f32>, Option<f32>)>,
    last: (Option<f32>, Option<f32>),
    empty: u32,
}

impl Drop for TempProbe {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn parse_temp_line(line: &str) -> (Option<f32>, Option<f32>) {
    let (cpu, gpu) = line.trim().split_once(';').unwrap_or((line.trim(), ""));
    let parse = |v: &str, max: f32| v.trim().parse::<f32>().ok().filter(|t| (20.0..=max).contains(t));
    (parse(cpu, 115.0), parse(gpu, 110.0))
}

impl TempProbe {
    fn spawn() -> Option<Self> {
        use std::io::BufRead;
        use std::process::{Command, Stdio};
        let mut child = Command::new("powershell.exe")
            .args(["-NoProfile", "-NonInteractive", "-Command", TEMP_SCRIPT])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .creation_flags(crate::sys::CREATE_NO_WINDOW)
            .spawn()
            .ok()?;
        let stdout = child.stdout.take()?;
        let (tx, lines) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            for line in std::io::BufReader::new(stdout).lines().map_while(Result::ok) {
                if tx.send(parse_temp_line(&line)).is_err() {
                    break;
                }
            }
        });
        Some(Self { child, lines, last: (None, None), empty: 0 })
    }

    /// Latest readings, and whether this PC has shown no sensor at all so far.
    fn poll(&mut self) -> ((Option<f32>, Option<f32>), bool) {
        while let Ok(sample) = self.lines.try_recv() {
            if sample == (None, None) {
                self.empty += 1;
            } else {
                self.empty = 0;
            }
            self.last = sample;
        }
        (self.last, self.empty >= 3)
    }
}

/// Samples once a second while `home_active` is set; off Home it queries nothing at all.
pub fn start_live_telemetry(home_active: Arc<AtomicBool>) -> Receiver<LiveTelemetrySample> {
    let (tx, rx) = std::sync::mpsc::channel::<LiveTelemetrySample>();
    std::thread::spawn(move || {
        // SAFETY: every call below follows its documented contract; handles are owned by this thread.
        unsafe {
            let nvml = load_nvml();
            let pdh = if nvml.is_none() { PdhGpu::open() } else { None };
            let mut temps = TempProbe::spawn();
            let mut no_sensors = false;
            let mut base = read_cpu_times();
            std::thread::sleep(Duration::from_millis(250));
            loop {
                if !home_active.load(Ordering::Relaxed) {
                    temps = None;
                    // Up to 2 s asleep, but back quickly when Home is opened again.
                    for _ in 0..20 {
                        std::thread::sleep(Duration::from_millis(100));
                        if home_active.load(Ordering::Relaxed) {
                            base = read_cpu_times();
                            std::thread::sleep(Duration::from_millis(250));
                            break;
                        }
                    }
                    continue;
                }
                if temps.is_none() && !no_sensors {
                    temps = TempProbe::spawn();
                }
                let mut wmi = (None, None);
                if let Some(probe) = temps.as_mut() {
                    let (latest, give_up) = probe.poll();
                    wmi = latest;
                    if give_up {
                        no_sensors = true;
                        temps = None;
                    }
                }
                let cpu_usage = base.as_ref().map_or(0.0, |b| cpu_usage_percent(b));
                base = read_cpu_times();
                let mut sample = system_sample(cpu_usage, nvml.as_ref());
                if let Some(pdh) = pdh.as_ref() {
                    sample.gpu_usage = pdh.poll();
                }
                sample.cpu_temp_c = wmi.0;
                sample.gpu_temp_c = sample.gpu_temp_c.or(wmi.1);
                if tx.send(sample).is_err() {
                    break;
                }
                crate::sys::wake_ui();
                std::thread::sleep(Duration::from_secs_f64(LIVE_STEP_SECS));
            }
        }
    });
    rx
}

unsafe fn system_sample(cpu_usage: f32, nvml: Option<&Nvml>) -> LiveTelemetrySample {
    let (ram_used_gb, ram_total_gb, ram_usage) = read_ram();
    let gpu = nvml.map(|n| nvml_poll(n));
    LiveTelemetrySample {
        cpu_usage,
        gpu_usage: gpu.as_ref().and_then(|g| g.usage),
        ram_used_gb,
        ram_total_gb,
        ram_usage,
        cpu_temp_c: None,
        gpu_temp_c: gpu.as_ref().and_then(|g| g.temp_c),
        vram_used_gb: gpu.as_ref().map_or(0.0, |g| g.vram_used_gb),
        vram_total_gb: gpu.as_ref().map_or(0.0, |g| g.vram_total_gb),
    }
}

/// One in-process sample. Starts no PowerShell, so CPU temperature stays `None`.
#[cfg(test)]
pub fn sample_once_for_test() -> LiveTelemetrySample {
    // SAFETY: as in `start_live_telemetry`.
    unsafe {
        let base = read_cpu_times();
        std::thread::sleep(Duration::from_millis(250));
        let cpu_usage = base.as_ref().map_or(0.0, |b| cpu_usage_percent(b));
        let nvml = load_nvml();
        let mut sample = system_sample(cpu_usage, nvml.as_ref());
        // Two polls through the same session prove it survives between samples.
        if let Some(n) = nvml.as_ref() {
            sample.gpu_usage = nvml_poll(n).usage;
        }
        sample
    }
}

/// PDH GPU utilization on its own, for the smoke test on PCs where NVML normally wins.
#[cfg(test)]
pub fn pdh_gpu_usage_for_test() -> Option<f32> {
    // SAFETY: as in `start_live_telemetry`.
    unsafe {
        let pdh = PdhGpu::open()?;
        std::thread::sleep(Duration::from_millis(300));
        pdh.poll()
    }
}
