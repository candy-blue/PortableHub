<template>
  <Transition name="palette" :css="settingsStore.settings.enableAnimations">
    <div
      v-if="libraryStore.isCommandPaletteOpen"
      class="fixed inset-0 z-50 flex items-start justify-center pt-[10vh] px-4 select-none"
      role="dialog"
      aria-modal="true"
      aria-label="PortableHub 快速启动"
    >
      <!-- Backdrop -->
      <div
        class="fixed inset-0 bg-[var(--bg-overlay)] backdrop-blur-xs"
        @click="close"
      ></div>

      <!-- Spotlight Modal (Reference Image 1) -->
      <div
        class="palette-panel relative w-full max-w-[660px] rounded-[var(--surface-radius-panel)] border border-[var(--border-strong)] bg-[var(--bg-surface)] glass-chrome shadow-[var(--shadow-lg)] overflow-hidden z-10 flex flex-col"
      >
      <!-- Subtle Top Accent Strip -->
      <div
        class="h-[2.5px] w-full shrink-0"
        style="background: linear-gradient(90deg, var(--accent) 0%, var(--accent-hover) 55%, var(--accent-soft) 100%);"
      ></div>

      <!-- Top Title Strip -->
      <div class="px-4 py-2.5 bg-[var(--bg-chrome)] border-b border-[var(--border-subtle)] flex items-center justify-between">
        <div class="flex items-center gap-2">
          <img :src="appLogo" alt="PortableHub" class="w-5 h-5 rounded object-contain" />
          <span class="text-[13.5px] font-semibold text-[var(--text-primary)]">PortableHub 快速启动</span>
        </div>
        <button
          type="button"
          @click="close"
          aria-label="关闭快速启动"
          class="w-7 h-7 rounded-lg flex items-center justify-center text-[var(--text-secondary)] hover:text-[var(--text-primary)] hover:bg-[var(--bg-pill)] transition-quick cursor-pointer"
        >
          <X class="w-4 h-4" aria-hidden="true" />
        </button>
      </div>

      <!-- Search Input Bar -->
      <div class="px-4 pt-3.5 pb-3">
        <div class="h-12 px-3.5 rounded-xl bg-[var(--bg-surface)] border-[1.5px] border-[var(--accent)] ring-3 ring-[var(--accent-soft)] flex items-center gap-3">
          <Search class="w-5 h-5 text-[var(--text-secondary)] shrink-0" aria-hidden="true" />
          <input
            ref="searchInputRef"
            v-model="query"
            type="text"
            spellcheck="false"
            placeholder="搜索应用、标签或拼音..."
            aria-label="快速搜索"
            class="w-full bg-transparent text-[16px] text-[var(--text-primary)] placeholder:text-[var(--text-tertiary)] outline-none focus-visible:outline-none"
            @keydown.down.prevent="navigate(1)"
            @keydown.up.prevent="navigate(-1)"
            @keydown.enter.prevent="handleEnter"
            @keydown.esc.prevent="close"
          />
          <button
            type="button"
            @click="close"
            class="inline-flex items-center gap-1.5 text-[12.5px] text-[var(--text-secondary)] hover:text-[var(--text-primary)] shrink-0 cursor-pointer"
          >
            <kbd class="px-1.5 py-0.5 rounded bg-[var(--bg-pill)] border border-[var(--border-subtle)] font-mono text-[11.5px]">Esc</kbd>
            <span>取消</span>
          </button>
        </div>
      </div>

      <!-- Pinned Icons Strip (Image 1) -->
      <div
        v-if="pinnedApps.length > 0"
        class="px-4 pb-3 border-b border-[var(--border-subtle)] flex items-center gap-2.5 overflow-x-auto app-scroll"
      >
        <span class="text-[13px] font-medium text-[var(--text-secondary)] shrink-0 pr-1">已固定</span>
        <span class="w-px h-5 bg-[var(--border-strong)] shrink-0" aria-hidden="true"></span>
        <button
          v-for="app in pinnedApps"
          :key="'pin-' + app.id"
          type="button"
          :title="app.name"
          @click="selectAndLaunch(app)"
          class="w-9 h-9 rounded-xl flex items-center justify-center hover:bg-[var(--bg-pill)] transition-quick cursor-pointer shrink-0 overflow-hidden"
        >
          <img
            v-if="hasRealIcon(app)"
            :src="getItemIconSrc(app)!"
            :alt="app.name"
            class="w-6.5 h-6.5 object-contain"
            @error="markIconBroken(app.iconPath)"
          />
          <span
            v-else
            class="w-6.5 h-6.5 rounded-lg flex items-center justify-center text-[12px] font-bold border"
            :style="getToneStyle(app.name)"
          >
            {{ app.name.slice(0, 1).toUpperCase() }}
          </span>
        </button>

        <div class="ml-auto flex items-center gap-2 shrink-0 pl-2 border-l border-[var(--border-subtle)]">
          <button
            type="button"
            @click="close"
            title="返回主应用中心"
            aria-label="返回主应用中心"
            class="w-8.5 h-8.5 rounded-lg flex items-center justify-center text-[var(--text-secondary)] hover:text-[var(--text-primary)] hover:bg-[var(--bg-pill)] transition-quick cursor-pointer"
          >
            <LayoutGrid class="w-4.5 h-4.5" aria-hidden="true" />
          </button>
        </div>
      </div>

      <!-- Results Header -->
      <div class="px-4 pt-3 pb-1.5 flex items-center gap-2.5 text-[13.5px]">
        <span class="font-semibold text-[var(--text-primary)]">应用</span>
        <span class="text-[var(--text-tertiary)] tabular-nums">{{ results.length }} 个匹配结果</span>
      </div>

      <!-- Results List -->
      <div
        ref="resultsListRef"
        class="app-scroll max-h-[340px] overflow-y-auto px-2.5 pb-2.5 space-y-0.5"
      >
        <div
          v-if="results.length === 0"
          class="py-12 text-center text-[14px] text-[var(--text-tertiary)]"
        >
          未找到相关软件
        </div>

        <div
          v-for="(item, index) in results"
          :key="item.id"
          :data-palette-index="index"
          @click="selectAndLaunch(item)"
          @mousemove="onItemMouseMove(index)"
          class="relative flex items-center justify-between gap-3 px-3 py-2.5 rounded-xl cursor-pointer transition-quick overflow-hidden"
          :class="selectedIndex === index
            ? 'bg-[var(--accent-soft)]'
            : 'hover:bg-[var(--bg-subtle)]'"
        >
          <span
            v-if="selectedIndex === index"
            class="absolute left-0 top-2 bottom-2 w-[3px] rounded-r-full bg-[var(--accent)]"
            aria-hidden="true"
          ></span>
          <div class="flex items-center gap-3.5 min-w-0 flex-1">
            <div
              class="w-9.5 h-9.5 rounded-xl flex items-center justify-center shrink-0 overflow-hidden"
              :class="hasRealIcon(item) ? 'bg-[var(--bg-icon-well)] p-1' : 'border font-bold text-[14px]'"
              :style="hasRealIcon(item) ? undefined : getToneStyle(item.name)"
            >
              <img
                v-if="hasRealIcon(item)"
                :src="getItemIconSrc(item)!"
                :alt="item.name"
                class="w-full h-full object-contain"
                @error="markIconBroken(item.iconPath)"
              />
              <span v-else>{{ item.name.slice(0, 1).toUpperCase() }}</span>
            </div>

            <div class="min-w-0 flex-1">
              <div class="flex items-center gap-1.5 min-w-0">
                <span class="text-[15px] font-semibold truncate text-[var(--text-primary)]">
                  {{ item.name }}
                </span>
                <span
                  v-if="item.isRunning"
                  class="w-2 h-2 rounded-full bg-[var(--status-running)] shrink-0"
                ></span>
              </div>
              <p class="text-[12.5px] truncate mt-0.5 text-[var(--text-secondary)] font-mono">
                {{ item.categoryName || "其他" }} · {{ item.exePath }}
              </p>
            </div>
          </div>

          <div class="flex items-center gap-2 shrink-0">
            <div
              v-if="selectedIndex === index"
              class="inline-flex items-center gap-1.5 text-[12.5px] text-[var(--text-primary)] font-medium"
            >
              <kbd class="px-1.5 py-0.5 rounded bg-[var(--bg-surface)] border border-[var(--border-subtle)] text-[11.5px] font-mono">Enter</kbd>
              <span>启动</span>
            </div>
            <ChevronRight class="w-4 h-4 text-[var(--text-tertiary)]" aria-hidden="true" />
          </div>
        </div>
      </div>

      <!-- Bottom Keyboard Hint Bar -->
      <div class="px-4 py-2.5 bg-[var(--bg-chrome)] border-t border-[var(--border-subtle)] flex items-center justify-between text-[12.5px] text-[var(--text-secondary)]">
        <div class="flex items-center gap-4">
          <span class="inline-flex items-center gap-1.5">
            <kbd class="px-1.5 py-0.5 rounded bg-[var(--bg-surface)] border border-[var(--border-subtle)] font-mono text-[11px]">↑</kbd>
            <kbd class="px-1.5 py-0.5 rounded bg-[var(--bg-surface)] border border-[var(--border-subtle)] font-mono text-[11px]">↓</kbd>
            <span>选择</span>
          </span>
          <span class="inline-flex items-center gap-1.5">
            <kbd class="px-1.5 py-0.5 rounded bg-[var(--bg-surface)] border border-[var(--border-subtle)] font-mono text-[11px]">Enter</kbd>
            <span>启动</span>
          </span>
          <span class="hidden sm:inline-flex items-center gap-1.5">
            <kbd class="px-1.5 py-0.5 rounded bg-[var(--bg-surface)] border border-[var(--border-subtle)] font-mono text-[11px]">Ctrl + Enter</kbd>
            <span>以管理员运行</span>
          </span>
        </div>

        <button
          type="button"
          @click="openSettings"
          class="inline-flex items-center gap-1.5 px-2 py-1 rounded-lg hover:bg-[var(--bg-pill)] text-[var(--text-secondary)] hover:text-[var(--text-primary)] transition-quick cursor-pointer"
        >
          <Settings class="w-3.5 h-3.5" aria-hidden="true" />
          <span>设置</span>
        </button>
      </div>
      </div>
    </div>
  </Transition>
</template>

<script setup lang="ts">
import { ref, computed, watch, nextTick, onMounted, onUnmounted } from "vue";
import { useMessage } from "naive-ui";
import { Search, X, ChevronRight, Settings, LayoutGrid } from "@lucide/vue";
import appLogo from "@/assets/app.png";
import { useLibraryStore } from "@/stores/library";
import { useSettingsStore } from "@/stores/settings";
import { getAvatarTone, resolveIconSrc } from "@/utils/icon";
import type { Software } from "@/types";
import PinyinMatch from "pinyin-match";

const libraryStore = useLibraryStore();
const settingsStore = useSettingsStore();
const message = useMessage();
const query = ref("");
const selectedIndex = ref(0);
const searchInputRef = ref<HTMLInputElement | null>(null);
const resultsListRef = ref<HTMLElement | null>(null);
const brokenIcons = ref<Set<string>>(new Set());
let ignoreMouseSelectUntil = 0;

function getItemIconSrc(item: Software): string | null {
  return resolveIconSrc(item.iconPath, item.iconCacheBust);
}

function hasRealIcon(item: Software): boolean {
  return !!getItemIconSrc(item) && !!item.iconPath && !brokenIcons.value.has(item.iconPath);
}

function getToneStyle(name: string) {
  const tone = getAvatarTone(name);
  return {
    backgroundColor: tone.bg,
    color: tone.fg,
    borderColor: tone.border,
  };
}

function markIconBroken(iconPath?: string | null) {
  if (!iconPath) return;
  const next = new Set(brokenIcons.value);
  next.add(iconPath);
  brokenIcons.value = next;
}

const pinnedApps = computed(() => {
  const favs = libraryStore.softwareList.filter(s => s.isFavorite);
  if (favs.length > 0) {
    return [...favs].sort((a, b) => b.launchCount - a.launchCount).slice(0, 7);
  }
  return [...libraryStore.softwareList]
    .sort((a, b) => b.launchCount - a.launchCount)
    .slice(0, 7);
});

const results = computed(() => {
  const q = query.value.trim().toLowerCase();
  const all = libraryStore.softwareList;
  if (!q) {
    return [...all].sort((a, b) => {
      if (a.isFavorite !== b.isFavorite) return a.isFavorite ? -1 : 1;
      return b.launchCount - a.launchCount;
    });
  }

  return all.filter(s => {
    const nameMatch = s.name.toLowerCase().includes(q) || PinyinMatch.match(s.name, q) !== false;
    const tagMatch = (s.tags || "").toLowerCase().includes(q);
    const descMatch = (s.description || "").toLowerCase().includes(q);
    const pathMatch = s.exePath.toLowerCase().includes(q);
    return nameMatch || tagMatch || descMatch || pathMatch;
  });
});

watch(
  () => libraryStore.isCommandPaletteOpen,
  open => {
    if (open) {
      query.value = "";
      selectedIndex.value = 0;
      nextTick(() => {
        if (resultsListRef.value) {
          resultsListRef.value.scrollTop = 0;
        }
        searchInputRef.value?.focus();
      });
    }
  }
);

watch(query, () => {
  selectedIndex.value = 0;
  nextTick(() => {
    if (resultsListRef.value) {
      resultsListRef.value.scrollTop = 0;
    }
  });
});

watch(selectedIndex, idx => {
  if (!libraryStore.isCommandPaletteOpen) return;
  nextTick(() => {
    const el = resultsListRef.value?.querySelector<HTMLElement>(`[data-palette-index="${idx}"]`);
    el?.scrollIntoView({ block: "nearest" });
  });
});

function onItemMouseMove(index: number) {
  if (Date.now() < ignoreMouseSelectUntil) return;
  if (selectedIndex.value !== index) {
    selectedIndex.value = index;
  }
}

function close() {
  libraryStore.isCommandPaletteOpen = false;
  libraryStore.wasSummonedByHotkey = false;
}

function openSettings() {
  close();
  libraryStore.openSettings();
}

function navigate(direction: number) {
  if (results.value.length === 0) return;
  ignoreMouseSelectUntil = Date.now() + 180;
  const count = results.value.length;
  selectedIndex.value = (selectedIndex.value + direction + count) % count;
}

function handleEnter(e: KeyboardEvent) {
  if (results.value.length === 0) return;
  const target = results.value[selectedIndex.value];
  if (target) {
    void selectAndLaunch(target, e.ctrlKey);
  }
}

async function selectAndLaunch(software: Software, asAdmin = false) {
  libraryStore.isCommandPaletteOpen = false;
  const res = await libraryStore.launchSoftware(software.id, asAdmin, true);
  if (!res.success && res.message) {
    message.error(res.message);
  }
}

function handleGlobalKeydown(e: KeyboardEvent) {
  if (document.body.dataset.recordingHotkey === "true") {
    return;
  }
  if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "k") {
    e.preventDefault();
    libraryStore.wasSummonedByHotkey = false;
    libraryStore.isSettingsModalOpen = false;
    libraryStore.isCommandPaletteOpen = !libraryStore.isCommandPaletteOpen;
  }
}

onMounted(() => {
  window.addEventListener("keydown", handleGlobalKeydown);
});

onUnmounted(() => {
  window.removeEventListener("keydown", handleGlobalKeydown);
});
</script>
