#![allow(unsafe_code)]
#![allow(unsafe_op_in_unsafe_fn)]

use std::sync::mpsc;
use std::thread;

pub use windows::*;

pub mod windows {
    use super::*;
    use crate::data::debloat_apps::{AppCategory, InstalledApp};
    use std::os::windows::process::CommandExt;

    pub enum ScanEvent {
        DesktopApps(Vec<InstalledApp>),
        StoreApps(Vec<InstalledApp>),
        IconReady { id: String, width: u32, height: u32, rgba: Vec<u8> },
        Done,
    }

    pub fn start_pc_app_scan() -> mpsc::Receiver<ScanEvent> {
        let (tx, rx) = mpsc::channel();
        thread::spawn(move || {
            // Read here so the first row without an icon does not make the UI thread wait.
            crate::icons::default_windows_app_pixels();
            let desktop = scan_desktop_registry();
            let _ = tx.send(ScanEvent::DesktopApps(desktop.clone()));
            crate::sys::wake_ui();
            for app in &desktop {
                if let Some(src) = app.icon_source.clone() {
                    if let Some((w, h, rgba)) = cached_icon_rgba(&src) {
                        let _ = tx.send(ScanEvent::IconReady { id: app.id.clone(), width: w, height: h, rgba });
                    }
                }
            }
            let store = scan_store_apps();
            let _ = tx.send(ScanEvent::StoreApps(store.clone()));
            for app in &store {
                if let Some(src) = app.icon_source.clone() {
                    if let Some((w, h, rgba)) = cached_icon_rgba(&src) {
                        let _ = tx.send(ScanEvent::IconReady { id: app.id.clone(), width: w, height: h, rgba });
                    }
                }
            }
            let _ = tx.send(ScanEvent::Done);
            crate::sys::wake_ui();
        });
        rx
    }

    pub fn start_uninstall_apps(apps: Vec<InstalledApp>) -> mpsc::Receiver<Vec<String>> {
        let (tx, rx) = mpsc::channel();
        thread::spawn(move || {
            let mut ok = Vec::new();
            for app in &apps {
                let ran = run_uninstall(app);
                if ran { ok.push(app.id.clone()); }
            }
            let _ = tx.send(ok);
            crate::sys::wake_ui();
        });
        rx
    }

    /// Runs the app's own uninstaller and reports whether it says it worked.
    fn run_uninstall(app: &InstalledApp) -> bool {
        if !crate::sys::live() {
            return true;
        }
        match app.category {
            AppCategory::Startup => false,
            AppCategory::Store => {
                let Some(pkg) = &app.package_full_name else { return false };
                let script = format!(
                    "$ErrorActionPreference='Stop'; Remove-AppxPackage -Package '{}'",
                    pkg.replace('\'', "''")
                );
                std::process::Command::new("powershell.exe")
                    .args(["-NoProfile", "-NonInteractive", "-Command", &script])
                    .creation_flags(crate::sys::CREATE_NO_WINDOW)
                    .output()
                    .is_ok_and(|out| out.status.success())
            }
            AppCategory::Desktop => {
                let Some(cmd) = &app.uninstall_cmd else { return false };
                // The registry holds a complete command line. `cmd /S /C "…"` strips only the outer
                // quotes, so quoted paths with spaces reach the uninstaller unchanged.
                std::process::Command::new("cmd.exe")
                    .raw_arg(format!("/S /C \"{cmd}\""))
                    .creation_flags(crate::sys::CREATE_NO_WINDOW)
                    .output()
                    // 3010 and 1641 are Windows Installer's "done, restart needed".
                    .is_ok_and(|out| matches!(out.status.code(), Some(0 | 3010 | 1641)))
            }
        }
    }

    /// The program behind a startup command line, if it exists, to take its icon from.
    pub fn icon_source_from_command(command: &str) -> Option<String> {
        let (path, _) = clean_icon_path(command);
        std::path::Path::new(&path).is_file().then_some(path)
    }

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }


    unsafe fn reg_dword(hkey: windows_sys::Win32::System::Registry::HKEY, name: &str) -> Option<u32> {
        use windows_sys::Win32::System::Registry::*;
        let mut ty = 0u32;
        let mut data: [u8; 4] = [0; 4];
        let mut size = 4u32;
        let n: Vec<u16> = wide(name);
        if RegQueryValueExW(hkey, n.as_ptr(), std::ptr::null_mut(), &mut ty, data.as_mut_ptr(), &mut size) != 0 {
            return None;
        }
        Some(u32::from_le_bytes(data))
    }

    unsafe fn enum_subkeys(hkey: windows_sys::Win32::System::Registry::HKEY) -> Vec<String> {
        use windows_sys::Win32::Foundation::ERROR_NO_MORE_ITEMS;
        use windows_sys::Win32::System::Registry::*;
        let mut out = Vec::new();
        let mut index = 0u32;
        loop {
            let mut name = vec![0u16; 512];
            let mut cc = 512u32;
            let rc = RegEnumKeyExW(hkey, index, name.as_mut_ptr(), &mut cc, std::ptr::null(), std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut());
            if rc == ERROR_NO_MORE_ITEMS { break; }
            if rc != 0 { index += 1; continue; }
            let s = String::from_utf16_lossy(&name[..cc as usize]).trim_end_matches(char::from(0)).to_string();
            out.push(s);
            index += 1;
        }
        out
    }

    fn start_menu_lnks() -> &'static Vec<(String, String)> {
        static LNKS: std::sync::OnceLock<Vec<(String, String)>> = std::sync::OnceLock::new();
        LNKS.get_or_init(|| {
            let mut out = Vec::new();
            let roots = [
                std::env::var("ProgramData").unwrap_or_else(|_| "C:\\ProgramData".to_string()) + "\\Microsoft\\Windows\\Start Menu\\Programs",
                std::env::var("AppData").unwrap_or_default() + "\\Microsoft\\Windows\\Start Menu\\Programs",
            ];
            for root in roots {
                let mut stack = vec![(root, 0)];
                while let Some((dir, depth)) = stack.pop() {
                    if depth > 3 { continue; }
                    if let Ok(entries) = std::fs::read_dir(&dir) {
                        for e in entries.flatten() {
                            let p = e.path();
                            if p.is_dir() { stack.push((p.to_string_lossy().to_string(), depth + 1)); }
                            else if p.extension().map(|x| x.to_string_lossy().to_lowercase() == "lnk").unwrap_or(false) {
                                let stem = p.file_stem().map(|s| s.to_string_lossy().to_lowercase()).unwrap_or_default();
                                out.push((stem, p.to_string_lossy().to_string()));
                            }
                        }
                    }
                }
            }
            out
        })
    }

    fn match_start_menu_lnk(name: &str) -> Option<String> {
        let normalized = name.to_lowercase();
        let normalized_clean: String = normalized.chars().filter(|c| c.is_alphanumeric()).collect();
        let first_word = name.split_whitespace().next().unwrap_or("").to_lowercase();
        let first_clean: String = first_word.chars().filter(|c| c.is_alphanumeric()).collect();
        for (stem, path) in start_menu_lnks() {
            if stem.is_empty() { continue; }
            if normalized_clean.contains(stem) || stem.contains(&normalized_clean) {
                if first_clean.len() >= 4 && (stem.contains(&first_clean) || first_clean.contains(stem)) {
                    return Some(path.clone());
                }
                if normalized_clean.contains(stem) { return Some(path.clone()); }
            }
        }
        None
    }

    fn expand_env_vars(s: &str) -> String {
        let mut out = s.to_string();
        let names = [
            ("LOCALAPPDATA", "LocalAppData"),
            ("APPDATA", "AppData"),
            ("PROGRAMFILES(X86)", "ProgramFiles(x86)"),
            ("PROGRAMFILES", "ProgramFiles"),
            ("USERPROFILE", "UserProfile"),
            ("SYSTEMROOT", "SystemRoot"),
            ("WINDIR", "SystemRoot"),
        ];
        for _ in 0..8 {
            let mut replaced = false;
            let lower = out.to_lowercase();
            for (token, env) in names {
                let t = format!("%{}%", token).to_lowercase();
                if let Some(pos) = lower.find(&t) {
                    if let Ok(val) = std::env::var(env) {
                        out.replace_range(pos..pos + t.len(), &val);
                        replaced = true;
                        break;
                    }
                }
            }
            if !replaced { break; }
        }
        out
    }

    fn clean_icon_path(raw: &str) -> (String, i32) {
        let expanded = expand_env_vars(raw.trim());
        let trimmed = expanded.trim().to_string();
        let mut index: i32 = 0;
        let mut left = trimmed.clone();
        if trimmed.starts_with('"') {
            if let Some(close) = trimmed[1..].find('"') {
                left = trimmed[1..1 + close].to_string();
                let after = &trimmed[2 + close..];
                let rest = after.trim_start();
                if let Some(comma_rest) = rest.strip_prefix(',') {
                    if let Ok(i) = comma_rest.trim().parse::<i32>() {
                        index = i;
                    }
                }
            }
        } else if let Some(comma) = trimmed.rfind(',') {
            let tail = trimmed[comma + 1..].trim();
            if tail.parse::<i32>().is_ok() {
                left = trimmed[..comma].to_string();
                index = tail.parse::<i32>().unwrap_or(0);
            }
        }
        if std::path::Path::new(&left).exists() {
            return (left, index);
        }
        let extensions = [".exe", ".ico", ".dll", ".png"];
        let lower_left = left.to_lowercase();
        if let Some(pos) = extensions.iter().filter_map(|e| lower_left.find(e)).min() {
            let ext = extensions.iter().find(|e| lower_left[pos..].starts_with(**e)).copied().unwrap_or(".exe");
            let end = pos + ext.len();
            return (left[..end.min(left.len())].to_string(), index);
        }
        (left, index)
    }

    fn has_embedded_icon(path: &str) -> bool {
        let lower = path.to_lowercase();
        if lower.ends_with(".ico") { return true; }
        unsafe {
            use windows_sys::Win32::UI::Shell::*;
            let wide_path: Vec<u16> = path.encode_utf16().chain([0]).collect();
            let count = ExtractIconExW(wide_path.as_ptr(), -1, std::ptr::null_mut(), std::ptr::null_mut(), 0);
            count > 0
        }
    }

    fn find_install_icon(dir: &str, name: &str) -> Option<String> {
        let base = std::path::Path::new(dir);
        if !base.is_dir() { return None; }
        let first_word = name.split_whitespace().next().unwrap_or("").to_lowercase();
        let skip = |f: &str| {
            let l = f.to_lowercase();
            l.contains("unins") || l.contains("uninst") || l.contains("update") || l.contains("setup") || l.contains("crash") || l.contains("helper") || l.contains("redist") || l.contains("vc_redist") || l.contains("msiexec")
        };
        let score = |p: &std::path::PathBuf| -> u32 {
            let l = p.file_name().map(|f| f.to_string_lossy().to_lowercase()).unwrap_or_default();
            let mut s = 1;
            if l.contains("gui") { s += 3; }
            if first_word.len() >= 3 && l.contains(&first_word) { s += 2; }
            s
        };
        let pick_exe = |entries: Vec<std::path::PathBuf>| -> Option<String> {
            let mut embedded: Vec<(&std::path::PathBuf, u32)> = Vec::new();
            let mut plain: Vec<&std::path::PathBuf> = Vec::new();
            for p in &entries {
                if has_embedded_icon(&p.to_string_lossy()) {
                    embedded.push((p, score(p)));
                } else { plain.push(p); }
            }
            if let Some(best) = embedded.iter().max_by_key(|(_, s)| *s) { return Some(best.0.to_string_lossy().to_string()); }
            if let Some(p) = plain.iter().find(|p| p.file_name().map(|f| f.to_string_lossy().to_lowercase().contains(&first_word)).unwrap_or(false)) {
                return Some(p.to_string_lossy().to_string());
            }
            plain.first().map(|p| p.to_string_lossy().to_string())
        };
        let scan_dir = |d: &std::path::Path, acc: &mut Vec<std::path::PathBuf>| {
            if let Ok(entries) = std::fs::read_dir(d) {
                for e in entries.flatten() {
                    let p = e.path();
                    let nl = e.file_name().to_string_lossy().to_lowercase();
                    if nl.ends_with(".exe") && !skip(&nl) { acc.push(p); }
                }
            }
        };
        let mut root_exe = Vec::new();
        scan_dir(base, &mut root_exe);
        let mut root_ico: Option<String> = None;
        if let Ok(entries) = std::fs::read_dir(base) {
            for e in entries.flatten() {
                let p = e.path();
                let nl = e.file_name().to_string_lossy().to_lowercase();
                if nl == "app.ico" { return Some(p.to_string_lossy().to_string()); }
                if nl.ends_with(".ico") && root_ico.is_none() { root_ico = Some(p.to_string_lossy().to_string()); }
            }
        }
        if let Some(e) = pick_exe(root_exe) { return Some(e); }
        if let Some(i) = root_ico { return Some(i); }
        let bin = base.join("bin");
        if bin.is_dir() {
            let mut bin_exe = Vec::new();
            scan_dir(&bin, &mut bin_exe);
            if let Some(e) = pick_exe(bin_exe) { return Some(e); }
        }
        if let Ok(entries) = std::fs::read_dir(base) {
            for entry in entries.flatten() {
                let p = entry.path();
                if p.is_dir() {
                    let dl = entry.file_name().to_string_lossy().to_lowercase();
                    if dl.starts_with("app-") {
                        let mut app_exe = Vec::new();
                        scan_dir(&p, &mut app_exe);
                        if let Some(e) = pick_exe(app_exe) { return Some(e); }
                    }
                }
            }
        }
        for sub in ["resources", "icons"] {
            let Ok(entries) = std::fs::read_dir(base.join(sub)) else { continue };
            for entry in entries.flatten() {
                if entry.file_name().to_string_lossy().to_lowercase().ends_with(".ico") {
                    return Some(entry.path().to_string_lossy().to_string());
                }
            }
        }
        None
    }

    unsafe fn scan_hive(root: windows_sys::Win32::System::Registry::HKEY, sub: &str, tag: &str, out: &mut Vec<InstalledApp>) {
        use windows_sys::Win32::System::Registry::*;
        let mut hkey = std::ptr::null_mut();
        let s: Vec<u16> = wide(sub);
        if RegOpenKeyExW(root, s.as_ptr(), 0, KEY_READ, &mut hkey) != 0 { return; }
        for key in enum_subkeys(hkey) {
            let mut subkey = std::ptr::null_mut();
            let ks: Vec<u16> = wide(&key);
            if RegOpenKeyExW(hkey, ks.as_ptr(), 0, KEY_READ, &mut subkey) != 0 { continue; }
            let name = read_reg_string(subkey, "DisplayName").unwrap_or_default();
            if name.trim().is_empty() { close(subkey); continue; }
            let sys = reg_dword(subkey, "SystemComponent").unwrap_or(0);
            if sys == 1 { close(subkey); continue; }
            let parent = read_reg_string(subkey, "ParentKeyName").unwrap_or_default();
            if !parent.is_empty() { close(subkey); continue; }
            let rt = read_reg_string(subkey, "ReleaseType").unwrap_or_default().to_lowercase();
            if rt.contains("update") || rt.contains("hotfix") || rt.contains("security") { close(subkey); continue; }
            let un = read_reg_string(subkey, "UninstallString").unwrap_or_default();
            let quiet = read_reg_string(subkey, "QuietUninstallString").unwrap_or_default();
            if un.trim().is_empty() && quiet.trim().is_empty() { close(subkey); continue; }
            let version = read_reg_string(subkey, "DisplayVersion").unwrap_or_default();
            let kb = reg_dword(subkey, "EstimatedSize").unwrap_or(0);
            let size_mb = if kb > 0 { Some(kb as f32 / 1024.0) } else { None };
            let raw_date = read_reg_string(subkey, "InstallDate").unwrap_or_default();
            let installed_on = if raw_date.len() == 8 {
                Some(format!("{}-{}-{}", &raw_date[0..4], &raw_date[4..6], &raw_date[6..8]))
            } else { None };
            let icon = read_reg_string(subkey, "DisplayIcon").unwrap_or_default();
            let loc = read_reg_string(subkey, "InstallLocation").unwrap_or_default();
            let un_clean = clean_icon_path(&un);
            let _quiet_clean = clean_icon_path(&quiet);
            let icon_clean = clean_icon_path(&icon);
            let icon_file = std::path::Path::new(&icon_clean.0);
            let icon_exe = icon_file.file_name().map(|f| f.to_string_lossy().to_lowercase()).unwrap_or_default();
            let mut icon_source: Option<String> = None;
            if !icon.trim().is_empty() && icon_exe != "msiexec.exe" && icon_file.exists() {
                if icon_clean.1 != 0 {
                        icon_source = Some(format!("{},{}", icon_clean.0, icon_clean.1));
                    } else { icon_source = Some(icon_clean.0.clone()); }
            }
            if icon_source.is_none() {
                let un_exe = std::path::Path::new(&un_clean.0);
                let un_name = un_exe.file_name().map(|f| f.to_string_lossy().to_lowercase()).unwrap_or_default();
                if !un.trim().is_empty() && un_name != "msiexec.exe" && un_exe.exists() {
                    icon_source = Some(un_clean.0.clone());
                }
            }
            if icon_source.is_none() {
                if let Some(found) = find_install_icon(&loc, &name) { icon_source = Some(found); }
                else if !un_clean.0.is_empty() {
                    if let Some(parent) = std::path::Path::new(&un_clean.0).parent().and_then(|p| p.to_str()) {
                        if let Some(found) = find_install_icon(parent, &name) { icon_source = Some(found); }
                    }
                }
            }
            if icon_source.is_none() {
                if let Some(lnk) = match_start_menu_lnk(&name) { icon_source = Some(lnk); }
            }
            if let Some(cur) = icon_source.clone() {
                let cur_name = std::path::Path::new(&cur).file_name().map(|f| f.to_string_lossy().to_lowercase()).unwrap_or_default();
                if cur_name.contains("update") {
                    if let Some(found) = find_install_icon(&loc, &name) { icon_source = Some(found); }
                }
            }
            let uninstall_cmd = if quiet.trim().is_empty() { Some(un.clone()) } else { Some(quiet.clone()) };
            let slug = if key.is_empty() { format!("{tag}:{}", name) } else { format!("{tag}:{}", key) };
            let id = format!("win32:{slug}");
            let bloat = crate::data::debloat_apps::is_recommended_bloat(&name, None);
            out.push(InstalledApp {
                id,
                name: name.trim().to_string(),
                version,
                category: AppCategory::Desktop,
                size_mb,
                installed_on,
                recommended_bloat: bloat,
                icon_source,
                uninstall_cmd,
                package_full_name: None,
            });
            close(subkey);
        }
        close(hkey);
    }

    unsafe fn close(h: windows_sys::Win32::System::Registry::HKEY) {
        use windows_sys::Win32::System::Registry::*;
        RegCloseKey(h);
    }

    pub fn scan_store_apps() -> Vec<InstalledApp> {
        let script = r#"
$start = @{};
Get-StartApps | ForEach-Object { $id = $_.AppID.Split('!')[0]; if (-not $start.ContainsKey($id)) { $start[$id] = $_.Name } };
Get-AppxPackage | Where-Object { (-not $_.IsFramework) -and (-not $_.IsResourcePackage) -and $_.InstallLocation } | ForEach-Object {
  $pkg = $_.PackageFullName;
  $fam = $_.PackageFamilyName;
  $name = $_.Name;
  $ver = $_.Version;
  $loc = $_.InstallLocation;
  $dn = $start[$fam];
  if (-not $dn) { $dn = $name };
  $hasStart = $start.ContainsKey($fam);
  $bloatMatch = ($name -match "copilot|bingnews|bingweather|clipchamp|solitaire|feedbackhub|getstarted|yourphone|phonelink|powerautomate|teams|msteams|onedrive|cortana|zune|people|todos|officehub|mixedreality|skype|3dviewer|paint3d|quickassist|devhome|outlookforwindows|windowsmaps|soundrecorder|whiteboard|onenote|gethelp|bingsearch|webexperience");
  if ((-not $hasStart) -and (-not $bloatMatch)) { return };
  $raw = Get-Content -Raw ($loc + "\AppxManifest.xml") -ErrorAction SilentlyContinue;
  $logo = "";
  if ($raw -match "Square44x44Logo=`"([^`"]+)`"") { $logo = $Matches[1] };
  if ($logo -eq "") { if ($raw -match "Square150x150Logo=`"([^`"]+)`"") { $logo = $Matches[1] } };
  if ($logo -eq "") { if ($raw -match "<Properties>\s*<Logo>([^<]+)</Logo>") { $logo = $Matches[1] } };
  $inst = "";
  Write-Output ("$pkg`t$fam`t$dn`t$ver`t$loc`t$logo`t$inst");
}
"#;
        let out = std::process::Command::new("powershell.exe")
            .args(["-NoProfile", "-NonInteractive", "-Command", script])
            .creation_flags(0x08000000)
            .output();
        let Ok(out) = out else { return Vec::new() };
        let text = String::from_utf8_lossy(&out.stdout).to_string();
        let mut apps = Vec::new();
        for line in text.lines() {
            let parts: Vec<&str> = line.split('\t').collect();
            if parts.len() < 6 { continue; }
            let pkg = parts[0].trim().to_string();
            let fam = parts[1].trim().to_string();
            let dn = parts[2].trim().to_string();
            let ver = parts[3].trim().to_string();
            let loc = parts[4].trim().to_string();
            let logo = parts[5].trim().to_string();
            if pkg.is_empty() || loc.is_empty() { continue; }
            let name_part = fam.split('_').next().unwrap_or("").to_string();
            let skip = [
                "microsoft.windows.shellexperiencehost", "microsoft.ui.xaml", "microsoft.vclibs", "microsoft.net", "microsoft.windowsappruntime", "microsoft.directx", "windows.cbspreview", "microsoft.aad.brokerplugin",
            ];
            let low = format!("{name_part} {dn}").to_lowercase();
            if skip.iter().any(|s| low.contains(s)) { continue; }
            if loc.contains("SystemApps") { continue; }
            let codec_low = format!("{name_part} {dn}").to_lowercase();
            let codecs = [
                "heifimageextension", "vp9videoextensions", "webpimageextension", "rawimageextension", "av1videoextension", "hevcvideoextension", "mpeg2videoextension", "webmediaextensions", "storepurchaseapp", "desktopappinstaller", "winget.source", "xbox.tcui", "vclibs", "ui.xaml", "windowsappruntime", "directx", "net.native", "services.store.engagement", "advertising.xaml", "sechealthui", "startexperiencesapp", "widgetsplatformruntime",
            ];
            if codecs.iter().any(|s| codec_low.contains(s)) { continue; }
            let display = if dn.is_empty() { name_part.clone() } else { dn.clone() };
            if display.to_lowercase().starts_with("ms-resource") { continue; }
            let resolved = resolve_store_logo(&loc, &logo);
            apps.push(InstalledApp {
                id: format!("store:{name_part}"),
                name: display.clone(),
                version: ver,
                category: AppCategory::Store,
                size_mb: None,
                installed_on: None,
                recommended_bloat: crate::data::debloat_apps::is_recommended_bloat(&display, Some(&name_part.to_lowercase())),
                icon_source: resolved,
                uninstall_cmd: None,
                package_full_name: Some(pkg),
            });
        }
        apps
    }

    fn resolve_store_logo(loc: &str, logo_rel: &str) -> Option<String> {
        let base = logo_rel.replace('/', "\\");
        let exact = format!("{loc}\\{base}");
        if std::path::Path::new(&exact).exists() { return Some(exact); }
        if let Some(dir) = std::path::Path::new(&exact).parent() {
            if let Some(file_name) = std::path::Path::new(&exact).file_name().and_then(|f| f.to_str()) {
                let stem = file_name.split('.').next().unwrap_or(file_name);
                if let Ok(entries) = std::fs::read_dir(dir) {
                    let mut best: Option<String> = None;
                    let mut rank = 1000;
                    for entry in entries.flatten() {
                        let name = entry.file_name().to_string_lossy().to_lowercase();
                        let stem_l = stem.to_lowercase();
                        if !name.starts_with(&stem_l) || !name.ends_with(".png") { continue; }
                        if name.contains(".contrast-black") || name.contains(".contrast-white") { continue; }
                        let r = if name.contains("targetsize-48_altform-unplated") { 1 }
                            else if name.contains("targetsize-48") { 2 }
                            else if name.contains("targetsize-32_altform-unplated") { 3 }
                            else if name.contains("scale-200") { 4 }
                            else if name.contains("scale-150") { 5 }
                            else if name.contains("scale-125") { 6 }
                            else if name.contains("scale-100") { 7 }
                            else { 8 };
                        if r < rank { rank = r; best = Some(entry.path().to_string_lossy().to_string()); }
                    }
                    if let Some(b) = best { return Some(b); }
                }
            }
        }
        None
    }

    pub fn scan_desktop_registry() -> Vec<InstalledApp> {
        unsafe {
            use windows_sys::Win32::System::Registry::*;
            let mut out = Vec::new();
            scan_hive(HKEY_LOCAL_MACHINE, "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall", "lm", &mut out);
            scan_hive(HKEY_LOCAL_MACHINE, "SOFTWARE\\WOW6432Node\\Microsoft\\Windows\\CurrentVersion\\Uninstall", "wow", &mut out);
            scan_hive(
                HKEY_CURRENT_USER,
                "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall",
                "cu",
                &mut out,
            );
            let mut best: Vec<InstalledApp> = Vec::new();
            for app in out.drain(..) {
                let key = app.name.trim().to_lowercase();
                let score = |a: &InstalledApp| -> u8 {
                    let mut s = 0;
                    if a.icon_source.is_some() { s += 4; }
                    if a.size_mb.is_some() { s += 2; }
                    if a.installed_on.is_some() { s += 1; }
                    s
                };
                let existing = best.iter().position(|b| b.name.trim().to_lowercase() == key);
                match existing {
                    Some(i) => {
                        if score(&app) > score(&best[i]) {
                            best[i] = app;
                        }
                    }
                    None => best.push(app),
                }
            }
            out.extend(best);
            out
        }
    }


    type IconPixels = (u32, u32, Vec<u8>);

    /// `extract_icon_rgba` behind a cache keyed by source (path and icon index) and file size,
    /// so Refresh only decodes icons whose file changed.
    pub fn cached_icon_rgba(icon_source: &str) -> Option<IconPixels> {
        use std::collections::HashMap;
        use std::sync::{Mutex, OnceLock};
        static ICON_CACHE: OnceLock<Mutex<HashMap<(String, u64), IconPixels>>> = OnceLock::new();
        let (path, _) = clean_icon_path(icon_source);
        let size = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
        let key = (icon_source.to_lowercase(), size);
        let cache = ICON_CACHE.get_or_init(Default::default);
        if let Ok(map) = cache.lock()
            && let Some(hit) = map.get(&key)
        {
            return Some(hit.clone());
        }
        let icon = extract_icon_rgba(icon_source)?;
        if let Ok(mut map) = cache.lock() {
            map.insert(key, icon.clone());
        }
        Some(icon)
    }

    pub fn extract_icon_rgba(icon_source: &str) -> Option<(u32, u32, Vec<u8>)> {
        unsafe {
            use windows_sys::Win32::UI::WindowsAndMessaging::*;
            use windows_sys::Win32::UI::Shell::*;
            let raw = icon_source.trim().trim_matches('"').to_string();
            let path_index: Vec<&str> = raw.split(',').collect();
            let path_str = path_index.first().copied().unwrap_or("").to_string();
            let index: i32 = path_index.get(1).and_then(|s| s.parse().ok()).unwrap_or(0);
            let wide_path: Vec<u16> = wide(&path_str);
            let lower_path = path_str.to_lowercase();
            if lower_path.ends_with(".png")
                || lower_path.ends_with(".jpg")
                || lower_path.ends_with(".jpeg")
                || lower_path.ends_with(".webp")
            {
                if let Ok(bytes) = std::fs::read(&path_str) {
                    if let Ok((w, h, rgba)) =
                        rune::raster_rgba_contain(&bytes, 48, 48, rune::ImageLimits::default())
                    {
                        return Some((w, h, rgba));
                    }
                }
                return None;
            }
            let mut hicon_large: HICON = std::ptr::null_mut();
            ExtractIconExW(wide_path.as_ptr(), index, &mut hicon_large, std::ptr::null_mut(), 1);
            if hicon_large.is_null() {
                let lower_path = path_str.to_lowercase();
                let shell_ok = lower_path.ends_with(".lnk") || lower_path.ends_with(".ico") || has_embedded_icon(&path_str);
                if shell_ok {
                    let mut shfi: SHFILEINFOW = std::mem::zeroed();
                    let rc = SHGetFileInfoW(wide_path.as_ptr(), 0, &mut shfi, std::mem::size_of::<SHFILEINFOW>() as u32, SHGFI_ICON | SHGFI_LARGEICON);
                    if rc == 0 { return None; }
                    hicon_large = shfi.hIcon;
                } else { return None; }
            }
            hicon_to_rgba(hicon_large)
        }
    }

    /// The icon Windows shows for a program that has none of its own.
    pub fn windows_default_app_icon_rgba() -> Option<IconPixels> {
        use windows_sys::Win32::UI::Shell::*;
        // SAFETY: the struct's size is set as documented, and the icon handle that comes back is
        // ours to destroy, which `hicon_to_rgba` does.
        let stock = unsafe {
            let mut info: SHSTOCKICONINFO = std::mem::zeroed();
            info.cbSize = std::mem::size_of::<SHSTOCKICONINFO>() as u32;
            if SHGetStockIconInfo(SIID_APPLICATION, SHGSI_ICON | SHGSI_LARGEICON, &mut info) >= 0 {
                hicon_to_rgba(info.hIcon)
            } else {
                None
            }
        };
        let system32 = |file: &str| {
            let root = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
            format!(r"{root}\System32\{file}")
        };
        stock
            .or_else(|| extract_icon_rgba(&system32("imageres.dll,-15")))
            .or_else(|| extract_icon_rgba(&system32("shell32.dll,2")))
    }

    /// Straight-alpha RGBA of an icon, which is destroyed here.
    unsafe fn hicon_to_rgba(hicon_large: windows_sys::Win32::UI::WindowsAndMessaging::HICON) -> Option<IconPixels> {
        unsafe {
            use windows_sys::Win32::Graphics::Gdi::*;
            use windows_sys::Win32::UI::WindowsAndMessaging::*;
            if hicon_large.is_null() { return None; }
            let mut info: ICONINFO = std::mem::zeroed();
            if GetIconInfo(hicon_large, &mut info) == 0 {
                DestroyIcon(hicon_large);
                return None;
            }
            let hdc = CreateCompatibleDC(std::ptr::null_mut());
            if hdc.is_null() {
                DeleteObject(info.hbmColor);
                DeleteObject(info.hbmMask);
                DestroyIcon(hicon_large);
                return None;
            }
            let mut bm: BITMAP = std::mem::zeroed();
            let gw = GetObjectW(info.hbmColor as *mut core::ffi::c_void, std::mem::size_of::<BITMAP>() as i32, &mut bm as *mut BITMAP as *mut core::ffi::c_void);
            let (w, h) = if gw > 0 && bm.bmWidth > 0 { (bm.bmWidth as u32, bm.bmHeight as u32) } else { (32, 32) };
            let w = w.max(1).min(256);
            let h = h.max(1).min(256);
            let mut bmi: BITMAPINFO = std::mem::zeroed();
            bmi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
            bmi.bmiHeader.biWidth = w as i32;
            bmi.bmiHeader.biHeight = -(h as i32);
            bmi.bmiHeader.biPlanes = 1;
            bmi.bmiHeader.biBitCount = 32;
            bmi.bmiHeader.biCompression = 0;
            let mut rgba = vec![0u8; (w as usize) * (h as usize) * 4];
            let lines = GetDIBits(hdc, info.hbmColor, 0, h, rgba.as_mut_ptr() as *mut core::ffi::c_void, &mut bmi, 0);
            let mut straight = rgba.clone();
            if lines <= 0 {
                straight.iter_mut().for_each(|b| *b = 0);
            } else {
                for chunk in straight.chunks_exact_mut(4) {
                    let b = chunk[0]; let g = chunk[1]; let r = chunk[2]; let _a = chunk[3];
                    chunk[0] = r; chunk[1] = g; chunk[2] = b;
                }
            }
            if !straight.chunks_exact(4).any(|c| c[3] != 0) {
                let mut mask = vec![0u8; (w as usize) * (h as usize) * 4];
                let mask_lines = GetDIBits(
                    hdc,
                    info.hbmMask,
                    0,
                    h,
                    mask.as_mut_ptr() as *mut core::ffi::c_void,
                    &mut bmi,
                    0,
                );
                if mask_lines > 0 {
                    for i in 0..straight.chunks_exact_mut(4).count() {
                        straight[i * 4 + 3] = if mask[i * 4] == 0 { 255 } else { 0 };
                    }
                }
            }
            if !straight.chunks_exact(4).any(|c| c[3] > 10) {
                DeleteDC(hdc);
                DeleteObject(info.hbmColor);
                DeleteObject(info.hbmMask);
                DestroyIcon(hicon_large);
                return None;
            }
            DeleteDC(hdc);
            DeleteObject(info.hbmColor);
            DeleteObject(info.hbmMask);
            DestroyIcon(hicon_large);
            Some((w, h, straight))
        }
    }

    fn read_reg_string(hkey: windows_sys::Win32::System::Registry::HKEY, name: &str) -> Option<String> {
        unsafe {
            use windows_sys::Win32::System::Registry::*;
            let mut ty = 0u32;
            let mut size = 0u32;
            let n: Vec<u16> = wide(name);
            if RegQueryValueExW(hkey, n.as_ptr(), std::ptr::null_mut(), &mut ty, std::ptr::null_mut(), &mut size) != 0 {
                return None;
            }
            if size == 0 { return None; }
            let bytes = size as usize;
            let mut buf = vec![0u8; bytes];
            if RegQueryValueExW(hkey, n.as_ptr(), std::ptr::null_mut(), &mut ty, buf.as_mut_ptr(), &mut size) != 0 {
                return None;
            }
            let u: Vec<u16> = buf.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
            let s = String::from_utf16_lossy(&u);
            Some(s.trim_end_matches('\u{0}').to_string())
        }
    }
}
