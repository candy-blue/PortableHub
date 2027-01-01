<template>
  <NConfigProvider
    :theme="themeStore.isDark ? darkTheme : null"
    :theme-overrides="themeOverrides"
    :locale="zhCN"
    :date-locale="dateZhCN"
  >
    <NLoadingBarProvider>
      <NDialogProvider>
        <NNotificationProvider>
          <NMessageProvider>
            <AppShell />
          </NMessageProvider>
        </NNotificationProvider>
      </NDialogProvider>
    </NLoadingBarProvider>
  </NConfigProvider>
</template>

<script setup lang="ts">
import { onMounted, onUnmounted, computed } from "vue";
import {
  NConfigProvider,
  NLoadingBarProvider,
  NDialogProvider,
  NNotificationProvider,
  NMessageProvider,
  darkTheme,
  zhCN,
  dateZhCN,
  type GlobalThemeOverrides,
} from "naive-ui";
import { isTauri } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import AppShell from "@/layouts/AppShell.vue";
import { useThemeStore } from "@/stores/theme";
import { useLibraryStore } from "@/stores/library";
import { useSettingsStore } from "@/stores/settings";

const APP_FONT_FAMILY =
  '"Google Sans Variable", "Google Sans", "Noto Sans SC", "Source Han Sans SC", "Microsoft YaHei UI", system-ui, sans-serif';

const themeStore = useThemeStore();
const libraryStore = useLibraryStore();
const settingsStore = useSettingsStore();

let unlistenHotkey: UnlistenFn | null = null;
let unlistenTrayUpdate: UnlistenFn | null = null;
let runningPollTimer: number | null = null;
let silentUpdateTimer: number | null = null;

function handleWindowFocus() {
  void libraryStore.refreshRunningStatus();
}

const themeOverrides = computed<GlobalThemeOverrides>(() => {
  const isDark = themeStore.isDark;
  const accent = settingsStore.settings.accentColor || "#4f46e5";
  const surface = settingsStore.settings.surfaceStyle || "Studio";
  const isCrisp = surface === "Crisp";
  const isGlass = surface === "Glass";
  return {
    common: {
      primaryColor: accent,
      primaryColorHover: accent,
      primaryColorPressed: accent,
      primaryColorSuppl: accent,
      infoColor: accent,
      successColor: isDark ? "#22c55e" : "#107c41",
      warningColor: "#f59e0b",
      errorColor: isDark ? "#f87171" : "#dc2626",
      bodyColor: isGlass
        ? (isDark ? "#0b0e17" : "#eaeef8")
        : (isDark ? "#141720" : "#f8f9fc"),
      cardColor: isGlass
        ? (isDark ? "rgba(28, 33, 48, 0.76)" : "rgba(255, 255, 255, 0.78)")
        : (isDark ? "#1d202c" : "#ffffff"),
      modalColor: isGlass
        ? (isDark ? "rgba(28, 33, 48, 0.76)" : "rgba(255, 255, 255, 0.78)")
        : (isDark ? "#1d202c" : "#ffffff"),
      popoverColor: isGlass
        ? (isDark ? "rgba(28, 33, 48, 0.76)" : "rgba(255, 255, 255, 0.78)")
        : (isDark ? "#242838" : "#ffffff"),
      inputColor: isGlass
        ? (isDark ? "rgba(16, 20, 32, 0.68)" : "rgba(255, 255, 255, 0.72)")
        : (isDark ? "#101218" : "#ffffff"),
      borderColor: isDark
        ? (isCrisp ? "rgba(255, 255, 255, 0.16)" : isGlass ? "rgba(255, 255, 255, 0.18)" : "rgba(255, 255, 255, 0.1)")
        : (isCrisp ? "rgba(15, 23, 42, 0.16)" : isGlass ? "rgba(15, 23, 42, 0.14)" : "rgba(15, 23, 42, 0.1)"),
      dividerColor: isDark ? "rgba(255, 255, 255, 0.08)" : "rgba(15, 23, 42, 0.08)",
      textColorBase: isDark ? "#f3f5fa" : "#14161f",
      textColor1: isDark ? "#f3f5fa" : "#14161f",
      textColor2: isDark ? "#a3adc2" : "#565d70",
      textColor3: isDark ? "#737c94" : "#80879b",
      fontSize: "14px",
      fontSizeMedium: "14px",
      fontSizeSmall: "13px",
      borderRadius: isCrisp ? "8px" : isGlass ? "12px" : "10px",
      borderRadiusSmall: isCrisp ? "6px" : "8px",
      fontFamily: APP_FONT_FAMILY,
    },
    Card: {
      borderRadius: isCrisp ? "10px" : isGlass ? "16px" : "14px",
      paddingMedium: "22px",
      titleFontSizeMedium: "17px",
      color: isGlass
        ? (isDark ? "rgba(28, 33, 48, 0.76)" : "rgba(255, 255, 255, 0.78)")
        : (isDark ? "#1d202c" : "#ffffff"),
      colorModal: isGlass
        ? (isDark ? "rgba(28, 33, 48, 0.76)" : "rgba(255, 255, 255, 0.78)")
        : (isDark ? "#1d202c" : "#ffffff"),
      colorPopover: isGlass
        ? (isDark ? "rgba(28, 33, 48, 0.76)" : "rgba(255, 255, 255, 0.78)")
        : (isDark ? "#242838" : "#ffffff"),
    },
    Button: {
      borderRadiusMedium: isCrisp ? "7px" : "9px",
      borderRadiusSmall: isCrisp ? "6px" : "8px",
      borderRadiusTiny: "6px",
      fontWeight: "500",
      textColorPrimary: "#ffffff",
      textColorHoverPrimary: "#ffffff",
      textColorPressedPrimary: "#ffffff",
      textColorFocusPrimary: "#ffffff",
      textColorDisabledPrimary: "rgba(255, 255, 255, 0.65)",
      colorPrimary: accent,
      colorHoverPrimary: accent,
      colorPressedPrimary: accent,
      colorFocusPrimary: accent,
    },
    Input: {
      borderRadius: isCrisp ? "7px" : "9px",
    },
    Select: {
      peers: {
        InternalSelection: {
          borderRadius: isCrisp ? "8px" : isGlass ? "12px" : "10px",
          color: isGlass
            ? (isDark ? "rgba(28, 33, 48, 0.72)" : "rgba(255, 255, 255, 0.72)")
            : (isDark ? "#1d202c" : "#ffffff"),
          colorActive: isGlass
            ? (isDark ? "rgba(38, 45, 66, 0.84)" : "rgba(255, 255, 255, 0.88)")
            : (isDark ? "#242838" : "#ffffff"),
          textColor: isDark ? "#f3f5fa" : "#14161f",
          placeholderColor: isDark ? "#737c94" : "#80879b",
          arrowColor: isDark ? "#a3adc2" : "#565d70",
          border: isDark
            ? (isCrisp ? "1px solid rgba(255, 255, 255, 0.18)" : isGlass ? "1px solid rgba(255, 255, 255, 0.2)" : "1px solid rgba(255, 255, 255, 0.11)")
            : (isCrisp ? "1px solid rgba(15, 23, 42, 0.18)" : isGlass ? "1px solid rgba(15, 23, 42, 0.14)" : "1px solid rgba(15, 23, 42, 0.11)"),
          borderHover: `1px solid ${accent}`,
          borderActive: `1px solid ${accent}`,
          borderFocus: `1px solid ${accent}`,
        },
        InternalSelectMenu: {
          borderRadius: isCrisp ? "9px" : isGlass ? "14px" : "12px",
          color: isGlass
            ? (isDark ? "rgba(28, 33, 48, 0.78)" : "rgba(255, 255, 255, 0.82)")
            : (isDark ? "#242838" : "#ffffff"),
        },
      },
    },
    Modal: {
      borderRadius: isCrisp ? "12px" : isGlass ? "18px" : "16px",
      color: isGlass
        ? (isDark ? "rgba(28, 33, 48, 0.76)" : "rgba(255, 255, 255, 0.78)")
        : (isDark ? "#1d202c" : "#ffffff"),
    },
    Switch: {
      railColorActive: accent,
    },
    Dropdown: {
      borderRadius: "12px",
      padding: "5px",
    },
  };
});

onMounted(async () => {
  themeStore.initTheme();
  await settingsStore.loadSettings();
  await libraryStore.loadFromBackend();
  libraryStore.applyTabKey(settingsStore.settings.defaultTab);

  window.addEventListener("focus", handleWindowFocus);
  document.addEventListener("visibilitychange", handleWindowFocus);

  if (isTauri()) {
    // Low-frequency process status check only when window is visible (0% CPU when hidden in tray)
    runningPollTimer = window.setInterval(() => {
      if (!document.hidden) {
        void libraryStore.refreshRunningStatus();
      }
    }, 8000);

    // Delayed silent update check (throttled to once per 24h)
    silentUpdateTimer = window.setTimeout(() => {
      void settingsStore.checkForUpdates(false);
    }, 4500);

    try {
      unlistenHotkey = await listen<{
        wasHidden?: boolean;
        openSearch?: boolean;
        fromHotkey?: boolean;
      }>("hotkey-quick-launch", event => {
        if (event.payload?.fromHotkey) {
          libraryStore.wasSummonedByHotkey = true;
        }
        libraryStore.isSettingsModalOpen = false;
        libraryStore.isCommandPaletteOpen = !!event.payload?.openSearch;
      });
    } catch (err) {
      console.warn("Failed to listen for hotkey-quick-launch:", err);
    }

    try {
      unlistenTrayUpdate = await listen("tray-check-updates", () => {
        libraryStore.isCommandPaletteOpen = false;
        libraryStore.openSettings("about");
        void settingsStore.checkForUpdates(true);
      });
    } catch (err) {
      console.warn("Failed to listen for tray-check-updates:", err);
    }
  }
});

onUnmounted(() => {
  window.removeEventListener("focus", handleWindowFocus);
  document.removeEventListener("visibilitychange", handleWindowFocus);
  if (runningPollTimer !== null) {
    clearInterval(runningPollTimer);
    runningPollTimer = null;
  }
  if (silentUpdateTimer !== null) {
    clearTimeout(silentUpdateTimer);
    silentUpdateTimer = null;
  }
  if (unlistenHotkey) {
    unlistenHotkey();
    unlistenHotkey = null;
  }
  if (unlistenTrayUpdate) {
    unlistenTrayUpdate();
    unlistenTrayUpdate = null;
  }
});
</script>
