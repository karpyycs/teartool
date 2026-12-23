export type ServiceCategoryId =
  | 'user-features'
  | 'connectivity'
  | 'hardware-display'
  | 'windows-services';

export interface WindowsServiceUnit {
  id: string;
  serviceName: string;
  displayName: string;
  defaultDisabled?: boolean;
}

export interface ServiceSubgroup {
  id: string;
  categoryId: ServiceCategoryId;
  title: string;
  description: string;
  unavailableReason?: string;
  units: readonly WindowsServiceUnit[];
}

export interface ServiceCategory {
  id: ServiceCategoryId;
  title: string;
  subgroups: readonly ServiceSubgroup[];
}

export const DEFENDER_SERVICE = {
  id: 'disable-defender',
  title: 'Disable Defender',
  description:
    'Disables Defender real-time scanning, web reputation and phishing checks, vulnerable-driver checks, and scheduled scans.',
  warning: 'Reduces real-time malware and threat protection.',
} as const;

export const SERVICE_CATEGORIES: readonly ServiceCategory[] = [
  {
    id: 'user-features',
    title: 'User Features',
    subgroups: [
      {
        id: 'platform-devices',
        categoryId: 'user-features',
        title: 'Disable Platform & Devices',
        description:
          'Disable Hyper-V integration, mixed reality, connected devices, and platform services.',
        units: [
          {
            id: 'vmicheartbeat',
            serviceName: 'vmicheartbeat',
            displayName: 'Hyper-V Heartbeat',
            defaultDisabled: true,
          },
          {
            id: 'cdpsvc',
            serviceName: 'CDPSvc',
            displayName: 'Connected Devices Platform',
            defaultDisabled: false,
          },
          {
            id: 'sharedreality',
            serviceName: 'SharedRealitySvc',
            displayName: 'Spatial Data & Mixed Reality',
            defaultDisabled: true,
          },
          {
            id: 'wbiosrvc',
            serviceName: 'WbioSrvc',
            displayName: 'Windows Biometric Service',
            defaultDisabled: false,
          },
        ],
      },
      {
        id: 'communication-data',
        categoryId: 'user-features',
        title: 'Disable Communication & Data',
        description:
          'Disable phone, messaging, notifications, and data synchronization services.',
        units: [
          {
            id: 'phonesvc',
            serviceName: 'PhoneSvc',
            displayName: 'Phone Service',
          },
          {
            id: 'messagingsvc',
            serviceName: 'MessagingService',
            displayName: 'Messaging & SMS Sync',
          },
          {
            id: 'wpnservice',
            serviceName: 'WpnService',
            displayName: 'Windows Push Notifications',
          },
          {
            id: 'onesyncsvc',
            serviceName: 'OneSyncSvc',
            displayName: 'Sync Host & Contacts',
          },
        ],
      },
    ],
  },
  {
    id: 'connectivity',
    title: 'Connectivity',
    subgroups: [
      {
        id: 'local-discovery',
        categoryId: 'connectivity',
        title: 'Disable Local & Discovery',
        description:
          'Disable device discovery, peer-to-peer networking, and local network services.',
        units: [
          {
            id: 'fdrespub',
            serviceName: 'FDResPub',
            displayName: 'Function Discovery Publication',
          },
          {
            id: 'ssdpsrv',
            serviceName: 'SSDPSRV',
            displayName: 'SSDP Discovery',
          },
          {
            id: 'upnphost',
            serviceName: 'upnphost',
            displayName: 'UPnP Device Host',
          },
          {
            id: 'p2psvc',
            serviceName: 'p2psvc',
            displayName: 'Peer Networking Grouping',
          },
        ],
      },
      {
        id: 'remote-sharing',
        categoryId: 'connectivity',
        title: 'Disable Remote & Sharing',
        description:
          'Disable remote desktop, file sharing, VPN, and proxy services.',
        units: [
          {
            id: 'termservice',
            serviceName: 'TermService',
            displayName: 'Remote Desktop Services',
          },
          {
            id: 'lanmanserver',
            serviceName: 'LanmanServer',
            displayName: 'Server File Sharing',
          },
          {
            id: 'rasman',
            serviceName: 'RasMan',
            displayName: 'Remote Access & VPN',
          },
          {
            id: 'winhttpautoproxy',
            serviceName: 'WinHttpAutoProxySvc',
            displayName: 'Web Proxy Auto-Discovery',
          },
        ],
      },
    ],
  },
  {
    id: 'hardware-display',
    title: 'Hardware & Display',
    subgroups: [
      {
        id: 'peripherals-display',
        categoryId: 'hardware-display',
        title: 'Disable Peripherals & Display',
        description:
          'Disable printing, sensors, display enhancement, and font caching services.',
        units: [
          {
            id: 'sensrsvc',
            serviceName: 'SensrSvc',
            displayName: 'Sensor Monitoring',
          },
          {
            id: 'displayenhancement',
            serviceName: 'DisplayEnhancementService',
            displayName: 'Display Enhancement',
          },
          {
            id: 'fontcache',
            serviceName: 'FontCache',
            displayName: 'Windows Font Cache',
          },
          {
            id: 'tabletinput',
            serviceName: 'TabletInputService',
            displayName: 'Touch Keyboard & Ink',
          },
        ],
      },
      {
        id: 'print-misc',
        categoryId: 'hardware-display',
        title: 'Disable Print & Misc',
        description:
          'Disable print configuration, network monitoring, compatibility assistant, and other miscellaneous background services.',
        units: [
          {
            id: 'spooler',
            serviceName: 'Spooler',
            displayName: 'Print Spooler',
          },
          {
            id: 'printnotify',
            serviceName: 'PrintNotify',
            displayName: 'Printer Extensions',
          },
          {
            id: 'pcasvc',
            serviceName: 'PcaSvc',
            displayName: 'Program Compatibility Assistant',
          },
          {
            id: 'nlasvc',
            serviceName: 'NlaSvc',
            displayName: 'Network Location Awareness',
          },
        ],
      },
      {
        id: 'amd-radeon-services',
        categoryId: 'hardware-display',
        title: 'Disable AMD Radeon Driver Services',
        description:
          'Disable AMD crash recovery and external event services installed with Radeon Software.',
        unavailableReason:
          "None of this subgroup's optional services are installed on this PC.",
        units: [],
      },
    ],
  },
  {
    id: 'windows-services',
    title: 'Windows Services',
    subgroups: [
      {
        id: 'updates-store-xbox',
        categoryId: 'windows-services',
        title: 'Disable Updates & Windows Store/Xbox',
        description:
          'Disable Windows Update, BITS, Delivery Optimization, and Microsoft Store install services.',
        units: [
          {
            id: 'wuauserv',
            serviceName: 'wuauserv',
            displayName: 'Windows Update',
            defaultDisabled: false,
          },
          {
            id: 'bits',
            serviceName: 'BITS',
            displayName: 'Background Intelligent Transfer',
            defaultDisabled: false,
          },
          {
            id: 'dosvc',
            serviceName: 'DoSvc',
            displayName: 'Delivery Optimization',
            defaultDisabled: true,
          },
          {
            id: 'xblauthmanager',
            serviceName: 'XblAuthManager',
            displayName: 'Xbox Live Auth & Store Sync',
            defaultDisabled: true,
          },
        ],
      },
      {
        id: 'diagnostics-maintenance',
        categoryId: 'windows-services',
        title: 'Disable Diagnostics & Maintenance',
        description:
          'Disable search indexing, system diagnostics, performance logging, and maintenance services.',
        units: [
          {
            id: 'wsearch',
            serviceName: 'WSearch',
            displayName: 'Windows Search Indexing',
          },
          {
            id: 'diagtrack',
            serviceName: 'DiagTrack',
            displayName: 'Connected User Telemetry',
          },
          {
            id: 'dps',
            serviceName: 'DPS',
            displayName: 'Diagnostic Policy Service',
          },
          {
            id: 'sysmain',
            serviceName: 'SysMain',
            displayName: 'SysMain (Superfetch)',
          },
        ],
      },
    ],
  },
] as const;

export function createInitialDisabledUnits(): Record<string, boolean> {
  const map: Record<string, boolean> = {};
  for (const cat of SERVICE_CATEGORIES) {
    for (const sub of cat.subgroups) {
      for (const unit of sub.units) {
        if (unit.defaultDisabled) {
          map[unit.id] = true;
        }
      }
    }
  }
  return map;
}
