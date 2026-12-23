//! The apps on the Debloating page, and sample ones for the sandbox.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AppCategory {
    Desktop,
    Store,
    /// Apps that start with Windows. These are toggled, never uninstalled.
    Startup,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DebloatSortOption {
    NameAsc,
    NameDesc,
    SizeDesc,
    SizeAsc,
    DateDesc,
}

impl DebloatSortOption {
    pub const ALL: [Self; 5] = [
        Self::NameAsc,
        Self::NameDesc,
        Self::SizeDesc,
        Self::SizeAsc,
        Self::DateDesc,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::NameAsc => "Name A–Z",
            Self::NameDesc => "Name Z–A",
            Self::SizeDesc => "Largest First",
            Self::SizeAsc => "Smallest First",
            Self::DateDesc => "Newest First",
        }
    }
}

#[derive(Clone, Debug)]
#[cfg_attr(not(windows), allow(dead_code))]
pub struct InstalledApp {
    pub id: String,
    pub name: String,
    pub version: String,
    pub category: AppCategory,
    pub size_mb: Option<f32>,
    pub installed_on: Option<String>,
    pub recommended_bloat: bool,
    pub icon_source: Option<String>,
    pub uninstall_cmd: Option<String>,
    pub package_full_name: Option<String>,
}

#[cfg(windows)]
pub fn is_recommended_bloat(name: &str, package_name: Option<&str>) -> bool {
    let hay = format!("{} {}", name, package_name.unwrap_or("")).to_lowercase();
    let store = [
        "microsoft.copilot", "bingnews", "bingweather", "clipchamp", "microsoftsolitairecollection", "windowsfeedbackhub", "getstarted", "yourphone", "phonelink", "powerautomatedesktop", "xboxgamingoverlay", "xboxidentityprovider", "xboxapp", "xbox.tcui", "xboxspeechtotextoverlay", "teams", "msteams", "onedrive", "cortana", "zunemusic", "zunevideo", "people", "todos", "officehub", "microsoftofficehub", "mixedreality", "skypeapp", "3dviewer", "mspaint3d", "quickassist", "devhome", "outlookforwindows", "windowsmaps", "soundrecorder", "whiteboard", "onenote", "family", "gethelp", "bingsearch", "webexperience",
    ];
    for s in store {
        if hay.contains(s) { return true; }
    }
    let desktop = ["microsoft onedrive", "microsoft teams", "teams machine-wide", "microsoft edge update"];
    let low_name = name.to_lowercase();
    for d in desktop {
        if low_name.contains(d) { return true; }
    }
    false
}

pub fn format_app_size(size_mb: Option<f32>) -> String {
    match size_mb {
        None => "N/A".to_string(),
        Some(mb) if mb >= 1024.0 => format!("{:.2} GB", mb / 1024.0),
        Some(mb) => format!("{mb:.2} MB"),
    }
}

type SampleApp = (&'static str, &'static str, &'static str, AppCategory, f32, &'static str, bool);

/// Id, name, version, kind, size in MB, install date, safe to remove. The website's sandbox shows
/// these; on Windows they are gone once the real list is read.
#[rustfmt::skip]
const SAMPLE_APPS: [SampleApp; 27] = [
    ("7zip", "7-Zip", "26.06", AppCategory::Desktop, 5.6, "2026-08-19", false),
    ("blender", "Blender", "5.2.0", AppCategory::Desktop, 1187.4, "2026-10-05", false),
    ("discord", "Discord", "1.0.9210", AppCategory::Desktop, 398.2, "2026-09-02", false),
    ("epic-games", "Epic Games Launcher", "18.9.1", AppCategory::Desktop, 912.7, "2026-09-14", false),
    ("chrome", "Google Chrome", "147.0.7702.61", AppCategory::Desktop, 684.3, "2026-11-18", false),
    ("onedrive", "Microsoft OneDrive", "26.205.1020", AppCategory::Desktop, 291.8, "2026-08-12", true),
    ("teams-classic", "Microsoft Teams", "26.290.1105", AppCategory::Desktop, 243.5, "2026-08-12", true),
    ("firefox", "Mozilla Firefox", "147.0", AppCategory::Desktop, 262.1, "2026-10-21", false),
    ("slack", "Slack", "4.52.128", AppCategory::Desktop, 331.6, "2026-09-30", false),
    ("spotify", "Spotify", "1.2.88.483", AppCategory::Desktop, 274.9, "2026-09-08", false),
    ("steam", "Steam", "2.10.91.91", AppCategory::Desktop, 846.0, "2026-08-20", false),
    ("telegram", "Telegram Desktop", "6.7.2", AppCategory::Desktop, 187.3, "2026-10-11", false),
    ("vscode", "Visual Studio Code", "1.121.0", AppCategory::Desktop, 428.6, "2026-11-06", false),
    ("zoom", "Zoom Workplace", "6.9.5", AppCategory::Desktop, 352.4, "2026-09-25", false),
    ("disney-plus", "Disney+", "1.62.4.0", AppCategory::Store, 74.6, "2026-08-12", true),
    ("instagram", "Instagram", "42.0.31.0", AppCategory::Store, 58.3, "2026-08-12", true),
    ("linkedin", "LinkedIn", "3.0.44.0", AppCategory::Store, 21.7, "2026-08-12", true),
    ("microsoft-365", "Microsoft 365", "18.2610.1201.0", AppCategory::Store, 96.8, "2026-08-12", true),
    ("bing", "Microsoft Bing", "1.1.40.0", AppCategory::Store, 33.9, "2026-08-12", true),
    ("copilot", "Microsoft Copilot", "1.26101.52.0", AppCategory::Store, 128.2, "2026-08-12", true),
    ("netflix", "Netflix", "7.2.0.0", AppCategory::Store, 41.5, "2026-09-17", false),
    ("onenote", "OneNote", "16.0.19328.0", AppCategory::Store, 164.0, "2026-08-12", true),
    ("outlook", "Outlook", "1.2026.1104.0", AppCategory::Store, 212.6, "2026-08-12", true),
    ("power-automate", "Power Automate", "11.2610.180.0", AppCategory::Store, 405.3, "2026-08-12", true),
    ("tiktok", "TikTok", "2.9.6.0", AppCategory::Store, 63.2, "2026-08-12", true),
    ("whatsapp", "WhatsApp", "2.2645.3.0", AppCategory::Store, 176.4, "2026-10-02", false),
    ("xbox", "Xbox", "2611.1001.14.0", AppCategory::Store, 238.1, "2026-08-12", true),
];

pub fn mock_installed_apps() -> Vec<InstalledApp> {
    SAMPLE_APPS
        .iter()
        .map(|&(id, name, version, category, size_mb, installed_on, recommended_bloat)| InstalledApp {
            id: id.to_string(),
            name: name.to_string(),
            version: version.to_string(),
            category,
            size_mb: Some(size_mb),
            installed_on: Some(installed_on.to_string()),
            recommended_bloat,
            icon_source: None,
            uninstall_cmd: None,
            package_full_name: None,
        })
        .collect()
}
