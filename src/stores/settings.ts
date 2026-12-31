import { defineStore } from "pinia";
import { computed, ref, watch } from "vue";
import { invoke, isTauri } from "@tauri-apps/api/core";
import type { HotkeyStatus, UpdateCheckResult, UserSettings } from "@/types";
import { useThemeStore, type ThemeMode } from "./theme";
import { useLibraryStore } from "./library";

const STORAGE_KEY = "portablehub_settings_preview";
const AUTO_CHECK_INTERVAL_MS = 24 * 60 * 60 * 1000;

export const ACCENT_PRESETS: Array<{ name: string; hex: string }> = [
  { name: "靛蓝", hex: "#6864f5" },
  { name: "经典蓝", hex: "#3b82f6" },
  { name: "天青", hex: "#0ea5e9" },
  { name: "青碧", hex: "#10b981" },
  { name: "翠绿", hex: "#22c55e" },
  { name: "琥珀黄", hex: "#eab308" },
  { name: "活力橙", hex: "#f97316" },
  { name: "珊瑚红", hex: "#ef4444" },
  { name: "兰花紫", hex: "#d946ef" },
  { name: "雾蓝", hex: "#7c89c8" },
];

export const DEFAULT_SETTINGS: UserSettings = {
  startWithWindows: false,
  startMinimizedToTray: false,
  minimizeToTray: false,
  closeToTray: true,
  hotkeyEnabled: true,
  globalHotkey: "Ctrl+Alt+Space",
  hideAfterHotkeyLaunch: true,
  hideAfterLaunch: false,
  theme: "Light",
  useMica: false,
  viewMode: "Grid",
  cardSize: "Medium",
  sortBy: "Custom",
  launchClickMode: "DoubleClick",
  accentColor: "#6864f5",
  iconSize: 40,
  showCategory: true,
  showPinnedBar: true,
  showFooterHints: true,
  autoCheckUpdates: true,
  skippedVersion: null,
  lastUpdateCheckAt: null,
};

export function applyAccentVariables(hex: string, isDark: boolean) {
  const root = document.documentElement.style;
  const color = /^#[0-9a-fA-F]{6}$/.test(hex) ? hex : "#6864f5";
  root.setProperty("--accent", color);
  if (isDark) {
    root.setProperty("--accent-hover", `color-mix(in srgb, ${color} 85%, white)`);
    root.setProperty("--accent-strong", `color-mix(in srgb, ${color} 78%, white)`);
    root.setProperty("--accent-soft", `color-mix(in srgb, ${color} 20%, transparent)`);
    root.setProperty("--accent-soft-hover", `color-mix(in srgb, ${color} 28%, transparent)`);
    root.setProperty("--search-border", `color-mix(in srgb, ${color} 48%, transparent)`);
  } else {
    root.setProperty("--accent-hover", `color-mix(in srgb, ${color} 88%, black)`);
    root.setProperty("--accent-strong", `color-mix(in srgb, ${color} 82%, black)`);
    root.setProperty("--accent-soft", `color-mix(in srgb, ${color} 13%, transparent)`);
    root.setProperty("--accent-soft-hover", `color-mix(in srgb, ${color} 20%, transparent)`);
    root.setProperty("--search-border", `color-mix(in srgb, ${color} 45%, transparent)`);
  }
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
  const hotkeyStatus = ref<HotkeyStatus | null>(null);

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
    () => [settings.value.accentColor, themeStore.isDark, settings.value.useMica] as const,
    ([hex, isDark, useMica]) => {
      applyAccentVariables(hex, isDark);
      applyMicaAttribute(useMica);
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
    applyAccentVariables(next.accentColor || "#6864f5", themeStore.isDark);
    applyMicaAttribute(!!next.useMica);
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
        currentVersion: "v2.0.0",
        latestVersion: "v2.0.0",
        hasUpdate: false,
        releaseTitle: "v2.0.0",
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
        currentVersion: "v2.0.0",
        latestVersion: "v2.0.0",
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

  return {
    settings,
    loaded,
    updateInfo,
    isCheckingUpdate,
    hasVisibleUpdate,
    hotkeyStatus,
    loadSettings,
    saveSettings,
    refreshHotkeyStatus,
    applyGlobalHotkey,
    suspendHotkey,
    resumeHotkey,
    checkForUpdates,
    openExternalUrl,
  };
});
