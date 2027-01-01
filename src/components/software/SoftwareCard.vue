<template>
  <article
    tabindex="0"
    role="button"
    :data-reorder-id="software.id"
    :aria-label="`${software.name}（${isDoubleClickMode ? '双击启动' : '单击启动'}）`"
    class="group relative flex items-center gap-3 px-3.5 rounded-[var(--surface-radius-card)] glass-surface border border-[var(--border-subtle)] bg-[var(--bg-surface)] shadow-[var(--shadow-card)] hover:border-[var(--border-strong)] hover:bg-[var(--bg-surface-hover)] hover:shadow-[var(--shadow-md)] hover:-translate-y-[1.5px] transition-smooth cursor-pointer select-none overflow-hidden active:scale-[0.985] focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-[var(--accent)]"
    :class="[
      cardPaddingClass,
      isDragging ? 'opacity-40 scale-[0.97]' : '',
      dragOver ? 'ring-2 ring-[var(--accent)] ring-offset-2 ring-offset-[var(--bg-canvas)]' : '',
      { 'opacity-75': software.isMissing && !isDragging },
    ]"
    @click="handlePrimaryClick"
    @dblclick="handleDoubleClick"
    @keydown.enter.prevent="handleLaunch(!!$event.ctrlKey)"
    @keydown.f2.prevent="libraryStore.openEditModal(software)"
    @contextmenu.prevent="handleContextMenu"
    @pointerdown="emit('item-pointerdown', $event, software.id)"
  >
    <!-- Left: Dynamic Sized App Icon with Running Corner Badge -->
    <div class="relative shrink-0">
      <div
        class="rounded-[var(--surface-radius-well)] flex items-center justify-center overflow-hidden"
        :class="hasRealIcon ? 'p-1.5 border border-[var(--border-subtle)] shadow-[inset_0_1px_0_rgba(255,255,255,0.45)] dark:shadow-[inset_0_1px_0_rgba(255,255,255,0.06)]' : 'border font-bold'"
        :style="iconBoxStyle"
      >
        <img
          v-if="hasRealIcon"
          :src="iconSrc!"
          :alt="software.name"
          class="w-full h-full object-contain"
          draggable="false"
          @error="iconFailed = true"
        />
        <span v-else>{{ software.name.slice(0, 1).toUpperCase() }}</span>
      </div>
      <span
        v-if="software.isRunning"
        class="absolute -bottom-0.5 -right-0.5 w-3 h-3 rounded-full bg-[var(--status-running)] ring-2 ring-[var(--bg-surface)] pointer-events-none"
        title="正在运行"
      ></span>
    </div>

    <!-- Right: Full-Width Title + Cross-Fading Bottom Meta/Actions Row -->
    <div class="min-w-0 flex-1 flex flex-col justify-center gap-1">
      <h3
        class="text-[14.5px] font-semibold leading-snug text-[var(--text-primary)] truncate"
        :title="software.name"
      >
        {{ software.name }}
      </h3>

      <div class="relative h-6 flex items-center min-w-0">
        <!-- Default Rest Layer: Category / Missing / Admin + Subtle Favorite Star -->
        <div
          class="flex items-center justify-between gap-2 w-full min-w-0 transition-all duration-150 ease-[var(--ease-smooth)]"
          :class="isDropdownOpen
            ? 'opacity-0 -translate-y-1 pointer-events-none'
            : 'group-hover:opacity-0 group-hover:-translate-y-1 group-hover:pointer-events-none group-focus-within:opacity-0 group-focus-within:-translate-y-1 group-focus-within:pointer-events-none'"
        >
          <div class="flex items-center gap-1.5 min-w-0">
            <span
              v-if="software.isMissing"
              class="inline-flex items-center gap-1 text-[12.5px] font-medium text-[var(--status-missing)] truncate"
            >
              <AlertCircle class="w-3.5 h-3.5 shrink-0" aria-hidden="true" />
              路径缺失
            </span>
            <span
              v-else-if="settingsStore.settings.showCategory"
              class="text-[12.5px] text-[var(--text-secondary)] truncate"
            >
              {{ software.categoryName || "其他" }}
            </span>
            <Shield
              v-if="software.runAsAdmin"
              class="w-3 h-3 text-[var(--accent)] opacity-85 shrink-0"
              title="以管理员身份运行"
            />
          </div>
          <Star
            v-if="software.isFavorite"
            class="w-3.5 h-3.5 text-[var(--accent)] fill-[var(--accent)] shrink-0"
            aria-hidden="true"
          />
        </div>

        <!-- Hover / Focus Action Layer (zero overlap with title row) -->
        <div
          data-no-drag
          class="absolute inset-0 flex items-center gap-1.5 transition-all duration-150 ease-[var(--ease-smooth)]"
          :class="isDropdownOpen
            ? 'opacity-100 translate-y-0 pointer-events-auto'
            : 'opacity-0 translate-y-1 pointer-events-none group-hover:opacity-100 group-hover:translate-y-0 group-hover:pointer-events-auto group-focus-within:opacity-100 group-focus-within:translate-y-0 group-focus-within:pointer-events-auto'"
        >
          <button
            data-no-drag
            type="button"
            class="h-6 px-2.5 rounded-md bg-[var(--accent)] hover:bg-[var(--accent-hover)] text-white text-[12px] font-medium inline-flex items-center gap-1 shadow-[0_1px_4px_-1px_var(--accent-glow)] transition-quick cursor-pointer shrink-0"
            title="立即启动"
            :aria-label="`立即启动 ${software.name}`"
            @click.stop="handleLaunch(!!$event.ctrlKey)"
          >
            <Play class="w-3 h-3 fill-current" aria-hidden="true" />
            <span>启动</span>
          </button>

          <button
            data-no-drag
            type="button"
            class="h-6 w-6 rounded-md bg-[var(--bg-pill)] hover:bg-[var(--bg-pill-hover)] border border-[var(--border-subtle)] flex items-center justify-center transition-quick cursor-pointer shrink-0"
            :title="software.isFavorite ? '取消收藏' : '添加收藏'"
            :aria-label="software.isFavorite ? `取消收藏 ${software.name}` : `收藏 ${software.name}`"
            @click.stop="libraryStore.toggleFavorite(software.id)"
          >
            <Star
              class="w-3.5 h-3.5 transition-quick"
              :class="software.isFavorite
                ? 'text-[var(--accent)] fill-[var(--accent)]'
                : 'text-[var(--text-secondary)] hover:text-[var(--accent)]'"
              aria-hidden="true"
            />
          </button>

          <NDropdown
            trigger="click"
            :options="dropdownOptions"
            @select="handleMenuSelect"
            @update:show="(show) => (isDropdownOpen = show)"
          >
            <button
              data-no-drag
              type="button"
              class="h-6 w-6 rounded-md bg-[var(--bg-pill)] hover:bg-[var(--bg-pill-hover)] border border-[var(--border-subtle)] flex items-center justify-center text-[var(--text-secondary)] hover:text-[var(--text-primary)] transition-quick cursor-pointer shrink-0"
              title="更多操作"
              :aria-label="`${software.name} 更多操作`"
              @click.stop
            >
              <MoreHorizontal class="w-3.5 h-3.5" aria-hidden="true" />
            </button>
          </NDropdown>
        </div>
      </div>
    </div>

    <!-- Right-click Context Menu -->
    <NDropdown
      placement="bottom-start"
      trigger="manual"
      :x="contextX"
      :y="contextY"
      :options="dropdownOptions"
      :show="showContextMenu"
      :on-clickoutside="() => (showContextMenu = false)"
      @select="handleMenuSelect"
    />
  </article>
</template>

<script setup lang="ts">
import { ref, computed, watch, h, nextTick } from "vue";
import type { Software } from "@/types";
import { NDropdown, useDialog, useMessage, type DropdownOption } from "naive-ui";
import {
  Star,
  MoreHorizontal,
  Play,
  AlertCircle,
  Shield,
  FolderOpen,
  Copy,
  Edit3,
  Trash2,
  RefreshCw,
  FileSearch,
} from "@lucide/vue";
import { useLibraryStore } from "@/stores/library";
import { useSettingsStore } from "@/stores/settings";
import { getAvatarTone, resolveIconSrc } from "@/utils/icon";

const props = defineProps<{
  software: Software;
  isDragging?: boolean;
  dragOver?: boolean;
}>();

const emit = defineEmits<{
  (e: "item-pointerdown", event: PointerEvent, id: number): void;
}>();

const libraryStore = useLibraryStore();
const settingsStore = useSettingsStore();
const dialog = useDialog();
const message = useMessage();

const iconFailed = ref(false);
const isDropdownOpen = ref(false);
const isDoubleClickMode = computed(
  () => settingsStore.settings.launchClickMode === "DoubleClick"
);
const iconSrc = computed(() =>
  resolveIconSrc(props.software.iconPath, props.software.iconCacheBust)
);
const hasRealIcon = computed(() => !!iconSrc.value && !iconFailed.value);
const avatarTone = computed(() => getAvatarTone(props.software.name));

const iconBoxStyle = computed(() => {
  const size = settingsStore.settings.iconSize || 40;
  const px = `${size}px`;
  if (hasRealIcon.value) {
    return {
      width: px,
      height: px,
      backgroundImage: "var(--icon-well-bg)",
    };
  }
  return {
    width: px,
    height: px,
    fontSize: `${Math.round(size * 0.42)}px`,
    backgroundColor: avatarTone.value.bg,
    color: avatarTone.value.fg,
    borderColor: avatarTone.value.border,
  };
});

const cardPaddingClass = computed(() => {
  if (libraryStore.cardSize === "Small") return "min-h-[72px] py-2";
  if (libraryStore.cardSize === "Large") return "min-h-[92px] py-3.5";
  return "min-h-[82px] py-2.5";
});

watch(
  () => [props.software.iconPath, props.software.iconCacheBust],
  () => {
    iconFailed.value = false;
  }
);

const showContextMenu = ref(false);
const contextX = ref(0);
const contextY = ref(0);

const dropdownOptions = computed<DropdownOption[]>(() => {
  const opts: DropdownOption[] = [
    {
      label: "启动应用",
      key: "launch",
      icon: () => h(Play, { class: "w-4 h-4 text-indigo-500" }),
    },
    {
      label: "以管理员身份运行",
      key: "launch-admin",
      icon: () => h(Shield, { class: "w-4 h-4 text-amber-500" }),
    },
    {
      type: "divider",
      key: "d1",
    },
  ];

  if (props.software.isMissing) {
    opts.push({
      label: "重新定位可执行文件...",
      key: "relocate",
      icon: () => h(FileSearch, { class: "w-4 h-4 text-amber-500" }),
    });
  }

  opts.push(
    {
      label: "打开所在目录",
      key: "open-folder",
      icon: () => h(FolderOpen, { class: "w-4 h-4" }),
    },
    {
      label: "复制程序路径",
      key: "copy-path",
      icon: () => h(Copy, { class: "w-4 h-4" }),
    },
    {
      label: "重新提取高清图标",
      key: "reextract-icon",
      disabled: props.software.isMissing,
      icon: () => h(RefreshCw, { class: "w-4 h-4" }),
    },
    {
      type: "divider",
      key: "d2",
    },
    {
      label: "编辑应用信息 (F2)",
      key: "edit",
      icon: () => h(Edit3, { class: "w-4 h-4" }),
    },
    {
      label: "从库中移除",
      key: "delete",
      icon: () => h(Trash2, { class: "w-4 h-4 text-rose-500" }),
    }
  );
  return opts;
});

function handlePrimaryClick(e: MouseEvent) {
  if (!isDoubleClickMode.value) {
    void handleLaunch(!!e.ctrlKey);
  }
}

function handleDoubleClick(e: MouseEvent) {
  if (isDoubleClickMode.value) {
    void handleLaunch(!!e.ctrlKey);
  }
}

async function handleLaunch(forceAdmin: boolean) {
  showContextMenu.value = false;
  const res = await libraryStore.launchSoftware(props.software.id, forceAdmin);
  if (!res.success && res.message) {
    message.error(res.message);
  }
}

function handleContextMenu(e: MouseEvent) {
  showContextMenu.value = false;
  nextTick(() => {
    contextX.value = e.clientX;
    contextY.value = e.clientY;
    showContextMenu.value = true;
  });
}

async function handleMenuSelect(key: string | number) {
  showContextMenu.value = false;
  switch (key) {
    case "launch":
      void handleLaunch(false);
      break;
    case "launch-admin":
      void handleLaunch(true);
      break;
    case "relocate": {
      const ok = await libraryStore.relocateSoftwareExe(props.software);
      if (ok) {
        message.success(`已重新绑定 "${props.software.name}" 的路径`);
      }
      break;
    }
    case "open-folder":
      void libraryStore.openFolder(props.software.exePath);
      break;
    case "copy-path":
      void navigator.clipboard.writeText(props.software.exePath);
      message.success("程序路径已复制到剪贴板");
      break;
    case "reextract-icon": {
      const ok = await libraryStore.reextractIcon(props.software.id);
      if (ok) {
        message.success("已刷新高清图标");
      } else {
        message.warning("未能从目标程序提取到图标");
      }
      break;
    }
    case "edit":
      libraryStore.openEditModal(props.software);
      break;
    case "delete":
      dialog.warning({
        title: "从库中移除",
        content: `确定要从软件库中移除应用 "${props.software.name}" 吗？（不会删除硬盘上的原始文件）`,
        positiveText: "确认移除",
        negativeText: "取消",
        onPositiveClick: () => {
          void libraryStore.deleteSoftware(props.software.id);
          message.info(`已移除 "${props.software.name}"`);
        },
      });
      break;
  }
}
</script>
