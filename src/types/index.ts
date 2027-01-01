// PortableHub 2.0 TypeScript Definitions

export type ThemeModeSetting = "System" | "Light" | "Dark";
export type SurfaceStyleSetting = "Studio" | "Aura" | "Glass" | "Crisp";
export type ViewModeSetting = "Grid" | "List";
export type CardSizeSetting = "Small" | "Medium" | "Large";
export type SortBySetting = "Custom" | "Name" | "LaunchCount" | "LastLaunchedAt";
export type LaunchClickMode = "DoubleClick" | "SingleClick";
export type SettingsSectionKey = "general" | "appearance" | "startup" | "hotkeys" | "data" | "about";

export interface Category {
  id: number;
  name: string;
  icon?: string | null;
  color?: string | null;
  sortOrder: number;
  isSystem: boolean;
  createdAt?: string;
  updatedAt?: string;
  softwareCount?: number;
}

export interface Software {
  id: number;
  rootId?: number | null;
  name: string;
  exePath: string;
  relativePath?: string | null;
  description?: string | null;
  arguments?: string | null;
  workingDirectory?: string | null;
  iconPath?: string | null;
  categoryId: number;
  isFavorite: boolean;
  launchCount: number;
  lastLaunchedAt?: string | null;
  sortOrder: number;
  runAsAdmin: boolean;
  singleInstance: boolean;
  tags?: string | null;
  linkedSoftwareIds?: string | null;
  createdAt: string;
  updatedAt: string;

  // Runtime computed fields
  isMissing?: boolean;
  isRunning?: boolean;
  categoryName?: string;
  iconCacheBust?: number;
}

export interface SoftwareScanCandidate {
  name: string;
  exePath: string;
  relativePath?: string | null;
  rootId?: number | null;
  iconPath?: string | null;
  suggestedCategoryId: number;
  description?: string | null;
  selected: boolean;
}

export interface LaunchResult {
  success: boolean;
  message?: string | null;
  processId?: number | null;
}

export interface DroppedAppProposal {
  name: string;
  exePath: string;
  arguments?: string | null;
  workingDirectory?: string | null;
  description?: string | null;
  iconPath?: string | null;
  suggestedCategoryId: number;
}

export interface IconUpdate {
  id: number;
  iconPath: string;
}

export interface HotkeyStatus {
  registered: boolean;
  activeHotkey?: string | null;
  lastError?: string | null;
}

export interface UserSettings {
  startWithWindows: boolean;
  startMinimizedToTray: boolean;
  minimizeToTray: boolean;
  closeToTray: boolean;
  hotkeyEnabled: boolean;
  globalHotkey: string;
  hotkeyOpenSearch: boolean;
  hideAfterHotkeyLaunch: boolean;
  hideAfterLaunch: boolean;
  theme: ThemeModeSetting;
  surfaceStyle: SurfaceStyleSetting;
  useMica: boolean;
  viewMode: ViewModeSetting;
  defaultTab: string;
  cardSize: CardSizeSetting;
  sortBy: SortBySetting;
  launchClickMode: LaunchClickMode;
  accentColor: string;
  iconSize: number;
  showCategory: boolean;
  showPinnedBar: boolean;
  showFooterHints: boolean;
  enableAnimations: boolean;
  pinnedOrder: number[];
  autoCheckUpdates: boolean;
  skippedVersion?: string | null;
  lastUpdateCheckAt?: string | null;
  windowWidth?: number | null;
  windowHeight?: number | null;
  windowX?: number | null;
  windowY?: number | null;
  windowMaximized?: boolean;
}

export interface AppDataInfo {
  isPortable: boolean;
  dbPath: string;
  settingsPath: string;
  iconsDir: string;
  appVersion: string;
  repoUrl: string;
  releasesUrl: string;
  isWin11?: boolean;
}

export interface UpdateCheckResult {
  currentVersion: string;
  latestVersion: string;
  hasUpdate: boolean;
  releaseTitle?: string | null;
  releaseNotes?: string | null;
  releaseUrl: string;
  downloadUrl?: string | null;
  assetName?: string | null;
  assetSize?: number | null;
  publishedAt?: string | null;
  channel: string;
  errorMessage?: string | null;
}

export type UpdateDownloadStage =
  | "starting"
  | "downloading"
  | "verifying"
  | "ready"
  | "installing"
  | "cancelled"
  | "error";

export interface UpdateDownloadProgress {
  stage: UpdateDownloadStage;
  downloadedBytes: number;
  totalBytes?: number | null;
  speedBytesPerSec: number;
  percent: number;
  filePath?: string | null;
  fileName?: string | null;
  message?: string | null;
}

export interface BackupSummary {
  filePath: string;
  categoriesCount: number;
  softwareCount: number;
  iconsCount: number;
}

export interface StorageStats {
  dbSizeBytes: number;
  iconsCount: number;
  iconsSizeBytes: number;
  orphanIconsCount: number;
  orphanIconsBytes: number;
  missingPathsCount: number;
}

export interface CleanupResult {
  removedCount: number;
  freedBytes: number;
}

export interface PathRepairSuggestion {
  oldPrefix: string;
  newPrefix: string;
  matchCount: number;
}

export interface MissingPathAnalysis {
  missingCount: number;
  suggestions: PathRepairSuggestion[];
}
