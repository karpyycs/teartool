//! Defender + 4 service categories, 9 subgroups, and 32 Windows service units
//! ported 1:1 from `serviceItems.ts`.

use std::collections::BTreeSet;

/// What breaks when one of these is disabled, shown on its row.
pub fn service_warning(unit_id: &str) -> Option<&'static str> {
    Some(match unit_id {
        "nlasvc" => "Windows may show \"No Internet\"; Store, Xbox and launchers can think you are offline.",
        "rasman" => "Breaks VPN clients.",
        "wpnservice" => "Stops all toast notifications, Discord included.",
        "xblauthmanager" => "Breaks Xbox app and Game Pass sign-in.",
        "bits" => "Breaks Windows Update and some launcher downloads.",
        "fontcache" => "Apps can start slower.",
        "lanmanserver" => "Breaks file and printer sharing.",
        _ => return None,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ServiceCategoryId {
    UserFeatures,
    Connectivity,
    HardwareDisplay,
    WindowsServices,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ServicesFilterOption {
    All,
    Disabled,
    Partial,
    Active,
}

impl ServicesFilterOption {
    pub const ALL: [Self; 4] = [Self::All, Self::Disabled, Self::Partial, Self::Active];

    pub const fn label(self) -> &'static str {
        match self {
            Self::All => "All Services",
            Self::Disabled => "Disabled",
            Self::Partial => "Partial",
            Self::Active => "Active",
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct WindowsServiceUnit {
    pub id: &'static str,
    pub service_name: &'static str,
    pub display_name: &'static str,
    pub default_disabled: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct ServiceSubgroup {
    pub id: &'static str,
    pub title: &'static str,
    pub description: &'static str,
    pub unavailable_reason: Option<&'static str>,
    pub units: &'static [WindowsServiceUnit],
}

#[derive(Clone, Copy, Debug)]
pub struct ServiceCategory {
    pub id: ServiceCategoryId,
    pub title: &'static str,
    pub subgroups: &'static [ServiceSubgroup],
}

pub const DEFENDER_TITLE: &str = "Disable Defender";
pub const DEFENDER_DESC: &str = "Disables Defender real-time scanning, web reputation and phishing checks, vulnerable-driver checks, and scheduled scans.";
pub const DEFENDER_WARNING: &str = "Reduces real-time malware and threat protection.";

pub const SERVICE_CATEGORIES: &[ServiceCategory] = &[
    ServiceCategory {
        id: ServiceCategoryId::UserFeatures,
        title: "User Features",
        subgroups: &[
            ServiceSubgroup {
                id: "platform-devices",
                title: "Disable Platform & Devices",
                description: "Disable Hyper-V integration, mixed reality, connected devices, and platform services.",
                unavailable_reason: None,
                units: &[
                    WindowsServiceUnit {
                        id: "vmicheartbeat",
                        service_name: "vmicheartbeat",
                        display_name: "Hyper-V Heartbeat",
                        default_disabled: true,
                    },
                    WindowsServiceUnit {
                        id: "cdpsvc",
                        service_name: "CDPSvc",
                        display_name: "Connected Devices Platform",
                        default_disabled: false,
                    },
                    WindowsServiceUnit {
                        id: "sharedreality",
                        service_name: "SharedRealitySvc",
                        display_name: "Spatial Data & Mixed Reality",
                        default_disabled: true,
                    },
                    WindowsServiceUnit {
                        id: "wbiosrvc",
                        service_name: "WbioSrvc",
                        display_name: "Windows Biometric Service",
                        default_disabled: false,
                    },
                ],
            },
            ServiceSubgroup {
                id: "communication-data",
                title: "Disable Communication & Data",
                description: "Disable phone, messaging, notifications, and data synchronization services.",
                unavailable_reason: None,
                units: &[
                    WindowsServiceUnit {
                        id: "phonesvc",
                        service_name: "PhoneSvc",
                        display_name: "Phone Service",
                        default_disabled: false,
                    },
                    WindowsServiceUnit {
                        id: "messagingsvc",
                        service_name: "MessagingService",
                        display_name: "Messaging & SMS Sync",
                        default_disabled: false,
                    },
                    WindowsServiceUnit {
                        id: "wpnservice",
                        service_name: "WpnService",
                        display_name: "Windows Push Notifications",
                        default_disabled: false,
                    },
                    WindowsServiceUnit {
                        id: "onesyncsvc",
                        service_name: "OneSyncSvc",
                        display_name: "Sync Host & Contacts",
                        default_disabled: false,
                    },
                ],
            },
        ],
    },
    ServiceCategory {
        id: ServiceCategoryId::Connectivity,
        title: "Connectivity",
        subgroups: &[
            ServiceSubgroup {
                id: "local-discovery",
                title: "Disable Local & Discovery",
                description: "Disable device discovery, peer-to-peer networking, and local network services.",
                unavailable_reason: None,
                units: &[
                    WindowsServiceUnit {
                        id: "fdrespub",
                        service_name: "FDResPub",
                        display_name: "Function Discovery Publication",
                        default_disabled: false,
                    },
                    WindowsServiceUnit {
                        id: "ssdpsrv",
                        service_name: "SSDPSRV",
                        display_name: "SSDP Discovery",
                        default_disabled: false,
                    },
                    WindowsServiceUnit {
                        id: "upnphost",
                        service_name: "upnphost",
                        display_name: "UPnP Device Host",
                        default_disabled: false,
                    },
                    WindowsServiceUnit {
                        id: "p2psvc",
                        service_name: "p2psvc",
                        display_name: "Peer Networking Grouping",
                        default_disabled: false,
                    },
                ],
            },
            ServiceSubgroup {
                id: "remote-sharing",
                title: "Disable Remote & Sharing",
                description: "Disable remote desktop, file sharing, VPN, and proxy services.",
                unavailable_reason: None,
                units: &[
                    WindowsServiceUnit {
                        id: "termservice",
                        service_name: "TermService",
                        display_name: "Remote Desktop Services",
                        default_disabled: false,
                    },
                    WindowsServiceUnit {
                        id: "lanmanserver",
                        service_name: "LanmanServer",
                        display_name: "Server File Sharing",
                        default_disabled: false,
                    },
                    WindowsServiceUnit {
                        id: "rasman",
                        service_name: "RasMan",
                        display_name: "Remote Access & VPN",
                        default_disabled: false,
                    },
                    WindowsServiceUnit {
                        id: "winhttpautoproxy",
                        service_name: "WinHttpAutoProxySvc",
                        display_name: "Web Proxy Auto-Discovery",
                        default_disabled: false,
                    },
                ],
            },
        ],
    },
    ServiceCategory {
        id: ServiceCategoryId::HardwareDisplay,
        title: "Hardware & Display",
        subgroups: &[
            ServiceSubgroup {
                id: "peripherals-display",
                title: "Disable Peripherals & Display",
                description: "Disable printing, sensors, display enhancement, and font caching services.",
                unavailable_reason: None,
                units: &[
                    WindowsServiceUnit {
                        id: "sensrsvc",
                        service_name: "SensrSvc",
                        display_name: "Sensor Monitoring",
                        default_disabled: false,
                    },
                    WindowsServiceUnit {
                        id: "displayenhancement",
                        service_name: "DisplayEnhancementService",
                        display_name: "Display Enhancement",
                        default_disabled: false,
                    },
                    WindowsServiceUnit {
                        id: "fontcache",
                        service_name: "FontCache",
                        display_name: "Windows Font Cache",
                        default_disabled: false,
                    },
                    WindowsServiceUnit {
                        id: "tabletinput",
                        service_name: "TabletInputService",
                        display_name: "Touch Keyboard & Ink",
                        default_disabled: false,
                    },
                ],
            },
            ServiceSubgroup {
                id: "print-misc",
                title: "Disable Print & Misc",
                description: "Disable print configuration, network monitoring, compatibility assistant, and other miscellaneous background services.",
                unavailable_reason: None,
                units: &[
                    WindowsServiceUnit {
                        id: "spooler",
                        service_name: "Spooler",
                        display_name: "Print Spooler",
                        default_disabled: false,
                    },
                    WindowsServiceUnit {
                        id: "printnotify",
                        service_name: "PrintNotify",
                        display_name: "Printer Extensions",
                        default_disabled: false,
                    },
                    WindowsServiceUnit {
                        id: "pcasvc",
                        service_name: "PcaSvc",
                        display_name: "Program Compatibility Assistant",
                        default_disabled: false,
                    },
                    WindowsServiceUnit {
                        id: "nlasvc",
                        service_name: "NlaSvc",
                        display_name: "Network Location Awareness",
                        default_disabled: false,
                    },
                ],
            },
            ServiceSubgroup {
                id: "amd-radeon-services",
                title: "Disable AMD Radeon Driver Services",
                description: "Disable AMD crash recovery and external event services installed with Radeon Software.",
                unavailable_reason: Some("None of this subgroup's optional services are installed on this PC."),
                units: &[],
            },
        ],
    },
    ServiceCategory {
        id: ServiceCategoryId::WindowsServices,
        title: "Windows Services",
        subgroups: &[
            ServiceSubgroup {
                id: "updates-store-xbox",
                title: "Disable Updates & Windows Store/Xbox",
                description: "Disable Windows Update, BITS, Delivery Optimization, and Microsoft Store install services.",
                unavailable_reason: None,
                units: &[
                    WindowsServiceUnit {
                        id: "wuauserv",
                        service_name: "wuauserv",
                        display_name: "Windows Update",
                        default_disabled: false,
                    },
                    WindowsServiceUnit {
                        id: "bits",
                        service_name: "BITS",
                        display_name: "Background Intelligent Transfer",
                        default_disabled: false,
                    },
                    WindowsServiceUnit {
                        id: "dosvc",
                        service_name: "DoSvc",
                        display_name: "Delivery Optimization",
                        default_disabled: true,
                    },
                    WindowsServiceUnit {
                        id: "xblauthmanager",
                        service_name: "XblAuthManager",
                        display_name: "Xbox Live Auth & Store Sync",
                        default_disabled: true,
                    },
                ],
            },
            ServiceSubgroup {
                id: "diagnostics-maintenance",
                title: "Disable Diagnostics & Maintenance",
                description: "Disable search indexing, system diagnostics, performance logging, and maintenance services.",
                unavailable_reason: None,
                units: &[
                    WindowsServiceUnit {
                        id: "wsearch",
                        service_name: "WSearch",
                        display_name: "Windows Search Indexing",
                        default_disabled: false,
                    },
                    WindowsServiceUnit {
                        id: "diagtrack",
                        service_name: "DiagTrack",
                        display_name: "Connected User Telemetry",
                        default_disabled: false,
                    },
                    WindowsServiceUnit {
                        id: "dps",
                        service_name: "DPS",
                        display_name: "Diagnostic Policy Service",
                        default_disabled: false,
                    },
                    WindowsServiceUnit {
                        id: "sysmain",
                        service_name: "SysMain",
                        display_name: "SysMain (Superfetch)",
                        default_disabled: false,
                    },
                ],
            },
        ],
    },
];

pub fn initial_disabled_units() -> BTreeSet<&'static str> {
    let mut set = BTreeSet::new();
    for cat in SERVICE_CATEGORIES {
        for sub in cat.subgroups {
            for unit in sub.units {
                if unit.default_disabled {
                    set.insert(unit.id);
                }
            }
        }
    }
    set
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SubgroupState {
    Unavailable,
    Disabled,
    Partial,
    Active,
}

pub fn subgroup_state(
    sub: &ServiceSubgroup,
    disabled_units: &BTreeSet<&'static str>,
) -> (SubgroupState, usize, usize) {
    if sub.unavailable_reason.is_some() || sub.units.is_empty() {
        return (SubgroupState::Unavailable, 0, 0);
    }
    let total = sub.units.len();
    let disabled = sub.units.iter().filter(|u| disabled_units.contains(u.id)).count();
    let state = if disabled == total {
        SubgroupState::Disabled
    } else if disabled > 0 {
        SubgroupState::Partial
    } else {
        SubgroupState::Active
    };
    (state, disabled, total)
}
