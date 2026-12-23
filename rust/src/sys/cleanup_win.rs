//! Real C: usage and safe cleanup of temporary files.
#![allow(unsafe_code)]

use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::sys::{live, wide};

const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;

/// Temp folders are in use by running programs and installers, so newer files stay.
const TEMP_MIN_AGE: Duration = Duration::from_secs(24 * 60 * 60);

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct StorageInfo {
    pub total_gb: f32,
    pub used_gb: f32,
    /// Everything cleanup can free, shader caches included.
    pub cache_mb: f32,
    /// The part of `cache_mb` that games would have to rebuild.
    pub shader_mb: f32,
}

struct CacheDir {
    path: PathBuf,
    min_age: Duration,
    shader: bool,
}

/// `%TEMP%` comes from the environment, so make sure it really is a temp folder before
/// anything in it is deleted.
fn is_temp_folder(path: &Path) -> bool {
    path.is_absolute()
        && path.components().count() >= 4
        && path.file_name().is_some_and(|n| n.eq_ignore_ascii_case("temp") || n.eq_ignore_ascii_case("tmp"))
}

fn cache_dirs() -> Vec<CacheDir> {
    let env = |name: &str| std::env::var_os(name).map(PathBuf::from);
    let mut out = Vec::new();
    let mut add = |path: PathBuf, min_age, shader| out.push(CacheDir { path, min_age, shader });
    if let Some(temp) = env("TEMP").filter(|p| is_temp_folder(p)) {
        add(temp, TEMP_MIN_AGE, false);
    }
    if let Some(windows) = env("SystemRoot") {
        add(windows.join("Temp"), TEMP_MIN_AGE, false);
        add(windows.join(r"SoftwareDistribution\Download"), TEMP_MIN_AGE, false);
    }
    if let Some(local) = env("LOCALAPPDATA") {
        add(local.join("CrashDumps"), Duration::ZERO, false);
        for dir in [r"NVIDIA\DXCache", r"NVIDIA\GLCache", "D3DSCache", r"AMD\DxCache"] {
            add(local.join(dir), Duration::ZERO, true);
        }
    }
    out
}

fn is_link(path: &Path) -> bool {
    std::fs::symlink_metadata(path).map_or(true, |m| m.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0)
}

/// Visits every old-enough file under `root` and returns the bytes `each` accepted. Junctions
/// and symlinks are never entered; they are passed to `on_link` instead.
fn walk(
    root: &Path,
    min_age: Duration,
    each: &mut dyn FnMut(&Path) -> bool,
    on_link: &mut dyn FnMut(&Path, bool),
    on_dir_done: &mut dyn FnMut(&Path),
) -> u64 {
    if is_link(root) {
        return 0;
    }
    let Ok(entries) = std::fs::read_dir(root) else { return 0 };
    let mut bytes = 0;
    for entry in entries.flatten() {
        let path = entry.path();
        // On Windows this is the entry itself, never a link's target.
        let Ok(meta) = entry.metadata() else { continue };
        if meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            on_link(&path, meta.file_attributes() & 0x10 != 0);
        } else if meta.is_dir() {
            bytes += walk(&path, min_age, each, on_link, on_dir_done);
            on_dir_done(&path);
        } else {
            let age = meta.modified().ok().and_then(|t| t.elapsed().ok()).unwrap_or(Duration::ZERO);
            if age >= min_age && each(&path) {
                bytes += meta.len();
            }
        }
    }
    bytes
}

fn measure(dir: &CacheDir) -> u64 {
    walk(&dir.path, dir.min_age, &mut |_| true, &mut |_, _| {}, &mut |_| {})
}

/// Deletes what [`measure`] counts. Files in use fail to delete and are left alone, a link is
/// removed without touching its target, and the folder itself stays.
fn delete_contents(root: &Path, min_age: Duration) -> u64 {
    walk(
        root,
        min_age,
        &mut |file| std::fs::remove_file(file).is_ok(),
        &mut |link, is_dir| {
            if min_age.is_zero() {
                let _ = if is_dir { std::fs::remove_dir(link) } else { std::fs::remove_file(link) };
            }
        },
        // Only succeeds once the folder is empty.
        &mut |dir| {
            if min_age.is_zero() {
                let _ = std::fs::remove_dir(dir);
            }
        },
    )
}

fn recycle_bin_bytes() -> u64 {
    use windows_sys::Win32::UI::Shell::{SHQUERYRBINFO, SHQueryRecycleBinW};
    let mut info = SHQUERYRBINFO { cbSize: std::mem::size_of::<SHQUERYRBINFO>() as u32, i64Size: 0, i64NumItems: 0 };
    // SAFETY: `info` carries its size; a null root means every drive, like the emptying call.
    let hr = unsafe { SHQueryRecycleBinW(std::ptr::null(), &mut info) };
    if hr == 0 { info.i64Size.max(0) as u64 } else { 0 }
}

/// Total and used gigabytes of C:.
pub fn disk_usage_gb() -> Option<(f32, f32)> {
    use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
    const GB: f64 = 1024.0 * 1024.0 * 1024.0;
    let (mut total, mut free) = (0u64, 0u64);
    // SAFETY: the path is null-terminated and both out pointers are valid.
    let ok = unsafe { GetDiskFreeSpaceExW(wide("C:\\").as_ptr(), std::ptr::null_mut(), &mut total, &mut free) };
    (ok != 0 && total > 0).then(|| ((total as f64 / GB) as f32, (total.saturating_sub(free) as f64 / GB) as f32))
}

pub fn scan_storage_breakdown() -> Option<StorageInfo> {
    const MB: f64 = 1024.0 * 1024.0;
    let (total_gb, used_gb) = disk_usage_gb()?;
    let (mut cache, mut shader) = (recycle_bin_bytes(), 0);
    for dir in cache_dirs() {
        let bytes = measure(&dir);
        cache += bytes;
        if dir.shader {
            shader += bytes;
        }
    }
    Some(StorageInfo {
        total_gb,
        used_gb,
        cache_mb: (cache as f64 / MB) as f32,
        shader_mb: (shader as f64 / MB) as f32,
    })
}

/// Deletes temporary files, old update downloads and crash dumps. The Recycle Bin and shader
/// caches (games stutter while they rebuild them) only go when asked. Returns bytes freed.
pub fn run_disk_cleanup(include_shader_caches: bool, empty_recycle_bin: bool) -> u64 {
    use windows_sys::Win32::UI::Shell::{
        SHERB_NOCONFIRMATION, SHERB_NOPROGRESSUI, SHERB_NOSOUND, SHEmptyRecycleBinW,
    };
    if !live() {
        return 0;
    }
    let mut freed: u64 = cache_dirs()
        .iter()
        .filter(|d| include_shader_caches || !d.shader)
        .map(|d| delete_contents(&d.path, d.min_age))
        .sum();
    let bin = if empty_recycle_bin { recycle_bin_bytes() } else { 0 };
    if bin > 0 {
        // SAFETY: null window and root mean "all drives, no UI owner".
        let hr = unsafe {
            SHEmptyRecycleBinW(
                std::ptr::null_mut(), std::ptr::null(),
                SHERB_NOCONFIRMATION | SHERB_NOPROGRESSUI | SHERB_NOSOUND,
            )
        };
        if hr == 0 {
            freed += bin;
        }
    }
    freed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cleanup_never_follows_junctions() {
        let base = std::env::temp_dir().join(format!("tear-junction-test-{}", std::process::id()));
        let (cache, precious) = (base.join("cache"), base.join("precious"));
        std::fs::create_dir_all(cache.join("sub")).unwrap();
        std::fs::create_dir_all(&precious).unwrap();
        std::fs::write(precious.join("keep.txt"), "keep").unwrap();
        std::fs::write(cache.join("sub").join("junk.txt"), "junk!").unwrap();
        let link = cache.join("link");
        let made = crate::sys::query_hidden(
            "cmd.exe",
            &["/C", "mklink", "/J", &link.to_string_lossy(), &precious.to_string_lossy()],
        );
        if made.is_ok_and(|o| o.status.success()) {
            assert!(link.join("keep.txt").exists());
            let freed = delete_contents(&cache, Duration::ZERO);
            assert_eq!(freed, 5, "only the real file counts");
            assert!(precious.join("keep.txt").exists(), "a junction target must survive");
            assert!(!link.exists() && !cache.join("sub").exists() && cache.exists());
            // A cache folder that is itself a junction is not entered either.
            let root = base.join("root-link");
            let _ = crate::sys::query_hidden(
                "cmd.exe",
                &["/C", "mklink", "/J", &root.to_string_lossy(), &precious.to_string_lossy()],
            );
            assert_eq!(delete_contents(&root, Duration::ZERO), 0);
            assert!(precious.join("keep.txt").exists());
            let _ = std::fs::remove_dir(&root);
        } else {
            println!("cleanup_never_follows_junctions skipped: junctions are not available here");
        }
        // Fresh files in a temp folder are kept.
        std::fs::write(cache.join("fresh.tmp"), "x").unwrap();
        assert_eq!(delete_contents(&cache, TEMP_MIN_AGE), 0);
        assert!(cache.join("fresh.tmp").exists());
        std::fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    fn only_real_temp_folders_are_cleaned() {
        assert!(is_temp_folder(Path::new(r"C:\Users\me\AppData\Local\Temp")));
        for bad in [r"C:\", r"C:\Temp", r"C:\Users\me", r"Temp", r"C:\Users\me\Documents"] {
            assert!(!is_temp_folder(Path::new(bad)), "{bad}");
        }
    }
}
