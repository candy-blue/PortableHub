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
  const accent = settingsStore.settings.accentColor || "#6864f5";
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
      bodyColor: isDark ? "#1c1e29" : "#f6f7fb",
      cardColor: isDark ? "#252836" : "#ffffff",
      modalColor: isDark ? "#252836" : "#ffffff",
      popoverColor: isDark ? "#2b2f40" : "#ffffff",
      inputColor: isDark ? "#171923" : "#ffffff",
      borderColor: isDark ? "rgba(255, 255, 255, 0.1)" : "rgba(15, 23, 42, 0.1)",
      dividerColor: isDark ? "rgba(255, 255, 255, 0.08)" : "rgba(15, 23, 42, 0.08)",
      textColorBase: isDark ? "#f3f4f6" : "#18181b",
      textColor1: isDark ? "#f3f4f6" : "#18181b",
      textColor2: isDark ? "#a1a8bc" : "#5c6070",
      textColor3: isDark ? "#767d93" : "#84889a",
      fontSize: "14px",
      fontSizeMedium: "14px",
      fontSizeSmall: "13.5px",
      borderRadius: "10px",
      borderRadiusSmall: "8px",
      fontFamily:
        '"Segoe UI Variable Text", "Segoe UI", "Microsoft YaHei UI", "Microsoft YaHei", system-ui, -apple-system, sans-serif',
    },
    Card: {
      borderRadius: "14px",
      paddingMedium: "22px",
      titleFontSizeMedium: "17px",
      color: isDark ? "#252836" : "#ffffff",
      colorModal: isDark ? "#252836" : "#ffffff",
      colorPopover: isDark ? "#2b2f40" : "#ffffff",
    },
    Button: {
      borderRadiusMedium: "9px",
      borderRadiusSmall: "8px",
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
      borderRadius: "9px",
    },
    Select: {
      peers: {
        InternalSelection: {
          borderRadius: "10px",
          color: isDark ? "#252836" : "#ffffff",
          colorActive: isDark ? "#2b2f40" : "#ffffff",
          textColor: isDark ? "#f3f4f6" : "#18181b",
          placeholderColor: isDark ? "#767d93" : "#84889a",
          arrowColor: isDark ? "#a1a8bc" : "#5c6070",
          border: isDark
            ? "1px solid rgba(255, 255, 255, 0.12)"
            : "1px solid rgba(15, 23, 42, 0.11)",
          borderHover: `1px solid ${accent}`,
          borderActive: `1px solid ${accent}`,
          borderFocus: `1px solid ${accent}`,
        },
        InternalSelectMenu: {
          borderRadius: "12px",
          color: isDark ? "#2b2f40" : "#ffffff",
        },
      },
    },
    Modal: {
      borderRadius: "16px",
      color: isDark ? "#252836" : "#ffffff",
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
      unlistenHotkey = await listen<{ wasHidden?: boolean }>("hotkey-quick-launch", event => {
        libraryStore.wasSummonedByHotkey = !!event.payload?.wasHidden || true;
        libraryStore.isSettingsModalOpen = false;
        libraryStore.isCommandPaletteOpen = true;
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
