//! What each General card does to Windows, how its state is read back, and how it is undone.
#![allow(unsafe_code)]

use crate::sys::backup::{BackupJournal, Hive, PowerIo, PowerKey, RegKey, RegOriginalValue, UserSettings};
use crate::sys::power_win::{self, WinPower};
use crate::sys::reg_win::{self, WinReg, key_exists, read_dword, read_string, read_value};
use crate::sys::{live, network_win, nvidia_win, query_hidden, run_hidden};

use Hive::{Hkcu, Hklm};

/// A value a tweak sets while it is on.
#[derive(Clone, Copy)]
enum Val {
    D(u32),
    S(&'static str),
    B(&'static [u8]),
}
use Val::{B, D, S};

impl Val {
    fn to_reg(self) -> RegOriginalValue {
        match self {
            D(v) => RegOriginalValue::Dword(v),
            S(v) => RegOriginalValue::String(v.into()),
            B(v) => RegOriginalValue::Binary(v.into()),
        }
    }
}

type Reg = (Hive, &'static str, &'static str, Val);

/// Registry values and scheduled tasks behind one card.
#[derive(Clone, Copy, Default)]
struct Plan {
    reg: &'static [Reg],
    /// Tasks that are disabled while the tweak is on.
    tasks: &'static [&'static str],
}

const CDM: &str = r"Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager";
const CDP: &str = r"Software\Microsoft\Windows\CurrentVersion\CDP";
const SEARCH_SETTINGS: &str = r"Software\Microsoft\Windows\CurrentVersion\SearchSettings";
const SETTING_SYNC: &str = r"SOFTWARE\Policies\Microsoft\Windows\SettingSync";
const WINDOWS_UPDATE: &str = r"SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate";
const WINDOWS_AI: &str = r"SOFTWARE\Policies\Microsoft\Windows\WindowsAI";
const PAINT: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\Paint";
const MOUSE: &str = r"Control Panel\Mouse";
const FILESYSTEM: &str = r"SYSTEM\CurrentControlSet\Control\FileSystem";
const AUTOLOGGER: &str = r"SYSTEM\CurrentControlSet\Control\WMI\Autologger";
const SPLIT_KEY: &str = r"SYSTEM\CurrentControlSet\Control";
const SPLIT_VALUE: &str = "SvcHostSplitThresholdInKB";
const HVCI: &str = r"SYSTEM\CurrentControlSet\Control\DeviceGuard\Scenarios\HypervisorEnforcedCodeIntegrity";
const DIRECTX: &str = r"Software\Microsoft\DirectX\UserGpuPreferences";
const DIRECTX_VALUE: &str = "DirectXUserGlobalSettings";
const SPEECH: &str = r"Software\Microsoft\Speech_OneCore\Settings\VoiceActivation\UserPreferenceForAllApps";

const EXPLORER: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced";
const SYSTEM_POLICY: &str = r"SOFTWARE\Policies\Microsoft\Windows\System";
const KERNEL: &str = r"SYSTEM\CurrentControlSet\Control\Session Manager\kernel";
const GAMES_TASK: &str = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Multimedia\SystemProfile\Tasks\Games";
const GAME_CONFIG: &str = r"System\GameConfigStore";
const DESKTOP: &str = r"Control Panel\Desktop";
const METRICS: &str = r"Control Panel\Desktop\WindowMetrics";
const KEYBOARD: &str = r"Control Panel\Keyboard";
const SERIALIZE: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\Serialize";

/// Flat 1:1 pointer curves in 16.16 fixed point.
const CURVE_X: &[u8] = &[
    0, 0, 0, 0, 0, 0, 0, 0, 0xC0, 0xCC, 0x0C, 0, 0, 0, 0, 0, 0x80, 0x99, 0x19, 0, 0, 0, 0, 0,
    0x40, 0x66, 0x26, 0, 0, 0, 0, 0, 0, 0x33, 0x33, 0, 0, 0, 0, 0,
];
const CURVE_Y: &[u8] = &[
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0x38, 0, 0, 0, 0, 0, 0, 0, 0x70, 0, 0, 0, 0, 0,
    0, 0, 0xA8, 0, 0, 0, 0, 0, 0, 0, 0xE0, 0, 0, 0, 0, 0,
];

/// The curves every Windows account starts with.
const DEFAULT_CURVE_X: &[u8] = &[
    0, 0, 0, 0, 0, 0, 0, 0, 0x15, 0x6E, 0, 0, 0, 0, 0, 0, 0, 0x40, 0x01, 0, 0, 0, 0, 0,
    0x29, 0xDC, 0x03, 0, 0, 0, 0, 0, 0, 0, 0x28, 0, 0, 0, 0, 0,
];
const DEFAULT_CURVE_Y: &[u8] = &[
    0, 0, 0, 0, 0, 0, 0, 0, 0xFD, 0x11, 0x01, 0, 0, 0, 0, 0, 0, 0x24, 0x04, 0, 0, 0, 0, 0,
    0, 0xFC, 0x12, 0, 0, 0, 0, 0, 0, 0xC0, 0xBB, 0x01, 0, 0, 0, 0,
];

fn plan(id: &str) -> Plan {
    let reg = |reg| Plan { reg, tasks: &[] };
    match id {
        "win32-priority" => reg(&[(Hklm, r"SYSTEM\CurrentControlSet\Control\PriorityControl", "Win32PrioritySeparation", D(0x26))]),
        "cloud-sync" => reg(&[
            (Hklm, SETTING_SYNC, "DisableSettingSync", D(2)),
            (Hklm, SETTING_SYNC, "DisableSettingSyncUserOverride", D(1)),
            (Hklm, SETTING_SYNC, "DisableApplicationSettingSync", D(2)),
            (Hklm, SETTING_SYNC, "DisableWindowsSettingSync", D(2)),
        ]),
        "delivery-optimization" => reg(&[(Hklm, r"SOFTWARE\Policies\Microsoft\Windows\DeliveryOptimization", "DODownloadMode", D(0))]),
        "system-experiments" => reg(&[
            (Hklm, r"SOFTWARE\Microsoft\PolicyManager\current\device\System", "AllowExperimentation", D(0)),
            (Hklm, r"SOFTWARE\Policies\Microsoft\Windows\PreviewBuilds", "AllowBuildPreview", D(0)),
        ]),
        "feedback-tasks" => Plan {
            reg: &[
                (Hkcu, r"Software\Microsoft\Siuf\Rules", "NumberOfSIUFInPeriod", D(0)),
                (Hkcu, r"Software\Microsoft\Siuf\Rules", "PeriodInNanoSeconds", D(0)),
            ],
            tasks: &[
                r"\Microsoft\Windows\Feedback\Siuf\DmClient",
                r"\Microsoft\Windows\Feedback\Siuf\DmClientOnScenarioDownload",
            ],
        },
        "hibernation" => reg(&[(Hklm, r"SYSTEM\CurrentControlSet\Control\Session Manager\Power", "HiberbootEnabled", D(0))]),
        "media-tracking" => reg(&[
            (Hkcu, r"Software\Microsoft\MediaPlayer\Preferences", "UsageTracking", D(0)),
            (Hklm, r"SOFTWARE\Policies\Microsoft\WindowsMediaPlayer", "PreventCDDVDMetadataRetrieval", D(1)),
            (Hklm, r"SOFTWARE\Policies\Microsoft\WindowsMediaPlayer", "PreventMusicFileMetadataRetrieval", D(1)),
        ]),
        "system-nudges" => reg(&[
            (Hkcu, CDM, "SoftLandingEnabled", D(0)),
            (Hkcu, CDM, "SystemPaneSuggestionsEnabled", D(0)),
            (Hkcu, CDM, "RotatingLockScreenOverlayEnabled", D(0)),
            (Hkcu, CDM, "SubscribedContent-310093Enabled", D(0)),
            (Hkcu, CDM, "SubscribedContent-338388Enabled", D(0)),
            (Hkcu, CDM, "SubscribedContent-338389Enabled", D(0)),
            (Hkcu, CDM, "SubscribedContent-338393Enabled", D(0)),
            (Hkcu, CDM, "SubscribedContent-353694Enabled", D(0)),
            (Hkcu, CDM, "SubscribedContent-353696Enabled", D(0)),
            (Hkcu, r"Software\Microsoft\Windows\CurrentVersion\UserProfileEngagement", "ScoobeSystemSettingEnabled", D(0)),
        ]),
        "proximity-discovery" => reg(&[
            (Hkcu, CDP, "CdpSessionUserAuthzPolicy", D(0)),
            (Hkcu, CDP, "NearShareChannelUserAuthzPolicy", D(0)),
            (Hkcu, CDP, "RomeSdkChannelUserAuthzPolicy", D(0)),
            (Hklm, r"SOFTWARE\Policies\Microsoft\Windows\System", "EnableCdp", D(0)),
        ]),
        // The first three decide whether acceleration is on; see `deciding_values`.
        "raw-mouse-input" => reg(&[
            (Hkcu, MOUSE, "MouseSpeed", S("0")),
            (Hkcu, MOUSE, "MouseThreshold1", S("0")),
            (Hkcu, MOUSE, "MouseThreshold2", S("0")),
            (Hkcu, MOUSE, "MouseSensitivity", S("10")),
            (Hkcu, MOUSE, "SmoothMouseXCurve", B(CURVE_X)),
            (Hkcu, MOUSE, "SmoothMouseYCurve", B(CURVE_Y)),
        ]),
        "defender-reporting" => reg(&[
            (Hklm, r"SOFTWARE\Policies\Microsoft\Windows Defender\Spynet", "SpynetReporting", D(0)),
            (Hklm, r"SOFTWARE\Policies\Microsoft\Windows Defender\Spynet", "SubmitSamplesConsent", D(2)),
            (Hklm, r"SOFTWARE\Policies\Microsoft\Windows Defender\Reporting", "DisableGenericReports", D(1)),
        ]),
        "local-search-box" => reg(&[
            (Hkcu, r"Software\Policies\Microsoft\Windows\Explorer", "DisableSearchBoxSuggestions", D(1)),
            (Hkcu, SEARCH_SETTINGS, "IsDynamicSearchBoxEnabled", D(0)),
            (Hkcu, r"Software\Microsoft\Windows\CurrentVersion\Search", "BingSearchEnabled", D(0)),
        ]),
        "cloud-search" => reg(&[
            (Hklm, r"SOFTWARE\Policies\Microsoft\Windows\Windows Search", "AllowCloudSearch", D(0)),
            (Hklm, r"SOFTWARE\Policies\Microsoft\Windows\Windows Search", "DisableWebSearch", D(1)),
            (Hklm, r"SOFTWARE\Policies\Microsoft\Windows\Windows Search", "ConnectedSearchUseWeb", D(0)),
            (Hkcu, SEARCH_SETTINGS, "IsAADCloudSearchEnabled", D(0)),
            (Hkcu, SEARCH_SETTINGS, "IsMSACloudSearchEnabled", D(0)),
        ]),
        "security-alerts" => reg(&[
            (Hklm, r"SOFTWARE\Policies\Microsoft\Windows Defender Security Center\Notifications", "DisableNotifications", D(1)),
            (Hklm, r"SOFTWARE\Policies\Microsoft\Windows Defender Security Center\Notifications", "DisableEnhancedNotifications", D(1)),
        ]),
        "silent-app-installs" => reg(&[
            (Hkcu, CDM, "SilentInstalledAppsEnabled", D(0)),
            (Hkcu, CDM, "OemPreInstalledAppsEnabled", D(0)),
            (Hkcu, CDM, "PreInstalledAppsEnabled", D(0)),
            (Hkcu, CDM, "PreInstalledAppsEverEnabled", D(0)),
            (Hkcu, CDM, "ContentDeliveryAllowed", D(0)),
            (Hklm, r"SOFTWARE\Policies\Microsoft\Windows\CloudContent", "DisableWindowsConsumerFeatures", D(1)),
        ]),
        "sqm-telemetry" => Plan {
            reg: &[(Hklm, r"SOFTWARE\Policies\Microsoft\SQMClient\Windows", "CEIPEnable", D(0))],
            tasks: &[
                r"\Microsoft\Windows\Customer Experience Improvement Program\Consolidator",
                r"\Microsoft\Windows\Customer Experience Improvement Program\UsbCeip",
            ],
        },
        "sticky-keys" => reg(&[
            (Hkcu, r"Control Panel\Accessibility\StickyKeys", "Flags", S("506")),
            (Hkcu, r"Control Panel\Accessibility\ToggleKeys", "Flags", S("58")),
            (Hkcu, r"Control Panel\Accessibility\Keyboard Response", "Flags", S("122")),
        ]),
        "windows-telemetry" => reg(&[
            (Hklm, r"SOFTWARE\Policies\Microsoft\Windows\DataCollection", "AllowTelemetry", D(0)),
            (Hklm, r"SOFTWARE\Policies\Microsoft\Windows\DataCollection", "DoNotShowFeedbackNotifications", D(1)),
            (Hklm, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\DataCollection", "AllowTelemetry", D(0)),
        ]),
        // `fsutil` stores exactly these; writing them here lets the journal hold the originals.
        "ssd-trim" => reg(&[
            (Hklm, FILESYSTEM, "NtfsDisableDeleteNotify", D(0)),
            (Hklm, FILESYSTEM, "RefsDisableDeleteNotification", D(0)),
        ]),
        "troubleshooter-scans" => Plan {
            reg: &[(Hklm, r"SOFTWARE\Policies\Microsoft\Windows\ScriptedDiagnosticsProvider\Policy", "EnableQueryRemoteServer", D(0))],
            tasks: &[
                r"\Microsoft\Windows\Diagnosis\RecommendedTroubleshootingScanner",
                r"\Microsoft\Windows\Diagnosis\Scheduled",
            ],
        },
        "usage-insights" => Plan {
            reg: &[
                (Hklm, r"SOFTWARE\Policies\Microsoft\Windows\AppCompat", "AITEnable", D(0)),
                (Hklm, r"SOFTWARE\Policies\Microsoft\Windows\AppCompat", "DisableInventory", D(1)),
            ],
            tasks: &[
                r"\Microsoft\Windows\Application Experience\Microsoft Compatibility Appraiser",
                r"\Microsoft\Windows\Application Experience\PcaPatchDbTask",
                r"\Microsoft\Windows\Application Experience\ProgramDataUpdater",
            ],
        },
        "voice-activation" => reg(&[
            (Hkcu, SPEECH, "AgentActivationEnabled", D(0)),
            (Hkcu, SPEECH, "AgentActivationOnLockScreenEnabled", D(0)),
            (Hkcu, r"Software\Microsoft\InputPersonalization", "RestrictImplicitInkCollection", D(1)),
            (Hkcu, r"Software\Microsoft\InputPersonalization", "RestrictImplicitTextCollection", D(1)),
        ]),
        "whql-drivers" => reg(&[(Hklm, WINDOWS_UPDATE, "ExcludeWUDriversInQualityUpdate", D(1))]),
        "windows-ai-tasks" => reg(&[
            (Hklm, WINDOWS_AI, "AllowRecallEnablement", D(0)),
            (Hklm, WINDOWS_AI, "DisableAIDataAnalysis", D(1)),
            (Hklm, WINDOWS_AI, "DisableClickToDo", D(1)),
            (Hklm, PAINT, "DisableCocreator", D(1)),
            (Hklm, PAINT, "DisableGenerativeFill", D(1)),
            (Hklm, PAINT, "DisableImageCreator", D(1)),
            (Hkcu, WINDOWS_AI, "DisableAIDataAnalysis", D(1)),
            (Hkcu, WINDOWS_AI, "DisableClickToDo", D(1)),
        ]),
        "windows-updates" => reg(&[
            (Hklm, r"SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate\AU", "NoAutoUpdate", D(1)),
            (Hklm, r"SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate\AU", "AUOptions", D(2)),
            (Hklm, WINDOWS_UPDATE, "DeferFeatureUpdates", D(1)),
            (Hklm, WINDOWS_UPDATE, "DeferFeatureUpdatesPeriodInDays", D(365)),
        ]),
        "winsat-benchmark" => Plan { reg: &[], tasks: &[r"\Microsoft\Windows\Maintenance\WinSAT"] },
        // Per-user only: the machine policy would also block Game Bar screenshots.
        "game-dvr" => reg(&[
            (Hkcu, r"System\GameConfigStore", "GameDVR_Enabled", D(0)),
            (Hkcu, r"Software\Microsoft\Windows\CurrentVersion\GameDVR", "AppCaptureEnabled", D(0)),
            (Hkcu, r"Software\Microsoft\Windows\CurrentVersion\GameDVR", "HistoricalCaptureEnabled", D(0)),
        ]),
        "game-mode" => reg(&[
            (Hkcu, r"Software\Microsoft\GameBar", "AutoGameModeEnabled", D(1)),
            (Hkcu, r"Software\Microsoft\GameBar", "AllowAutoGameMode", D(1)),
        ]),
        "hags" => reg(&[(Hklm, r"SYSTEM\CurrentControlSet\Control\GraphicsDrivers", "HwSchMode", D(2))]),
        // DisableOverlays is what current Windows 11 reads; OverlayTestMode covers older builds.
        "disable-mpo" => reg(&[
            (Hklm, r"SYSTEM\CurrentControlSet\Control\GraphicsDrivers", "DisableOverlays", D(1)),
            (Hklm, r"SOFTWARE\Microsoft\Windows\Dwm", "OverlayTestMode", D(5)),
        ]),
        "memory-integrity" => reg(&[(Hklm, HVCI, "Enabled", D(0))]),
        // Windows 11 no longer reads the "GPU Priority" and "SFIO Priority" most guides add here.
        "game-thread-priority" => reg(&[
            (Hklm, GAMES_TASK, "Scheduling Category", S("High")),
            (Hklm, GAMES_TASK, "Priority", D(6)),
        ]),
        "timer-requests" => reg(&[(Hklm, KERNEL, "GlobalTimerResolutionRequests", D(1))]),
        "fullscreen-optimizations" => reg(&[
            (Hkcu, GAME_CONFIG, "GameDVR_FSEBehaviorMode", D(2)),
            (Hkcu, GAME_CONFIG, "GameDVR_HonorUserFSEBehaviorMode", D(1)),
            (Hkcu, GAME_CONFIG, "GameDVR_DXGIHonorFSEWindowsCompatible", D(1)),
            (Hkcu, GAME_CONFIG, "GameDVR_EFSEFeatureFlags", D(0)),
        ]),
        "background-mouse" => reg(&[
            (Hkcu, MOUSE, "RawMouseThrottleEnabled", D(1)),
            (Hkcu, MOUSE, "RawMouseThrottleForced", D(1)),
            (Hkcu, MOUSE, "RawMouseThrottleDuration", D(20)),
            (Hkcu, MOUSE, "RawMouseThrottleLeeway", D(0)),
        ]),
        "game-bar-controller" => reg(&[
            (Hkcu, r"Software\Microsoft\GameBar", "UseNexusForGameBarEnabled", D(0)),
            (Hkcu, r"Software\Microsoft\GameBar", "ShowStartupPanel", D(0)),
        ]),
        "power-throttling" => reg(&[(Hklm, r"SYSTEM\CurrentControlSet\Control\Power\PowerThrottling", "PowerThrottlingOff", D(1))]),
        // The size Microsoft suggests: a full Ethernet packet.
        "udp-fast-send" => reg(&[(Hklm, r"SYSTEM\CurrentControlSet\Services\AFD\Parameters", "FastSendDatagramThreshold", D(1500))]),
        "browser-background" => reg(&[
            (Hklm, r"SOFTWARE\Policies\Microsoft\Edge", "StartupBoostEnabled", D(0)),
            (Hklm, r"SOFTWARE\Policies\Microsoft\Edge", "BackgroundModeEnabled", D(0)),
            (Hklm, r"SOFTWARE\Policies\Google\Chrome", "BackgroundModeEnabled", D(0)),
            (Hklm, r"SOFTWARE\Policies\BraveSoftware\Brave", "BackgroundModeEnabled", D(0)),
        ]),
        "widgets" => reg(&[(Hklm, r"SOFTWARE\Policies\Microsoft\Dsh", "AllowNewsAndInterests", D(0))]),
        "background-apps" => reg(&[
            (Hklm, r"SOFTWARE\Policies\Microsoft\Windows\AppPrivacy", "LetAppsRunInBackground", D(2)),
            (Hkcu, r"Software\Microsoft\Windows\CurrentVersion\BackgroundAccessApplications", "GlobalUserDisabled", D(1)),
        ]),
        "startup-delay" => reg(&[
            (Hkcu, SERIALIZE, "StartupDelayInMSec", D(0)),
            (Hkcu, SERIALIZE, "WaitForIdleState", D(0)),
        ]),
        "offline-maps" => Plan {
            reg: &[(Hklm, r"SYSTEM\Maps", "AutoUpdateEnabled", D(0))],
            tasks: &[r"\Microsoft\Windows\Maps\MapsUpdateTask", r"\Microsoft\Windows\Maps\MapsToastTask"],
        },
        "error-reporting" => Plan {
            reg: &[(Hklm, r"SOFTWARE\Microsoft\Windows\Windows Error Reporting", "Disabled", D(1))],
            tasks: &[r"\Microsoft\Windows\Windows Error Reporting\QueueReporting"],
        },
        // 18 hours is the longest span Windows accepts.
        "update-restarts" => reg(&[
            (Hklm, WINDOWS_UPDATE, "SetActiveHours", D(1)),
            (Hklm, WINDOWS_UPDATE, "ActiveHoursStart", D(8)),
            (Hklm, WINDOWS_UPDATE, "ActiveHoursEnd", D(2)),
        ]),
        // "Managed by the user, off", exactly what `fsutil behavior set disablelastaccess 1` stores.
        "last-access" => reg(&[(Hklm, FILESYSTEM, "NtfsDisableLastAccessUpdate", D(0x8000_0001))]),
        "advertising-id" => reg(&[
            (Hkcu, r"Software\Microsoft\Windows\CurrentVersion\AdvertisingInfo", "Enabled", D(0)),
            (Hklm, r"SOFTWARE\Policies\Microsoft\Windows\AdvertisingInfo", "DisabledByGroupPolicy", D(1)),
        ]),
        "activity-history" => reg(&[
            (Hklm, SYSTEM_POLICY, "PublishUserActivities", D(0)),
            (Hklm, SYSTEM_POLICY, "UploadUserActivities", D(0)),
            (Hklm, SYSTEM_POLICY, "EnableActivityFeed", D(0)),
        ]),
        "tailored-experiences" => reg(&[
            (Hkcu, r"Software\Microsoft\Windows\CurrentVersion\Privacy", "TailoredExperiencesWithDiagnosticDataEnabled", D(0)),
            (Hkcu, r"Software\Policies\Microsoft\Windows\CloudContent", "DisableTailoredExperiencesWithDiagnosticData", D(1)),
        ]),
        "typing-data" => reg(&[
            (Hkcu, r"Software\Microsoft\Input\TIPC", "Enabled", D(0)),
            (Hkcu, r"Software\Microsoft\InputPersonalization\TrainedDataStore", "HarvestContacts", D(0)),
            (Hkcu, r"Software\Microsoft\Personalization\Settings", "AcceptedPrivacyPolicy", D(0)),
        ]),
        "online-speech" => reg(&[(Hkcu, r"Software\Microsoft\Speech_OneCore\Settings\OnlineSpeechPrivacy", "HasAccepted", D(0))]),
        "location" => reg(&[(Hklm, r"SOFTWARE\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\location", "Value", S("Deny"))]),
        "remote-assistance" => reg(&[(Hklm, r"SYSTEM\CurrentControlSet\Control\Remote Assistance", "fAllowToGetHelp", D(0))]),
        "wpbt" => reg(&[(Hklm, r"SYSTEM\CurrentControlSet\Control\Session Manager", "DisableWpbtExecution", D(1))]),
        "start-menu-ads" => reg(&[
            (Hkcu, EXPLORER, "Start_IrisRecommendations", D(0)),
            (Hkcu, EXPLORER, "Start_AccountNotifications", D(0)),
            (Hkcu, EXPLORER, "ShowSyncProviderNotifications", D(0)),
        ]),
        "menu-delay" => reg(&[(Hkcu, DESKTOP, "MenuShowDelay", S("50"))]),
        "window-animations" => reg(&[
            (Hkcu, METRICS, "MinAnimate", S("0")),
            (Hkcu, EXPLORER, "TaskbarAnimations", D(0)),
        ]),
        "transparency" => reg(&[(Hkcu, r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize", "EnableTransparency", D(0))]),
        "key-repeat" => reg(&[
            (Hkcu, KEYBOARD, "KeyboardDelay", S("0")),
            (Hkcu, KEYBOARD, "KeyboardSpeed", S("31")),
        ]),
        "taskbar-end-task" => reg(&[(Hkcu, r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced\TaskbarDeveloperSettings", "TaskbarEndTask", D(1))]),
        // An empty default value hides the Windows 11 menu from Explorer.
        "classic-context-menu" => reg(&[(Hkcu, r"Software\Classes\CLSID\{86ca1aa0-34aa-4e8b-a509-50c905bae2a2}\InprocServer32", "", S(""))]),
        "file-extensions" => reg(&[(Hkcu, EXPLORER, "HideFileExt", D(0))]),
        "long-paths" => reg(&[(Hklm, FILESYSTEM, "LongPathsEnabled", D(1))]),
        _ => Plan::default(),
    }
}

/// Subgroup, setting and target AC value of the cards that edit the active power plan.
fn power_value(id: &str) -> Option<(u128, u128, u32)> {
    match id {
        "usb-power-saving" => Some((power_win::SUB_USB, power_win::USB_SELECTIVE_SUSPEND, 0)),
        "pcie-aspm" => Some((power_win::SUB_PCIEXPRESS, power_win::LINK_STATE, 0)),
        "core-parking" => Some((power_win::SUB_PROCESSOR, power_win::MIN_UNPARKED_CORES, 100)),
        "cpu-energy" => Some((power_win::SUB_PROCESSOR, power_win::ENERGY_PREFERENCE, 0)),
        "disk-sleep" => Some((power_win::SUB_DISK, power_win::DISK_IDLE, 0)),
        "usb3-link-power" => Some((power_win::SUB_USB, power_win::USB3_LINK_POWER, 0)),
        _ => None,
    }
}
const POWER_VALUE_TWEAKS: [&str; 6] =
    ["usb-power-saving", "pcie-aspm", "core-parking", "cpu-energy", "disk-sleep", "usb3-link-power"];

const AUTOLOGGERS: [&str; 2] = ["AutoLogger-Diagtrack-Listener", "CloudExperienceHostOobe"];

/// `false` for cards that only touch the current user's own settings.
pub fn needs_admin(id: &str) -> bool {
    // Windows lets a standard user read, but not write, their own policies.
    let protected = |r: &Reg| r.0 == Hklm || r.1.to_lowercase().starts_with(r"software\policies");
    match id {
        "background-ecoqos" | "windowed-optimizations" => false,
        _ => {
            let p = plan(id);
            p.reg.is_empty() || !p.tasks.is_empty() || p.reg.iter().any(protected)
        }
    }
}

pub fn writes_hkcu(id: &str) -> bool {
    id == "windowed-optimizations" || plan(id).reg.iter().any(|r| r.0 == Hkcu)
}

fn total_ram_kb() -> Option<u32> {
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    // SAFETY: a plain integer struct whose size field is set as documented.
    unsafe {
        let mut mem: MEMORYSTATUSEX = std::mem::zeroed();
        mem.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as u32;
        (GlobalMemoryStatusEx(&mut mem) != 0).then(|| (mem.ullTotalPhys / 1024).min(u64::from(u32::MAX)) as u32)
    }
}

/// `DirectXUserGlobalSettings` with one entry set, every other entry kept as it was.
pub fn with_directx_setting(current: &str, name: &str, value: &str) -> String {
    let mut out: String = current
        .split(';')
        .filter(|e| !e.trim().is_empty())
        .filter(|e| !e.split('=').next().unwrap_or("").trim().eq_ignore_ascii_case(name))
        .map(|e| format!("{e};"))
        .collect();
    out.push_str(&format!("{name}={value};"));
    out
}

fn windowed_optimizations_on() -> bool {
    read_string(Hkcu, DIRECTX, DIRECTX_VALUE)
        .is_some_and(|s| s.split(';').any(|e| e.trim().eq_ignore_ascii_case("SwapEffectUpgradeEnable=1")))
}

// ---------------------------------------------------------------------------- MSI mode

const PCI: &str = r"SYSTEM\CurrentControlSet\Enum\PCI";
const MSI_CLASSES: [&str; 3] = [
    "{4d36e968-e325-11ce-bfc1-08002be10318}", // Display
    "{4d36e96c-e325-11ce-bfc1-08002be10318}", // Media
    "{4d36e972-e325-11ce-bfc1-08002be10318}", // Net
];

/// GPU, audio and network devices whose driver declares MSI support, with the current setting.
/// Storage and every other class is never listed, and a missing key is never created.
fn msi_devices() -> Vec<(String, u32)> {
    let mut out = Vec::new();
    for device in reg_win::subkeys(Hklm, PCI) {
        for instance in reg_win::subkeys(Hklm, &format!("{PCI}\\{device}")) {
            let base = format!("{PCI}\\{device}\\{instance}");
            let class = read_string(Hklm, &base, "ClassGUID").unwrap_or_default();
            if !MSI_CLASSES.iter().any(|c| c.eq_ignore_ascii_case(&class)) {
                continue;
            }
            let key = format!("{base}\\Device Parameters\\Interrupt Management\\MessageSignaledInterruptProperties");
            if let Some(v) = read_dword(Hklm, &key, "MSISupported") {
                out.push((key, v));
            }
        }
    }
    out
}

fn apply_msi(journal: &mut BackupJournal) -> Result<(), String> {
    use crate::sys::backup::RegIo;
    for (key, _) in msi_devices().into_iter().filter(|(_, v)| *v == 0) {
        journal.msi_originals.entry(key.clone()).or_insert(Some(0));
        journal.save()?;
        WinReg.write(&RegKey::new(Hklm, key, "MSISupported"), &RegOriginalValue::Dword(1))?;
    }
    Ok(())
}

pub fn revert_msi(journal: &mut BackupJournal) -> Result<usize, String> {
    use crate::sys::backup::RegIo;
    let mut undone = 0;
    for (key, original) in journal.msi_originals.clone() {
        let reg = RegKey::new(Hklm, key.clone(), "MSISupported");
        // The device may have been removed since.
        if key_exists(Hklm, &key) {
            WinReg.write(&reg, &original.map_or(RegOriginalValue::Absent, RegOriginalValue::Dword))?;
            undone += 1;
        }
        journal.msi_originals.remove(&key);
        journal.save()?;
    }
    Ok(undone)
}

// ---------------------------------------------------------------------------- EcoQoS

/// Applies (or lifts) Windows Efficiency Mode on the running target processes. Processes that
/// deny access are skipped. It is per process, so the engine repeats this while the tweak is on.
pub fn apply_ecoqos(targets: &[String], on: bool) {
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::*;
    use windows_sys::Win32::System::Threading::*;
    if !live() {
        return;
    }
    let mask = if on { PROCESS_POWER_THROTTLING_EXECUTION_SPEED } else { 0 };
    // Clearing both masks hands the decision back to Windows; it does not force high performance.
    let state = PROCESS_POWER_THROTTLING_STATE { Version: 1, ControlMask: mask, StateMask: mask };
    // SAFETY: the entry's size is set before use, every handle is checked and closed once, and
    // `state` matches the size passed with it.
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snapshot == INVALID_HANDLE_VALUE {
            return;
        }
        let mut entry: PROCESSENTRY32W = std::mem::zeroed();
        entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        let mut more = Process32FirstW(snapshot, &mut entry) != 0;
        while more {
            let end = entry.szExeFile.iter().position(|c| *c == 0).unwrap_or(entry.szExeFile.len());
            let exe = String::from_utf16_lossy(&entry.szExeFile[..end]);
            if targets.iter().any(|t| t.eq_ignore_ascii_case(&exe)) {
                let process = OpenProcess(PROCESS_SET_INFORMATION, 0, entry.th32ProcessID);
                if !process.is_null() {
                    SetProcessInformation(
                        process, ProcessPowerThrottling, (&raw const state).cast(),
                        std::mem::size_of::<PROCESS_POWER_THROTTLING_STATE>() as u32,
                    );
                    CloseHandle(process);
                }
            }
            more = Process32NextW(snapshot, &mut entry) != 0;
        }
        CloseHandle(snapshot);
    }
}

// ---------------------------------------------------------------------------- Session settings

/// Makes the running session pick up the pointer, keyboard, menu and animation settings now in
/// the registry. The fallbacks are what Windows ships with.
pub fn refresh_session_settings() {
    use windows_sys::Win32::UI::WindowsAndMessaging::*;
    if !live() {
        return;
    }
    let number = |key: &str, name: &str, default: u32| {
        read_string(Hkcu, key, name).and_then(|v| v.trim().parse::<u32>().ok()).unwrap_or(default)
    };
    let mut animation = ANIMATIONINFO {
        cbSize: std::mem::size_of::<ANIMATIONINFO>() as u32,
        iMinAnimate: number(METRICS, "MinAnimate", 1) as i32,
    };
    // SAFETY: the first three take their value in the second argument; SPI_SETANIMATION reads the
    // struct, whose size is set. No update flags: the registry already holds these values.
    unsafe {
        SystemParametersInfoW(SPI_SETMENUSHOWDELAY, number(DESKTOP, "MenuShowDelay", 400), std::ptr::null_mut(), 0);
        SystemParametersInfoW(SPI_SETKEYBOARDDELAY, number(KEYBOARD, "KeyboardDelay", 1).min(3), std::ptr::null_mut(), 0);
        SystemParametersInfoW(SPI_SETKEYBOARDSPEED, number(KEYBOARD, "KeyboardSpeed", 31).min(31), std::ptr::null_mut(), 0);
        SystemParametersInfoW(SPI_SETANIMATION, animation.cbSize, (&raw mut animation).cast(), 0);
    }
    // The taskbar and Explorer windows re-read their own settings when told which kind changed.
    for area in ["TraySettings", "ImmersiveColorSet"] {
        let area = crate::sys::wide(area);
        // SAFETY: the string outlives the call, which waits at most this long for a stuck window.
        unsafe {
            SendMessageTimeoutW(
                HWND_BROADCAST, WM_SETTINGCHANGE, 0, area.as_ptr() as isize, SMTO_ABORTIFHUNG, 100, std::ptr::null_mut(),
            );
        }
    }
    let read = |name: &str| read_string(Hkcu, MOUSE, name).and_then(|v| v.trim().parse::<i32>().ok());
    let mut accel = [
        read("MouseThreshold1").unwrap_or(6),
        read("MouseThreshold2").unwrap_or(10),
        read("MouseSpeed").unwrap_or(1),
    ];
    let speed = read("MouseSensitivity").unwrap_or(10).clamp(1, 20);
    // SAFETY: SPI_SETMOUSE takes three ints; SPI_SETMOUSESPEED takes its value as the pointer.
    // No update flags: the registry already holds these values.
    unsafe {
        SystemParametersInfoW(SPI_SETMOUSE, 0, accel.as_mut_ptr().cast(), 0);
        SystemParametersInfoW(SPI_SETMOUSESPEED, 0, speed as usize as *mut core::ffi::c_void, 0);
    }
}

// ---------------------------------------------------------------------------- Hibernation

const POWER_CONTROL: &str = r"SYSTEM\CurrentControlSet\Control\Power";

fn hibernation_on() -> bool {
    read_dword(Hklm, POWER_CONTROL, "HibernateEnabled").unwrap_or(0) != 0
}

fn disable_hibernation(journal: &mut BackupJournal) -> Result<(), String> {
    let on = hibernation_on();
    if journal.hibernation_was_on.is_none() {
        journal.hibernation_was_on = Some(on);
        journal.save()?;
    }
    if on { run_hidden("powercfg.exe", &["/hibernate", "off"]) } else { Ok(()) }
}

pub fn revert_hibernation(journal: &mut BackupJournal) -> Result<usize, String> {
    let Some(was_on) = journal.hibernation_was_on else { return Ok(0) };
    if was_on != hibernation_on() {
        run_hidden("powercfg.exe", &["/hibernate", if was_on { "on" } else { "off" }])?;
    }
    journal.hibernation_was_on = None;
    journal.save()?;
    Ok(1)
}

// ---------------------------------------------------------------------------- NVIDIA HDCP

const GPU_CLASS: &str = r"SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}";
const HDCP: &str = "RMHdcpKeyglobZero";

/// Driver settings of the NVIDIA cards in this PC.
fn nvidia_gpus() -> Vec<RegKey> {
    reg_win::subkeys(Hklm, GPU_CLASS)
        .into_iter()
        .map(|k| format!("{GPU_CLASS}\\{k}"))
        .filter(|k| read_string(Hklm, k, "ProviderName").is_some_and(|p| p.to_uppercase().contains("NVIDIA")))
        .map(|k| RegKey::new(Hklm, k, HDCP))
        .collect()
}

fn write_hdcp(value: &RegOriginalValue, journal: &mut BackupJournal) -> Result<(), String> {
    nvidia_gpus().iter().try_for_each(|key| journal.write_reg(&WinReg, key, value))
}

fn restore_hdcp(journal: &mut BackupJournal) -> Result<(), String> {
    for key in network_win::changed_values(journal, GPU_CLASS, HDCP) {
        journal.restore_reg(&WinReg, &key)?;
    }
    Ok(())
}

fn hdcp_off() -> bool {
    let gpus = nvidia_gpus();
    !gpus.is_empty() && gpus.iter().all(|k| read_dword(Hklm, &k.subkey, HDCP) == Some(1))
}

// ---------------------------------------------------------------------------- Dynamic tick

/// What the boot entry says about `disabledynamictick`: "yes", "no", or "absent". `None` when it
/// cannot be read, which includes running without administrator rights.
fn dynamic_tick_setting() -> Option<String> {
    let out = query_hidden("bcdedit.exe", &["/enum", "{current}"]).ok()?;
    out.status.success().then(|| parse_dynamic_tick(&String::from_utf8_lossy(&out.stdout)).to_string())
}

/// The setting's name is never translated, but Yes and No are. Every "no" Windows ships starts
/// with an N, or with its Cyrillic counterpart.
fn parse_dynamic_tick(listing: &str) -> &'static str {
    let line = listing.lines().map(str::trim).find(|l| l.to_lowercase().starts_with("disabledynamictick"));
    match line.and_then(|l| l.split_whitespace().nth(1)) {
        None => "absent",
        Some(v) if v.to_lowercase().starts_with(['n', 'н']) => "no",
        Some(_) => "yes",
    }
}

fn disable_dynamic_tick(journal: &mut BackupJournal) -> Result<(), String> {
    let current = dynamic_tick_setting();
    if current.is_none() && live() {
        return Err("The boot settings could not be read".into());
    }
    let current = current.unwrap_or_else(|| "absent".into());
    if journal.dynamic_tick_original.is_none() {
        journal.dynamic_tick_original = Some(current.clone());
        journal.save()?;
    }
    if current == "yes" { Ok(()) } else { run_hidden("bcdedit.exe", &["/set", "{current}", "disabledynamictick", "yes"]) }
}

pub fn revert_dynamic_tick(journal: &mut BackupJournal) -> Result<usize, String> {
    let Some(original) = journal.dynamic_tick_original.clone() else { return Ok(0) };
    if original == "absent" {
        // Deleting a value that is already gone is an error, so look first.
        if dynamic_tick_setting().is_none_or(|now| now != "absent") {
            run_hidden("bcdedit.exe", &["/deletevalue", "{current}", "disabledynamictick"])?;
        }
    } else {
        run_hidden("bcdedit.exe", &["/set", "{current}", "disabledynamictick", &original])?;
    }
    journal.dynamic_tick_original = None;
    journal.save()?;
    Ok(1)
}

// ---------------------------------------------------------------------------- Apply / detect

fn set_trim(value: u32) -> Result<(), String> {
    let v = value.to_string();
    run_hidden("fsutil.exe", &["behavior", "set", "DisableDeleteNotify", "NTFS", &v])?;
    // ReFS is not present on every edition.
    let _ = run_hidden("fsutil.exe", &["behavior", "set", "DisableDeleteNotify", "ReFS", &v]);
    Ok(())
}

/// The active scheme changes when Tear's plan is applied or removed, and power values belong to
/// a scheme. Runs `change`, then moves the values Tear had set over to the new scheme.
fn keep_power_tweaks(
    journal: &mut BackupJournal,
    change: impl FnOnce(&mut BackupJournal) -> Result<(), String>,
) -> Result<(), String> {
    let before = power_win::active_scheme();
    let ours: Vec<&str> = POWER_VALUE_TWEAKS
        .into_iter()
        .filter(|id| {
            let Some((subgroup, setting, target)) = power_value(id) else { return false };
            before.is_some_and(|scheme| {
                let key = PowerKey { scheme, subgroup, setting };
                journal.power_value_originals.contains_key(&key.journal_key()) && WinPower.read(&key) == Ok(target)
            })
        })
        .collect();
    change(journal)?;
    if power_win::active_scheme() != before {
        for id in ours {
            set_power_value(id, journal)?;
        }
    }
    Ok(())
}

fn set_power_value(id: &str, journal: &mut BackupJournal) -> Result<(), String> {
    let (subgroup, setting, value) = power_value(id).ok_or("Not a power setting")?;
    let scheme = power_win::active_scheme().ok_or("The active power plan could not be read")?;
    journal.write_power(&WinPower, &PowerKey { scheme, subgroup, setting }, value)
}

/// Turns one General card on or off.
pub fn apply_general_tweak(
    id: &str,
    enable: bool,
    journal: &mut BackupJournal,
    settings: &mut UserSettings,
) -> Result<(), String> {
    match (id, enable) {
        ("power-plan", true) => return keep_power_tweaks(journal, power_win::apply_power_plan),
        ("power-plan", false) => {
            return keep_power_tweaks(journal, |j| power_win::revert_power_plan(j).map(|_| ()));
        }
        ("nvidia-profile", true) => return nvidia_win::apply_nvidia_profile(journal).map(|_| ()),
        ("nvidia-profile", false) => return nvidia_win::revert_nvidia_profile(journal).map(|_| ()),
        ("background-ecoqos", on) => {
            apply_ecoqos(&settings.ecoqos_targets, on);
            settings.ecoqos_enabled = on;
            return settings.save();
        }
        ("msi-mode", true) => return apply_msi(journal),
        ("msi-mode", false) => return revert_msi(journal).map(|_| ()),
        ("dynamic-tick", true) => return disable_dynamic_tick(journal),
        ("dynamic-tick", false) => return revert_dynamic_tick(journal).map(|_| ()),
        ("tcp-ack", _) => return network_win::set_instant_ack(enable, journal),
        ("nic-interrupts", _) => return network_win::set_interrupt_moderation_off(enable, journal),
        ("nvidia-hdcp", true) => return write_hdcp(&RegOriginalValue::Dword(1), journal),
        ("nvidia-hdcp", false) => return restore_hdcp(journal),
        ("process-count", _) => {
            let key = RegKey::new(Hklm, SPLIT_KEY, SPLIT_VALUE);
            if !enable {
                return journal.restore_reg(&WinReg, &key).map(|_| ());
            }
            let ram = total_ram_kb().ok_or("Installed memory could not be read")?;
            return journal.write_reg(&WinReg, &key, &RegOriginalValue::Dword(ram.saturating_add(1_048_576)));
        }
        ("windowed-optimizations", _) => {
            let key = RegKey::new(Hkcu, DIRECTX, DIRECTX_VALUE);
            if !enable {
                return journal.restore_reg(&WinReg, &key).map(|_| ());
            }
            let current = read_string(Hkcu, DIRECTX, DIRECTX_VALUE).unwrap_or_default();
            let next = with_directx_setting(&current, "SwapEffectUpgradeEnable", "1");
            return journal.write_reg(&WinReg, &key, &RegOriginalValue::String(next));
        }
        ("etw-autologgers", _) => {
            for logger in AUTOLOGGERS {
                let subkey = format!("{AUTOLOGGER}\\{logger}");
                let key = RegKey::new(Hklm, subkey.as_str(), "Start");
                if !enable {
                    journal.restore_reg(&WinReg, &key)?;
                } else if key_exists(Hklm, &subkey) {
                    journal.write_reg(&WinReg, &key, &RegOriginalValue::Dword(0))?;
                }
            }
            return Ok(());
        }
        _ => {}
    }
    if let Some((subgroup, setting, _)) = power_value(id) {
        return if enable {
            set_power_value(id, journal)
        } else {
            journal.restore_power(&WinPower, subgroup, setting).map(|_| ())
        };
    }

    let p = plan(id);
    if enable && p.reg.is_empty() && !p.tasks.iter().any(|t| reg_win::task_enabled(t).is_some()) {
        return Err("The scheduled task for this could not be read".into());
    }
    if id == "hibernation" {
        if enable { disable_hibernation(journal)? } else { revert_hibernation(journal).map(|_| ())? }
    }
    for (hive, subkey, name, value) in p.reg {
        let key = RegKey::new(*hive, *subkey, *name);
        if enable {
            journal.write_reg(&WinReg, &key, &value.to_reg())?;
        } else {
            journal.restore_reg(&WinReg, &key)?;
        }
    }
    for task in p.tasks {
        if enable {
            reg_win::disable_task(journal, task)?;
        } else {
            reg_win::restore_task(journal, task)?;
        }
    }
    if id == "ssd-trim" {
        set_trim(read_dword(Hklm, FILESYSTEM, "NtfsDisableDeleteNotify").unwrap_or(0))?;
    }
    refresh_after(id);
    Ok(())
}

/// Shows changes that Windows otherwise only picks up at the next sign-in.
fn refresh_after(id: &str) {
    if let "raw-mouse-input" | "menu-delay" | "key-repeat" | "window-animations" | "transparency" | "file-extensions"
    | "taskbar-end-task" = id
    {
        refresh_session_settings();
    }
}

/// Turns a card off, whoever turned it on. Tear's own changes go back to what was there before.
/// If the card is still on after that, another tool or the user did it, and it goes back to how
/// Windows ships. That is journaled like any other change.
pub fn turn_off_general_tweak(
    id: &str,
    journal: &mut BackupJournal,
    settings: &mut UserSettings,
) -> Result<(), String> {
    apply_general_tweak(id, false, journal, settings)?;
    if !detect_general_tweak_state(id, settings) {
        return Ok(());
    }
    reset_to_windows_default(id, journal)?;
    refresh_after(id);
    if live() && detect_general_tweak_state(id, settings) {
        return Err("Windows did not accept this change".into());
    }
    Ok(())
}

fn reset_to_windows_default(id: &str, journal: &mut BackupJournal) -> Result<(), String> {
    match id {
        // On is how Windows ships here, and off would do harm.
        "ssd-trim" => return Err("Windows keeps TRIM on so SSDs stay fast, so Tear leaves it on".into()),
        "msi-mode" => return Err("Your drivers chose this themselves. Turning it off could break them".into()),
        "memory-integrity" => {
            return Err("Turn it back on in Windows Security under Core isolation, which checks your drivers first".into());
        }
        "dynamic-tick" => {
            if journal.dynamic_tick_original.is_none() {
                journal.dynamic_tick_original = Some("yes".into());
                journal.save()?;
            }
            return run_hidden("bcdedit.exe", &["/deletevalue", "{current}", "disabledynamictick"]);
        }
        "tcp-ack" => return network_win::reset_instant_ack(journal),
        "nic-interrupts" => return network_win::reset_interrupt_moderation(journal),
        "nvidia-hdcp" => return write_hdcp(&RegOriginalValue::Absent, journal),
        "process-count" => {
            return journal.write_reg(
                &WinReg, &RegKey::new(Hklm, SPLIT_KEY, SPLIT_VALUE), &RegOriginalValue::Dword(0x38_0000),
            );
        }
        "windowed-optimizations" => {
            let current = read_string(Hkcu, DIRECTX, DIRECTX_VALUE).unwrap_or_default();
            let next = with_directx_setting(&current, "SwapEffectUpgradeEnable", "0");
            return journal.write_reg(
                &WinReg, &RegKey::new(Hkcu, DIRECTX, DIRECTX_VALUE), &RegOriginalValue::String(next),
            );
        }
        // Windows turns the other one off itself once setup is done.
        "etw-autologgers" => {
            let key = RegKey::new(Hklm, format!("{AUTOLOGGER}\\{}", AUTOLOGGERS[0]), "Start");
            return journal.write_reg(&WinReg, &key, &RegOriginalValue::Dword(1));
        }
        _ => {}
    }
    if let Some((subgroup, setting, _)) = power_value(id) {
        let scheme = power_win::active_scheme().ok_or("The active power plan could not be read")?;
        let default = power_win::known_default(setting).ok_or("The Windows default for this is not known")?;
        return journal.write_power(&WinPower, &PowerKey { scheme, subgroup, setting }, default);
    }
    let p = plan(id);
    let mut result = Ok(());
    for (hive, subkey, name, wanted) in p.reg {
        let Some(default) = windows_default(subkey, name) else { continue };
        // Values that are not part of the tweak right now are none of its business. Game Mode is
        // on without any value, so there the "off" has to be written.
        let found = read_value(*hive, subkey, name)?;
        if id == "game-mode" || has_effect(name, &wanted.to_reg(), &found) {
            result = result.and(journal.write_reg(&WinReg, &RegKey::new(*hive, *subkey, *name), &default));
        }
    }
    for task in p.tasks {
        result = result.and(reg_win::enable_task(journal, task));
    }
    if id == "hibernation" && !hibernation_on() {
        if journal.hibernation_was_on.is_none() {
            journal.hibernation_was_on = Some(false);
            journal.save()?;
        }
        result = result.and(run_hidden("powercfg.exe", &["/hibernate", "on"]));
    }
    result
}

/// What a value from [`plan`] is on a fresh Windows 11, where the tweak it belongs to is off.
/// `None` for the ones a fresh Windows already has the same way.
fn windows_default(subkey: &str, name: &str) -> Option<RegOriginalValue> {
    use RegOriginalValue::{Absent, Binary, Dword};
    let text = |s: &str| RegOriginalValue::String(s.into());
    // Policies are never set on a fresh Windows.
    if subkey.to_lowercase().contains(r"\policies\") {
        return Some(Absent);
    }
    Some(match name {
        "Win32PrioritySeparation" => Dword(2),
        "Scheduling Category" => text("Medium"),
        "Priority" => Dword(2),
        "NtfsDisableLastAccessUpdate" => Dword(0x8000_0000),
        // The file system and Game Mode switches, and choices Windows stores as plain on or off.
        "AutoGameModeEnabled" | "AllowAutoGameMode" | "LongPathsEnabled" | "GlobalUserDisabled" | "TaskbarEndTask"
        | "GameDVR_FSEBehaviorMode" | "GameDVR_HonorUserFSEBehaviorMode" | "GameDVR_DXGIHonorFSEWindowsCompatible"
        | "RestrictImplicitInkCollection" | "RestrictImplicitTextCollection" => Dword(0),
        "HwSchMode" => Dword(1),
        "HiberbootEnabled" | "UsageTracking" | "ScoobeSystemSettingEnabled" | "CdpSessionUserAuthzPolicy"
        | "RomeSdkChannelUserAuthzPolicy" | "IsDynamicSearchBoxEnabled" | "IsAADCloudSearchEnabled"
        | "IsMSACloudSearchEnabled" | "AgentActivationEnabled" | "GameDVR_Enabled" | "AppCaptureEnabled"
        | "AutoUpdateEnabled" | "Enabled" | "TailoredExperiencesWithDiagnosticDataEnabled" | "HarvestContacts"
        | "AcceptedPrivacyPolicy" | "HasAccepted" | "fAllowToGetHelp" | "Start_IrisRecommendations"
        | "Start_AccountNotifications" | "ShowSyncProviderNotifications" | "TaskbarAnimations" | "EnableTransparency"
        | "HideFileExt" => Dword(1),
        _ if subkey == CDM => Dword(1),
        "Value" => text("Allow"),
        "MenuShowDelay" => text("400"),
        "MinAnimate" | "KeyboardDelay" | "MouseSpeed" => text("1"),
        "MouseThreshold1" => text("6"),
        "MouseThreshold2" => text("10"),
        "SmoothMouseXCurve" => Binary(DEFAULT_CURVE_X.to_vec()),
        "SmoothMouseYCurve" => Binary(DEFAULT_CURVE_Y.to_vec()),
        "Flags" if subkey.ends_with("StickyKeys") => text("510"),
        "Flags" if subkey.ends_with("ToggleKeys") => text("62"),
        "Flags" => text("126"),
        "MouseSensitivity" | "KeyboardSpeed" | "NearShareChannelUserAuthzPolicy" | "HistoricalCaptureEnabled"
        | "AgentActivationOnLockScreenEnabled" | "GameDVR_EFSEFeatureFlags" | "NtfsDisableDeleteNotify"
        | "RefsDisableDeleteNotification" => return None,
        _ => Absent,
    })
}

/// How many of a card's registry values, from the top of its plan, decide whether it counts as
/// on. The rest are extras that other tools rarely set and that change little by themselves.
fn deciding_values(id: &str) -> usize {
    match id {
        "cloud-sync" | "feedback-tasks" | "media-tracking" | "local-search-box" | "cloud-search"
        | "windows-telemetry" | "usage-insights" | "voice-activation" | "windows-updates" | "disable-mpo"
        | "game-thread-priority" | "background-apps" | "startup-delay" | "advertising-id"
        | "tailored-experiences" | "typing-data" | "start-menu-ads" | "window-animations" => 1,
        "game-dvr" | "background-mouse" | "browser-background" | "activity-history" => 2,
        "raw-mouse-input" | "silent-app-installs" | "fullscreen-optimizations" => 3,
        _ => usize::MAX,
    }
}

/// Whether `found` has the effect a card wants from the value `name`. Other tools store the same
/// setting as a different type, or pick another number that Windows treats alike.
fn has_effect(name: &str, wanted: &RegOriginalValue, found: &RegOriginalValue) -> bool {
    let number = |v: &RegOriginalValue| match v {
        RegOriginalValue::Dword(n) => Some(u64::from(*n)),
        RegOriginalValue::Qword(n) => Some(*n),
        RegOriginalValue::String(s) | RegOriginalValue::ExpandSz(s) => s.trim().parse().ok(),
        _ => None,
    };
    if found == wanted {
        return true;
    }
    let (Some(want), Some(have)) = (number(wanted), number(found)) else { return false };
    match name {
        // Bit 0 turns the accessibility feature on, bit 2 arms its keyboard shortcut.
        "Flags" => have & 0b101 == 0,
        // Short time slices with the strongest foreground boost, whether fixed or variable.
        "Win32PrioritySeparation" => have & 0b11_0011 == want & 0b11_0011,
        // Bit 0 turns the timestamps off; the others say who decided.
        "NtfsDisableLastAccessUpdate" => have & 1 == 1,
        "MenuShowDelay" => have <= want,
        _ => have == want,
    }
}

const TASK_TREE: &str = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Schedule\TaskCache\Tree\Microsoft\Windows";

/// Newer Windows builds ship without the assessment task. Needs no administrator rights.
fn winsat_missing() -> bool {
    key_exists(Hklm, TASK_TREE) && !key_exists(Hklm, &format!(r"{TASK_TREE}\Maintenance\WinSAT"))
}

/// Whether Windows is currently in the state this card describes, whoever put it there.
pub fn detect_general_tweak_state(id: &str, settings: &UserSettings) -> bool {
    match id {
        "power-plan" => return power_win::is_power_plan_active(),
        "nvidia-profile" => return nvidia_win::detect_nvidia_profile_applied(),
        "background-ecoqos" => return settings.ecoqos_enabled,
        "dynamic-tick" => return dynamic_tick_setting().as_deref() == Some("yes"),
        "tcp-ack" => return network_win::instant_ack_on(),
        "nic-interrupts" => return network_win::interrupt_moderation().as_deref() == Some("0"),
        "nvidia-hdcp" => return hdcp_off(),
        "windowed-optimizations" => return windowed_optimizations_on(),
        "msi-mode" => {
            let devices = msi_devices();
            return !devices.is_empty() && devices.iter().all(|(_, v)| *v == 1);
        }
        "process-count" => {
            return match (read_dword(Hklm, SPLIT_KEY, SPLIT_VALUE), total_ram_kb()) {
                (Some(threshold), Some(ram)) => threshold >= ram,
                _ => false,
            };
        }
        "etw-autologgers" => {
            let states: Vec<Option<u32>> = AUTOLOGGERS
                .iter()
                .map(|l| format!("{AUTOLOGGER}\\{l}"))
                .filter(|k| key_exists(Hklm, k))
                .map(|k| read_dword(Hklm, &k, "Start"))
                .collect();
            return !states.is_empty() && states.iter().all(|s| *s == Some(0));
        }
        "hibernation" if hibernation_on() => return false,
        // Windows turns Game Mode on by itself unless one of these says otherwise.
        "game-mode" => {
            return plan(id).reg.iter().all(|(hive, subkey, name, _)| read_dword(*hive, subkey, name) != Some(0));
        }
        "ssd-trim" => return read_dword(Hklm, FILESYSTEM, "NtfsDisableDeleteNotify") == Some(0),
        _ => {}
    }
    if let Some((subgroup, setting, target)) = power_value(id) {
        return power_win::active_scheme()
            .and_then(|scheme| WinPower.read(&PowerKey { scheme, subgroup, setting }).ok())
            == Some(target);
    }
    let p = plan(id);
    let reg = &p.reg[..p.reg.len().min(deciding_values(id))];
    let reg_on = reg.iter().all(|(hive, subkey, name, value)| {
        read_value(*hive, subkey, name).is_ok_and(|found| has_effect(name, &value.to_reg(), &found))
    });
    if !reg_on {
        return false;
    }
    // Tasks this Windows version does not have (or won't show to a standard user) don't count.
    let tasks: Vec<bool> = p.tasks.iter().filter_map(|t| reg_win::task_enabled(t)).collect();
    tasks.iter().all(|enabled| !enabled) && (!reg.is_empty() || !tasks.is_empty())
}

/// Whether the journal holds anything to put back for this card.
pub fn changed_by_tear(id: &str, journal: &BackupJournal) -> bool {
    let has = |hive, subkey: &str, name: &str| {
        journal.registry_originals.contains_key(&RegKey::new(hive, subkey, name).journal_key())
    };
    match id {
        "power-plan" => return true,
        "nvidia-profile" => return journal.nvidia_backup_path.is_some(),
        "background-ecoqos" => return true,
        "msi-mode" => return !journal.msi_originals.is_empty(),
        "dynamic-tick" => return journal.dynamic_tick_original.is_some(),
        "tcp-ack" => return network_win::instant_ack_changed(journal),
        "nic-interrupts" => return network_win::interrupt_moderation_changed(journal),
        "nvidia-hdcp" => return !network_win::changed_values(journal, GPU_CLASS, HDCP).is_empty(),
        "process-count" => return has(Hklm, SPLIT_KEY, SPLIT_VALUE),
        "windowed-optimizations" => return has(Hkcu, DIRECTX, DIRECTX_VALUE),
        "etw-autologgers" => {
            return AUTOLOGGERS.iter().any(|l| has(Hklm, &format!("{AUTOLOGGER}\\{l}"), "Start"));
        }
        "hibernation" if journal.hibernation_was_on.is_some() => return true,
        _ => {}
    }
    if let Some((subgroup, setting, _)) = power_value(id) {
        return journal
            .power_value_originals
            .keys()
            .filter_map(|k| PowerKey::parse(k))
            .any(|k| k.subgroup == subgroup && k.setting == setting);
    }
    let p = plan(id);
    p.reg.iter().any(|(hive, subkey, name, _)| has(*hive, subkey, name))
        || p.tasks.iter().any(|t| journal.task_originals.contains_key(*t))
}

/// Cards that cannot work (or would hurt) on this particular PC, with the reason to show.
pub fn blocked_tweaks() -> Vec<(&'static str, &'static str)> {
    let mut out = Vec::new();
    let cpu = read_string(Hklm, r"HARDWARE\DESCRIPTION\System\CentralProcessor\0", "ProcessorNameString").unwrap_or_default();
    let threads = std::thread::available_parallelism().map_or(0, usize::from);
    if is_dual_ccd_x3d(&cpu, threads, key_exists(Hklm, r"SYSTEM\CurrentControlSet\Services\amd3dvcache")) {
        out.push(("core-parking", "Off on this CPU: AMD parks the cores without V-Cache during games on purpose."));
    }
    if network_win::active_adapter().is_some() && network_win::interrupt_moderation().is_none() {
        out.push(("nic-interrupts", "This network adapter's driver does not offer this setting."));
    }
    if nvidia_gpus().is_empty() {
        out.push(("nvidia-hdcp", "This PC has no NVIDIA graphics card."));
    }
    if winsat_missing() {
        out.push(("winsat-benchmark", "This Windows version no longer has this benchmark, so there is nothing to turn off."));
    }
    let policy = r"SOFTWARE\Policies\Microsoft\Windows\DeviceGuard";
    if read_dword(Hklm, HVCI, "Locked") == Some(1)
        || read_dword(Hklm, policy, "HypervisorEnforcedCodeIntegrity").is_some_and(|v| v != 0)
    {
        out.push(("memory-integrity", "Managed by firmware or policy on this PC, so Tear cannot change it."));
    }
    for id in POWER_VALUE_TWEAKS {
        let Some((subgroup, setting, _)) = power_value(id) else { continue };
        if !out.iter().any(|(blocked, _)| *blocked == id) && !power_win::setting_exists_on_pc(subgroup, setting) {
            out.push((id, "Not exposed by this PC's active power configuration."));
        }
    }
    out
}

/// Whether this PC has a battery.
pub fn is_laptop() -> bool {
    use windows_sys::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
    // SAFETY: a plain integer struct that the call fills in.
    unsafe {
        let mut status: SYSTEM_POWER_STATUS = std::mem::zeroed();
        // 128 means there is no battery, 255 that Windows does not know.
        GetSystemPowerStatus(&mut status) != 0 && status.BatteryFlag != 255 && status.BatteryFlag & 128 == 0
    }
}

fn is_dual_ccd_x3d(cpu: &str, threads: usize, vcache_driver: bool) -> bool {
    vcache_driver || (cpu.to_uppercase().contains("X3D") && threads > 16)
}

/// Notes about cards Windows only partly honors here.
pub fn tweak_notes(tamper_on: bool) -> Vec<(&'static str, &'static str)> {
    let mut out = Vec::new();
    let edition = read_string(Hklm, r"SOFTWARE\Microsoft\Windows NT\CurrentVersion", "EditionID").unwrap_or_default();
    if edition.starts_with("Core") {
        out.push(("windows-updates", "Windows Home ignores these policies."));
    }
    if edition.starts_with("Core") || edition.starts_with("Professional") {
        out.push(("windows-telemetry", "Home and Pro still send required diagnostic data."));
    }
    if tamper_on {
        out.push(("defender-reporting", "Needs Tamper Protection off."));
        out.push(("security-alerts", "Needs Tamper Protection off."));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::general_tweaks::GENERAL_TWEAKS;

    #[test]
    fn every_general_card_is_wired_and_safe() {
        const SPECIAL: [&str; 11] = [
            "power-plan", "nvidia-profile", "process-count", "windowed-optimizations",
            "etw-autologgers", "background-ecoqos", "msi-mode", "dynamic-tick", "tcp-ack", "nic-interrupts",
            "nvidia-hdcp",
        ];
        assert_eq!(GENERAL_TWEAKS.len(), 80);
        for (i, t) in GENERAL_TWEAKS.iter().enumerate() {
            assert!(GENERAL_TWEAKS[..i].iter().all(|o| o.id != t.id && o.title != t.title), "{} is there twice", t.id);
            let p = plan(t.id);
            assert!(
                SPECIAL.contains(&t.id) || power_value(t.id).is_some() || !p.reg.is_empty() || !p.tasks.is_empty(),
                "{} does nothing", t.id
            );
            for (_, _, name, value) in p.reg {
                assert!(!matches!((*name, value), ("DODownloadMode", D(1)) | ("SystemResponsiveness", _) | ("LargeSystemCache", _)));
                assert_ne!(*name, "DisableAntiSpyware");
            }
        }
    }

    /// One click must not do anything a card warns about, or lower the PC's security.
    #[test]
    fn optimize_only_turns_on_cards_without_a_catch() {
        use crate::sys::messages::{OPTIMIZE_PRESET, OPTIMIZE_SERVICES, optimize_preset};
        for (i, id) in OPTIMIZE_PRESET.iter().enumerate() {
            let card = GENERAL_TWEAKS.iter().find(|t| t.id == *id).unwrap_or_else(|| panic!("{id} is not a card"));
            assert!(card.warning.is_none(), "{id} has a warning");
            assert!(!OPTIMIZE_PRESET[..i].contains(id), "{id} is there twice");
        }
        for id in ["windows-updates", "defender-reporting", "security-alerts", "memory-integrity", "nvidia-profile"] {
            assert!(!OPTIMIZE_PRESET.contains(&id), "{id}");
        }
        assert_eq!(optimize_preset(false).next(), Some("power-plan"), "later power settings belong to this plan");
        assert_eq!(optimize_preset(false).count(), OPTIMIZE_PRESET.len());
        assert_eq!(optimize_preset(true).count(), OPTIMIZE_PRESET.len() - 3);
        for id in OPTIMIZE_SERVICES {
            assert!(crate::sys::services_win::units().any(|u| u.id == id), "{id}");
            assert!(crate::data::services::service_warning(id).is_none(), "{id}");
        }
    }

    /// The Windows defaults must really turn a card off, or its switch would snap back.
    #[test]
    fn windows_defaults_turn_every_card_off() {
        for t in GENERAL_TWEAKS.iter().filter(|t| !["ssd-trim", "memory-integrity"].contains(&t.id)) {
            let p = plan(t.id);
            if p.reg.is_empty() {
                continue;
            }
            let deciding = &p.reg[..p.reg.len().min(deciding_values(t.id))];
            let off = deciding.iter().any(|(_, subkey, name, wanted)| {
                windows_default(subkey, name).is_some_and(|d| !has_effect(name, &wanted.to_reg(), &d))
            });
            assert!(off, "{} would stay on", t.id);
            for (_, subkey, name, wanted) in p.reg {
                assert_ne!(windows_default(subkey, name), Some(wanted.to_reg()), "{}: {name} is the tweak itself", t.id);
            }
        }
        for id in POWER_VALUE_TWEAKS {
            let (_, setting, target) = power_value(id).unwrap();
            assert!(power_win::known_default(setting).is_some_and(|d| d != target), "{id}");
        }
    }

    #[test]
    fn dynamic_tick_is_read_in_any_language() {
        let entry = |v: &str| format!("Windows Boot Loader\r\nidentifier {{current}}\r\ndisabledynamictick      {v}\r\nnx OptIn");
        for (value, want) in [("Yes", "yes"), ("Ja", "yes"), ("Oui", "yes"), ("No", "no"), ("Nein", "no"), ("Нет", "no")] {
            assert_eq!(parse_dynamic_tick(&entry(value)), want, "{value}");
        }
        assert_eq!(parse_dynamic_tick("identifier {current}\r\nnx OptIn"), "absent");
    }

    #[test]
    fn settings_from_other_tools_count_as_on() {
        use RegOriginalValue::{Absent, Dword, String as Text};
        let text = |s: &str| Text(s.into());
        // Same number, different registry type.
        assert!(has_effect("MouseSpeed", &text("0"), &Dword(0)));
        assert!(has_effect("AllowTelemetry", &Dword(0), &text("0")));
        assert!(!has_effect("MouseSpeed", &text("0"), &text("1")));
        assert!(!has_effect("MouseSpeed", &text("0"), &Absent));
        // Every value with the shortcut off counts; the Windows defaults (510, 62, 126) do not.
        for off in ["0", "506", "58", "122"] {
            assert!(has_effect("Flags", &text("506"), &text(off)));
        }
        for on in ["510", "62", "126", "511"] {
            assert!(!has_effect("Flags", &text("506"), &text(on)));
        }
        // Off by the user or by Windows itself, but not either kind of on.
        for (stored, off) in [(0x8000_0001, true), (0x8000_0003, true), (1, true), (0x8000_0002, false), (0, false)] {
            assert_eq!(has_effect("NtfsDisableLastAccessUpdate", &Dword(0x8000_0001), &Dword(stored)), off);
        }
        assert!(has_effect("MenuShowDelay", &text("50"), &text("0")));
        assert!(!has_effect("MenuShowDelay", &text("50"), &text("400")));
        // 0x2A is the common alternative to 0x26; 2 is the Windows default and 0x18 favors services.
        assert!(has_effect("Win32PrioritySeparation", &Dword(0x26), &Dword(0x2A)));
        for other in [2, 0x18, 0x28] {
            assert!(!has_effect("Win32PrioritySeparation", &Dword(0x26), &Dword(other)));
        }
        for t in GENERAL_TWEAKS {
            assert!(deciding_values(t.id) == usize::MAX || deciding_values(t.id) <= plan(t.id).reg.len(), "{}", t.id);
        }
    }

    #[test]
    fn directx_settings_keep_other_entries() {
        let f = |s| with_directx_setting(s, "SwapEffectUpgradeEnable", "1");
        assert_eq!(f(""), "SwapEffectUpgradeEnable=1;");
        assert_eq!(f("AutoHDREnable=1;VRROptimizeEnable=0;"), "AutoHDREnable=1;VRROptimizeEnable=0;SwapEffectUpgradeEnable=1;");
        assert_eq!(f("SwapEffectUpgradeEnable=0;AutoHDREnable=1"), "AutoHDREnable=1;SwapEffectUpgradeEnable=1;");
    }

    #[test]
    fn x3d_detection_only_blocks_dual_ccd_parts() {
        assert!(is_dual_ccd_x3d("AMD Ryzen 9 7950X3D 16-Core Processor", 32, false));
        assert!(!is_dual_ccd_x3d("AMD Ryzen 7 7800X3D 8-Core Processor", 16, false));
        assert!(!is_dual_ccd_x3d("Intel(R) Core(TM) i9-14900K", 32, false));
    }
}
