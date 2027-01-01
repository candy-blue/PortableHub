import { defineStore } from "pinia";
import { computed, ref, watch } from "vue";
import { invoke, isTauri } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type {
  HotkeyStatus,
  SurfaceStyleSetting,
  UpdateCheckResult,
  UpdateDownloadProgress,
  UserSettings,
} from "@/types";
import { useThemeStore, type ThemeMode } from "./theme";
import { useLibraryStore } from "./library";

const STORAGE_KEY = "portablehub_settings_preview";
const AUTO_CHECK_INTERVAL_MS = 24 * 60 * 60 * 1000;

export const ACCENT_PRESETS: Array<{ name: string; hex: string }> = [
  { name: "靛蓝", hex: "#4f46e5" },
  { name: "谷歌蓝", hex: "#2563eb" },
  { name: "晴空蓝", hex: "#0284c7" },
  { name: "青黛", hex: "#0d9488" },
  { name: "翠绿", hex: "#16a34a" },
  { name: "琥珀", hex: "#d97706" },
  { name: "落日橙", hex: "#ea580c" },
  { name: "绯红", hex: "#e11d48" },
  { name: "紫罗兰", hex: "#9333ea" },
  { name: "极简石墨", hex: "#475569" },
];

export const SURFACE_STYLE_PRESETS: Array<{
  value: SurfaceStyleSetting;
  label: string;
  badge: string;
  desc: string;
}> = [
  {
    value: "Studio",
    label: "经典纯净 Studio",
    badge: "默认",
    desc: "平衡的留白、细腻投影与清爽层次",
  },
  {
    value: "Aura",
    label: "柔雾微光 Aura",
    badge: "氛围",
    desc: "主题色微光渲染，柔和圆角与光影",
  },
  {
    value: "Glass",
    label: "雾面玻璃 Glass",
    badge: "毛玻璃",
    desc: "磨砂半透玻璃质感，柔光底纹与高光描边",
  },
  {
    value: "Crisp",
    label: "锐利高效 Crisp",
    badge: "极简",
    desc: "清晰边框与紧凑圆角，低阴影高对比度",
  },
];

export const DEFAULT_SETTINGS: UserSettings = {
  startWithWindows: false,
  startMinimizedToTray: false,
  minimizeToTray: false,
  closeToTray: true,
  hotkeyEnabled: true,
  globalHotkey: "Ctrl+Alt+Space",
  hotkeyOpenSearch: false,
  hideAfterHotkeyLaunch: true,
  hideAfterLaunch: false,
  theme: "Light",
  surfaceStyle: "Studio",
  useMica: false,
  viewMode: "Grid",
  defaultTab: "all",
  cardSize: "Medium",
  sortBy: "Custom",
  launchClickMode: "DoubleClick",
  accentColor: "#4f46e5",
  iconSize: 40,
  showCategory: true,
  showPinnedBar: true,
  showFooterHints: true,
  enableAnimations: true,
  pinnedOrder: [],
  autoCheckUpdates: true,
  skippedVersion: null,
  lastUpdateCheckAt: null,
};

export function applyAccentVariables(hex: string, isDark: boolean) {
  const root = document.documentElement.style;
  const color = /^#[0-9a-fA-F]{6}$/.test(hex) ? hex : "#4f46e5";
  root.setProperty("--accent", color);
  if (isDark) {
    root.setProperty("--accent-hover", `color-mix(in srgb, ${color} 84%, white)`);
    root.setProperty("--accent-strong", `color-mix(in srgb, ${color} 74%, white)`);
    root.setProperty("--accent-soft", `color-mix(in srgb, ${color} 18%, transparent)`);
    root.setProperty("--accent-soft-hover", `color-mix(in srgb, ${color} 26%, transparent)`);
    root.setProperty("--accent-glow", `color-mix(in srgb, ${color} 32%, transparent)`);
    root.setProperty("--accent-tint-canvas", `color-mix(in srgb, ${color} 5%, transparent)`);
    root.setProperty("--accent-tint-chrome", `color-mix(in srgb, ${color} 8%, transparent)`);
    root.setProperty("--search-border", `color-mix(in srgb, ${color} 52%, transparent)`);
  } else {
    root.setProperty("--accent-hover", `color-mix(in srgb, ${color} 88%, black)`);
    root.setProperty("--accent-strong", `color-mix(in srgb, ${color} 80%, black)`);
    root.setProperty("--accent-soft", `color-mix(in srgb, ${color} 12%, transparent)`);
    root.setProperty("--accent-soft-hover", `color-mix(in srgb, ${color} 19%, transparent)`);
    root.setProperty("--accent-glow", `color-mix(in srgb, ${color} 24%, transparent)`);
    root.setProperty("--accent-tint-canvas", `color-mix(in srgb, ${color} 4%, transparent)`);
    root.setProperty("--accent-tint-chrome", `color-mix(in srgb, ${color} 6%, transparent)`);
    root.setProperty("--search-border", `color-mix(in srgb, ${color} 45%, transparent)`);
  }
}

export function applySurfaceStyleAttribute(style?: string | null) {
  const valid: SurfaceStyleSetting =
    style === "Aura" || style === "Glass" || style === "Crisp" ? style : "Studio";
  document.documentElement.setAttribute("data-surface", valid);
}

export function applyAnimationsAttribute(enabled: boolean) {
  document.documentElement.setAttribute("data-animations", enabled ? "on" : "off");
}

export function applyMicaAttribute(enabled: boolean) {
  if (enabled) {
    document.documentElement.setAttribute("data-mica", "true");
  } else {
    document.documentElement.removeAttribute("data-mica");
  }
}

export const useSettingsStore = defineStore("settings", () => {
  const settings = ref<UserSettings>({ ...DEFAULT_SETTINGS });
  const loaded = ref(false);
  const updateInfo = ref<UpdateCheckResult | null>(null);
  const isCheckingUpdate = ref(false);
  const downloadProgress = ref<UpdateDownloadProgress | null>(null);
  const hotkeyStatus = ref<HotkeyStatus | null>(null);

  let downloadListenerAttached = false;
  let previewDownloadTimer: number | null = null;

  const isDownloadingUpdate = computed(() => {
    const st = downloadProgress.value?.stage;
    return st === "starting" || st === "downloading" || st === "verifying" || st === "installing";
  });

  const themeStore = useThemeStore();

  const hasVisibleUpdate = computed(() => {
    if (!updateInfo.value?.hasUpdate) return false;
    const skipped = settings.value.skippedVersion?.trim().toLowerCase();
    if (skipped && updateInfo.value.latestVersion.trim().toLowerCase() === skipped) {
      return false;
    }
    return true;
  });

  watch(
    () =>
      [
        settings.value.accentColor,
        themeStore.isDark,
        settings.value.useMica,
        settings.value.surfaceStyle,
        settings.value.enableAnimations,
      ] as const,
    ([hex, isDark, useMica, surfaceStyle, enableAnimations]) => {
      applyAccentVariables(hex, isDark);
      applyMicaAttribute(useMica);
      applySurfaceStyleAttribute(surfaceStyle);
      applyAnimationsAttribute(enableAnimations !== false);
    },
    { immediate: true }
  );

  function syncStoresFromSettings(next: UserSettings) {
    const libraryStore = useLibraryStore();

    themeStore.applyTheme((next.theme as ThemeMode) || "Light");
    if (next.viewMode === "Grid" || next.viewMode === "List") {
      libraryStore.viewMode = next.viewMode;
    }
    if (next.cardSize === "Small" || next.cardSize === "Medium" || next.cardSize === "Large") {
      libraryStore.cardSize = next.cardSize;
    }
    if (
      next.sortBy === "Custom" ||
      next.sortBy === "Name" ||
      next.sortBy === "LaunchCount" ||
      next.sortBy === "LastLaunchedAt"
    ) {
      libraryStore.sortBy = next.sortBy;
    }
    applyAccentVariables(next.accentColor || "#4f46e5", themeStore.isDark);
    applyMicaAttribute(!!next.useMica);
    applySurfaceStyleAttribute(next.surfaceStyle || "Studio");
    applyAnimationsAttribute(next.enableAnimations !== false);
  }

  async function loadSettings() {
    if (!isTauri()) {
      try {
        const raw = localStorage.getItem(STORAGE_KEY);
        if (raw) {
          settings.value = { ...DEFAULT_SETTINGS, ...JSON.parse(raw) };
        }
      } catch {
        // Ignore storage parse error
      }
      syncStoresFromSettings(settings.value);
      loaded.value = true;
      return;
    }

    try {
      const remote = await invoke<UserSettings>("get_settings");
      settings.value = { ...DEFAULT_SETTINGS, ...remote };
      syncStoresFromSettings(settings.value);
      void ensureDownloadListener();
    } catch (err) {
      console.error("Failed to load settings:", err);
      syncStoresFromSettings(settings.value);
    } finally {
      loaded.value = true;
    }
  }

  async function saveSettings(patch: Partial<UserSettings>): Promise<UserSettings> {
    const candidate: UserSettings = {
      ...settings.value,
      ...patch,
    };

    if (!isTauri()) {
      settings.value = candidate;
      try {
        localStorage.setItem(STORAGE_KEY, JSON.stringify(candidate));
      } catch {
        // Ignore storage quota error
      }
      syncStoresFromSettings(candidate);
      return candidate;
    }

    const saved = await invoke<UserSettings>("update_settings", {
      newSettings: candidate,
    });
    settings.value = { ...DEFAULT_SETTINGS, ...saved };
    syncStoresFromSettings(settings.value);
    return settings.value;
  }

  async function checkForUpdates(force = false): Promise<UpdateCheckResult | null> {
    if (isCheckingUpdate.value) return updateInfo.value;

    if (!force) {
      if (!settings.value.autoCheckUpdates) return null;
      const lastRaw = settings.value.lastUpdateCheckAt;
      if (lastRaw) {
        const elapsed = Date.now() - new Date(lastRaw).getTime();
        if (Number.isFinite(elapsed) && elapsed >= 0 && elapsed < AUTO_CHECK_INTERVAL_MS) {
          return updateInfo.value;
        }
      }
    }

    if (!isTauri()) {
      const mock: UpdateCheckResult = {
        currentVersion: "v2.3.0",
        latestVersion: "v2.3.0",
        hasUpdate: false,
        releaseTitle: "v2.3.0",
        releaseNotes: "当前处于浏览器预览模式，桌面端将通过 GitHub 三级免限流通道检查最新版本。",
        releaseUrl: "https://github.com/candy-blue/PortableHub/releases",
        channel: "preview",
      };
      updateInfo.value = mock;
      return mock;
    }

    isCheckingUpdate.value = true;
    try {
      const res = await invoke<UpdateCheckResult>("check_for_updates");
      updateInfo.value = res;
      if (!res.errorMessage) {
        settings.value.lastUpdateCheckAt = new Date().toISOString();
      }
      return res;
    } catch (err) {
      const fallback: UpdateCheckResult = {
        currentVersion: "v2.3.0",
        latestVersion: "v2.3.0",
        hasUpdate: false,
        releaseUrl: "https://github.com/candy-blue/PortableHub/releases",
        channel: "error",
        errorMessage: String(err),
      };
      updateInfo.value = fallback;
      return fallback;
    } finally {
      isCheckingUpdate.value = false;
    }
  }

  async function ensureDownloadListener() {
    if (downloadListenerAttached || !isTauri()) return;
    downloadListenerAttached = true;
    try {
      await listen<UpdateDownloadProgress>(
        "update-download-progress",
        event => {
          downloadProgress.value = event.payload;
        }
      );
    } catch (err) {
      downloadListenerAttached = false;
      console.error("Failed to attach update download listener:", err);
    }
  }

  function resetDownloadState() {
    if (previewDownloadTimer !== null) {
      window.clearInterval(previewDownloadTimer);
      previewDownloadTimer = null;
    }
    downloadProgress.value = null;
  }

  async function installDownloadedUpdate(explicitPath?: string): Promise<void> {
    const targetPath = explicitPath || downloadProgress.value?.filePath;
    if (!targetPath) {
      throw new Error("未找到已下载的安装包路径");
    }
    if (!isTauri()) {
      downloadProgress.value = {
        stage: "installing",
        downloadedBytes: downloadProgress.value?.totalBytes || 0,
        totalBytes: downloadProgress.value?.totalBytes || 0,
        speedBytesPerSec: 0,
        percent: 100,
        filePath: targetPath,
        fileName: downloadProgress.value?.fileName,
        message: "预览模式：已模拟启动安装向导并退出。",
      };
      return;
    }
    await invoke("install_downloaded_update", { filePath: targetPath });
  }

  async function revealDownloadedUpdate(explicitPath?: string): Promise<void> {
    const targetPath = explicitPath || downloadProgress.value?.filePath;
    if (!targetPath || !isTauri()) return;
    await invoke("reveal_file_in_explorer", { filePath: targetPath });
  }

  async function cancelInAppUpdate(): Promise<void> {
    if (previewDownloadTimer !== null) {
      window.clearInterval(previewDownloadTimer);
      previewDownloadTimer = null;
      downloadProgress.value = {
        stage: "cancelled",
        downloadedBytes: downloadProgress.value?.downloadedBytes || 0,
        totalBytes: downloadProgress.value?.totalBytes || null,
        speedBytesPerSec: 0,
        percent: downloadProgress.value?.percent || 0,
        fileName: downloadProgress.value?.fileName,
        message: "已取消下载",
      };
      return;
    }
    if (!isTauri()) return;
    await invoke("cancel_update_download");
  }

  async function startInAppUpdate(autoInstall = true): Promise<string | null> {
    const info = updateInfo.value;
    if (!info?.downloadUrl) {
      throw new Error("未获取到可用的更新包直链");
    }
    if (isDownloadingUpdate.value) return null;

    if (!isTauri()) {
      const total = info.assetSize || 2_870_000;
      const name = info.assetName || `PortableHub-${info.latestVersion}-Setup-x64.exe`;
      let downloaded = 0;
      downloadProgress.value = {
        stage: "starting",
        downloadedBytes: 0,
        totalBytes: total,
        speedBytesPerSec: 0,
        percent: 0,
        fileName: name,
        message: "正在连接下载服务器...",
      };
      return await new Promise<string | null>(resolve => {
        previewDownloadTimer = window.setInterval(() => {
          downloaded = Math.min(total, downloaded + Math.round(total * 0.16));
          const percent = Math.min(100, (downloaded / total) * 100);
          if (downloaded >= total) {
            if (previewDownloadTimer !== null) {
              window.clearInterval(previewDownloadTimer);
              previewDownloadTimer = null;
            }
            const fakePath = `C:\\Temp\\PortableHub-Updates\\${name}`;
            downloadProgress.value = {
              stage: "ready",
              downloadedBytes: total,
              totalBytes: total,
              speedBytesPerSec: 1_900_000,
              percent: 100,
              filePath: fakePath,
              fileName: name,
              message: "预览模式：安装包已下载就绪",
            };
            resolve(fakePath);
          } else {
            downloadProgress.value = {
              stage: "downloading",
              downloadedBytes: downloaded,
              totalBytes: total,
              speedBytesPerSec: 1_900_000,
              percent,
              fileName: name,
            };
          }
        }, 180);
      });
    }

    await ensureDownloadListener();
    downloadProgress.value = {
      stage: "starting",
      downloadedBytes: 0,
      totalBytes: info.assetSize || null,
      speedBytesPerSec: 0,
      percent: 0,
      fileName: info.assetName || null,
      message: "正在连接下载服务器...",
    };

    try {
      const savedPath = await invoke<string>("download_update_package", {
        url: info.downloadUrl,
        assetName: info.assetName || null,
        expectedSize: info.assetSize || null,
      });

      const isExe = (info.assetName || savedPath).toLowerCase().endsWith(".exe");
      if (autoInstall && isExe) {
        await new Promise(resolve => window.setTimeout(resolve, 450));
        await installDownloadedUpdate(savedPath);
      }
      return savedPath;
    } catch (err) {
      const msg = String(err);
      if (downloadProgress.value?.stage !== "cancelled") {
        downloadProgress.value = {
          stage: "error",
          downloadedBytes: downloadProgress.value?.downloadedBytes || 0,
          totalBytes: downloadProgress.value?.totalBytes || info.assetSize || null,
          speedBytesPerSec: 0,
          percent: downloadProgress.value?.percent || 0,
          fileName: downloadProgress.value?.fileName || info.assetName || null,
          message: msg,
        };
      }
      throw err;
    }
  }

  async function openExternalUrl(url: string) {
    if (!url) return;
    if (!isTauri()) {
      window.open(url, "_blank", "noopener,noreferrer");
      return;
    }
    await invoke("open_external_url", { url });
  }

  async function refreshHotkeyStatus(): Promise<HotkeyStatus | null> {
    if (!isTauri()) {
      const mock: HotkeyStatus = {
        registered: settings.value.hotkeyEnabled,
        activeHotkey: settings.value.hotkeyEnabled ? settings.value.globalHotkey : null,
        lastError: null,
      };
      hotkeyStatus.value = mock;
      return mock;
    }
    try {
      const st = await invoke<HotkeyStatus>("get_hotkey_status");
      hotkeyStatus.value = st;
      return st;
    } catch {
      return null;
    }
  }

  async function applyGlobalHotkey(enabled: boolean, combo: string): Promise<HotkeyStatus> {
    const cleanCombo = combo.trim() || settings.value.globalHotkey || "Ctrl+Alt+Space";
    if (!isTauri()) {
      settings.value.hotkeyEnabled = enabled;
      settings.value.globalHotkey = cleanCombo;
      try {
        localStorage.setItem(STORAGE_KEY, JSON.stringify(settings.value));
      } catch {
        // Ignore storage quota error
      }
      const mock: HotkeyStatus = {
        registered: enabled,
        activeHotkey: enabled ? cleanCombo : null,
        lastError: null,
      };
      hotkeyStatus.value = mock;
      return mock;
    }

    const st = await invoke<HotkeyStatus>("set_global_hotkey", {
      enabled,
      combo: cleanCombo,
    });
    settings.value.hotkeyEnabled = enabled;
    settings.value.globalHotkey = cleanCombo;
    hotkeyStatus.value = st;
    return st;
  }

  async function suspendHotkey(): Promise<void> {
    if (!isTauri()) return;
    try {
      await invoke("suspend_global_hotkey");
    } catch {
      // Ignore suspend errors
    }
  }

  async function resumeHotkey(): Promise<void> {
    if (!isTauri()) return;
    try {
      await invoke("resume_global_hotkey");
    } catch {
      // Ignore resume errors
    }
  }

  async function setHotkeyRecording(recording: boolean, resume = true): Promise<void> {
    if (!isTauri()) return;
    try {
      await invoke("set_hotkey_recording", { recording, resume });
    } catch {
      // Ignore recording state sync errors
    }
  }

  return {
    settings,
    loaded,
    updateInfo,
    isCheckingUpdate,
    downloadProgress,
    isDownloadingUpdate,
    hasVisibleUpdate,
    hotkeyStatus,
    loadSettings,
    saveSettings,
    refreshHotkeyStatus,
    applyGlobalHotkey,
    suspendHotkey,
    resumeHotkey,
    setHotkeyRecording,
    checkForUpdates,
    startInAppUpdate,
    cancelInAppUpdate,
    installDownloadedUpdate,
    revealDownloadedUpdate,
    resetDownloadState,
    openExternalUrl,
  };
});
