<template>
  <div class="h-full">
    <!-- Empty State -->
    <div v-if="softwareList.length === 0" class="py-16 flex items-center justify-center">
      <div class="w-full max-w-md px-8 py-10 rounded-2xl bg-[var(--bg-surface)] border border-[var(--border-subtle)] shadow-[var(--shadow-card)] flex flex-col items-center text-center gap-4">
        <div class="w-16 h-16 rounded-2xl bg-[var(--accent-soft)] text-[var(--accent)] flex items-center justify-center">
          <Inbox class="w-7 h-7" aria-hidden="true" />
        </div>
        <div class="space-y-1.5">
          <p class="text-[17px] font-semibold text-[var(--text-primary)]">
            {{ libraryStore.searchQuery ? "未找到匹配软件" : "还没有添加便携软件" }}
          </p>
          <p class="text-[14px] text-[var(--text-secondary)] leading-relaxed">
            {{ libraryStore.searchQuery
              ? "尝试更换关键词、标签或拼音首字母"
              : "可将 .exe / .lnk / .bat / .cmd 或软件目录直接拖入窗口" }}
          </p>
        </div>
        <div class="flex items-center gap-3 pt-1">
          <NButton
            v-if="libraryStore.searchQuery"
            type="primary"
            @click="libraryStore.searchQuery = ''"
          >
            清空筛选
          </NButton>
          <template v-else>
            <NButton type="primary" @click="libraryStore.openAddModal">
              <template #icon>
                <Plus class="w-4 h-4" aria-hidden="true" />
              </template>
              <span>手动添加</span>
            </NButton>
            <NButton secondary @click="libraryStore.isScannerModalOpen = true">
              <template #icon>
                <FolderSearch class="w-4 h-4" aria-hidden="true" />
              </template>
              <span>扫描目录</span>
            </NButton>
          </template>
        </div>
      </div>
    </div>

    <!-- Elevated Grouped List Surface -->
    <div
      v-else
      class="rounded-2xl bg-[var(--bg-surface)] border border-[var(--border-subtle)] shadow-[var(--shadow-card)] divide-y divide-[var(--border-subtle)] overflow-hidden"
    >
      <div
        v-for="(item, index) in softwareList"
        :key="item.id"
        tabindex="0"
        role="button"
        :draggable="libraryStore.canCustomDragSort"
        :aria-label="`${item.name}（${isDoubleClickMode ? '双击启动' : '单击启动'}）`"
        class="group flex items-center justify-between gap-4 px-5 py-3.5 transition-quick cursor-pointer select-none focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-[var(--accent)]"
        :class="[
          index < 24 ? 'stagger-item' : 'deferred-list-item',
          selectedId === item.id ? 'bg-[var(--accent-soft)]' : 'hover:bg-[var(--bg-subtle)]',
          dragOverId === item.id && draggingId !== item.id ? 'ring-2 ring-inset ring-[var(--accent)]' : '',
          { 'opacity-75': item.isMissing },
        ]"
        :style="index < 24 ? { '--stagger-index': index } : undefined"
        @click="handleRowPrimaryClick($event, item.id)"
        @dblclick="handleRowDoubleClick($event, item.id)"
        @keydown.enter.prevent="handleLaunch(item.id, !!$event.ctrlKey)"
        @keydown.f2.prevent="libraryStore.openEditModal(item)"
        @contextmenu.prevent="handleContextMenu($event, item)"
        @dragstart="handleDragStart($event, item.id)"
        @dragover.prevent="dragOverId = item.id"
        @dragleave="dragOverId === item.id && (dragOverId = null)"
        @drop.prevent="handleDropItem(item.id)"
        @dragend="clearDrag"
      >
        <!-- Left: Optional Grip + Icon + Title + Category + Path/Desc -->
        <div class="flex items-center gap-3.5 min-w-0 flex-1">
          <GripVertical
            v-if="libraryStore.canCustomDragSort"
            class="w-4 h-4 text-[var(--text-tertiary)] opacity-40 group-hover:opacity-90 cursor-grab shrink-0 -ml-1.5"
            aria-hidden="true"
          />

          <div
            class="rounded-xl flex items-center justify-center shrink-0 overflow-hidden"
            :class="hasRealIcon(item) ? 'bg-[var(--bg-icon-well)] p-1.5 border border-[var(--border-subtle)]/60' : 'border font-bold text-[15px]'"
            :style="getRowIconBoxStyle(item)"
          >
            <img
              v-if="hasRealIcon(item)"
              :src="getItemIconSrc(item)!"
              :alt="item.name"
              class="w-full h-full object-contain"
              draggable="false"
              @error="markIconBroken(item.iconPath)"
            />
            <span v-else>{{ item.name.slice(0, 1).toUpperCase() }}</span>
          </div>

          <div class="min-w-0 flex-1 space-y-0.5">
            <div class="flex items-center gap-2 min-w-0">
              <span class="text-[15px] font-semibold text-[var(--text-primary)] group-hover:text-[var(--accent-strong)] truncate transition-quick">
                {{ item.name }}
              </span>
              <span
                v-if="item.isRunning"
                class="inline-flex items-center gap-1.5 px-2 py-0.5 rounded-full text-[11.5px] font-medium bg-[var(--status-running-bg)] text-[var(--status-running)] shrink-0"
              >
                <span class="w-1.5 h-1.5 rounded-full bg-[var(--status-running)]" aria-hidden="true"></span>
                运行中
              </span>
              <Shield
                v-if="item.runAsAdmin"
                class="w-3.5 h-3.5 text-[var(--accent)] opacity-85 shrink-0"
                title="以管理员身份运行"
              />
              <span
                v-if="item.isMissing"
                class="inline-flex items-center gap-1 px-2 py-0.5 rounded-full text-[11.5px] font-medium bg-[var(--status-missing-bg)] text-[var(--status-missing)] shrink-0"
              >
                <AlertCircle class="w-3 h-3" aria-hidden="true" />
                路径缺失
              </span>
            </div>

            <div class="flex items-center gap-2.5 min-w-0 text-[13px] text-[var(--text-secondary)]">
              <span
                v-if="settingsStore.settings.showCategory"
                class="px-2 py-0.5 rounded-md bg-[var(--bg-pill)] text-[var(--text-secondary)] text-[12px] shrink-0"
              >
                {{ item.categoryName || "其他" }}
              </span>
              <span class="truncate font-mono text-[12.5px] text-[var(--text-tertiary)]" :title="item.exePath">
                {{ item.description || item.exePath }}
              </span>
            </div>
          </div>
        </div>

        <!-- Right: Launch Count + Actions + Star -->
        <div class="flex items-center gap-2 shrink-0">
          <span
            v-if="item.launchCount > 0"
            class="hidden sm:inline text-[13px] text-[var(--text-tertiary)] tabular-nums pr-1"
          >
            {{ item.launchCount }} 次
          </span>

          <div class="flex items-center gap-1 opacity-0 group-hover:opacity-100 group-focus-within:opacity-100 transition-opacity">
            <button
              type="button"
              @click.stop="libraryStore.openFolder(item.exePath)"
              class="w-8 h-8 rounded-lg flex items-center justify-center text-[var(--text-tertiary)] hover:text-[var(--text-primary)] hover:bg-[var(--bg-subtle-hover)] transition-quick cursor-pointer"
              title="打开目录"
              :aria-label="`打开 ${item.name} 所在目录`"
            >
              <FolderOpen class="w-4 h-4" aria-hidden="true" />
            </button>
            <button
              type="button"
              @click.stop="libraryStore.openEditModal(item)"
              class="w-8 h-8 rounded-lg flex items-center justify-center text-[var(--text-tertiary)] hover:text-[var(--text-primary)] hover:bg-[var(--bg-subtle-hover)] transition-quick cursor-pointer"
              title="编辑应用"
              :aria-label="`编辑 ${item.name}`"
            >
              <Edit3 class="w-4 h-4" aria-hidden="true" />
            </button>
            <button
              type="button"
              @click.stop="handleLaunch(item.id, !!$event.ctrlKey)"
              class="w-8 h-8 rounded-lg flex items-center justify-center text-[var(--accent)] hover:bg-[var(--accent-soft)] transition-quick cursor-pointer"
              title="立即启动"
              :aria-label="`启动 ${item.name}`"
            >
              <Play class="w-4 h-4 fill-current" aria-hidden="true" />
            </button>
          </div>

          <button
            type="button"
            @click.stop="libraryStore.toggleFavorite(item.id)"
            class="w-8 h-8 rounded-lg flex items-center justify-center hover:bg-[var(--bg-subtle-hover)] transition-quick cursor-pointer"
            :title="item.isFavorite ? '取消收藏' : '添加收藏'"
            :aria-label="item.isFavorite ? `取消收藏 ${item.name}` : `收藏 ${item.name}`"
          >
            <Star
              class="w-4.5 h-4.5"
              :class="item.isFavorite
                ? 'text-[var(--accent)] fill-[var(--accent)]'
                : 'text-[var(--text-tertiary)] group-hover:text-[var(--text-secondary)]'"
              aria-hidden="true"
            />
          </button>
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
  </div>
</template>

<script setup lang="ts">
import { ref, computed, h, nextTick } from "vue";
import type { Software } from "@/types";
import {
  NButton,
  NDropdown,
  useDialog,
  useMessage,
  type DropdownOption,
} from "naive-ui";
import {
  Star,
  Play,
  FolderOpen,
  Plus,
  FolderSearch,
  Edit3,
  Shield,
  Copy,
  Trash2,
  AlertCircle,
  Inbox,
  RefreshCw,
  FileSearch,
  GripVertical,
} from "@lucide/vue";
import { useLibraryStore } from "@/stores/library";
import { useSettingsStore } from "@/stores/settings";
import { getAvatarTone, resolveIconSrc } from "@/utils/icon";

defineProps<{
  softwareList: Software[];
  selectedId?: number | null;
}>();

const emit = defineEmits<{
  (e: "select", id: number): void;
}>();

const libraryStore = useLibraryStore();
const settingsStore = useSettingsStore();
const dialog = useDialog();
const message = useMessage();

const brokenIcons = ref<Set<string>>(new Set());
const draggingId = ref<number | null>(null);
const dragOverId = ref<number | null>(null);

const isDoubleClickMode = computed(
  () => settingsStore.settings.launchClickMode === "DoubleClick"
);

function getItemIconSrc(item: Software): string | null {
  return resolveIconSrc(item.iconPath, item.iconCacheBust);
}

function hasRealIcon(item: Software): boolean {
  return !!getItemIconSrc(item) && !!item.iconPath && !brokenIcons.value.has(item.iconPath);
}

function getRowIconBoxStyle(item: Software) {
  const size = settingsStore.settings.iconSize || 40;
  const px = `${size}px`;
  if (hasRealIcon(item)) {
    return { width: px, height: px };
  }
  const tone = getAvatarTone(item.name);
  return {
    width: px,
    height: px,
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

function handleRowPrimaryClick(e: MouseEvent, id: number) {
  emit("select", id);
  if (!isDoubleClickMode.value) {
    void handleLaunch(id, !!e.ctrlKey);
  }
}

function handleRowDoubleClick(e: MouseEvent, id: number) {
  emit("select", id);
  if (isDoubleClickMode.value) {
    void handleLaunch(id, !!e.ctrlKey);
  }
}

async function handleLaunch(id: number, forceAdmin = false) {
  const res = await libraryStore.launchSoftware(id, forceAdmin);
  if (!res.success && res.message) {
    message.error(res.message);
  }
}

function handleDragStart(e: DragEvent, id: number) {
  if (!libraryStore.canCustomDragSort) return;
  draggingId.value = id;
  emit("select", id);
  if (e.dataTransfer) {
    e.dataTransfer.effectAllowed = "move";
    e.dataTransfer.setData("text/plain", String(id));
  }
}

function handleDropItem(targetId: number) {
  const fromId = draggingId.value;
  clearDrag();
  if (fromId !== null && fromId !== targetId) {
    void libraryStore.reorderSoftware(fromId, targetId);
  }
}

function clearDrag() {
  draggingId.value = null;
  dragOverId.value = null;
}

const activeSoftware = ref<Software | null>(null);
const showContextMenu = ref(false);
const contextX = ref(0);
const contextY = ref(0);

const dropdownOptions = computed<DropdownOption[]>(() => {
  const target = activeSoftware.value;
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
  if (target?.isMissing) {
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
      disabled: !!target?.isMissing,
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

function handleContextMenu(e: MouseEvent, item: Software) {
  emit("select", item.id);
  activeSoftware.value = item;
  showContextMenu.value = false;
  nextTick(() => {
    contextX.value = e.clientX;
    contextY.value = e.clientY;
    showContextMenu.value = true;
  });
}

async function handleMenuSelect(key: string | number) {
  showContextMenu.value = false;
  if (!activeSoftware.value) return;

  const item = activeSoftware.value;
  switch (key) {
    case "launch":
      void handleLaunch(item.id, false);
      break;
    case "launch-admin":
      void handleLaunch(item.id, true);
      break;
    case "relocate": {
      const ok = await libraryStore.relocateSoftwareExe(item);
      if (ok) {
        message.success(`已重新绑定 "${item.name}" 的路径`);
      }
      break;
    }
    case "open-folder":
      void libraryStore.openFolder(item.exePath);
      break;
    case "copy-path":
      void navigator.clipboard.writeText(item.exePath);
      message.success("程序路径已复制到剪贴板");
      break;
    case "reextract-icon": {
      const ok = await libraryStore.reextractIcon(item.id);
      if (ok) {
        brokenIcons.value.delete(item.iconPath || "");
        message.success("已刷新高清图标");
      } else {
        message.warning("未能从目标程序提取到图标");
      }
      break;
    }
    case "edit":
      libraryStore.openEditModal(item);
      break;
    case "delete":
      dialog.warning({
        title: "从库中移除",
        content: `确定要从软件库中移除应用 "${item.name}" 吗？（不会删除硬盘上的原始文件）`,
        positiveText: "确认移除",
        negativeText: "取消",
        onPositiveClick: () => {
          void libraryStore.deleteSoftware(item.id);
          message.info(`已移除 "${item.name}"`);
        },
      });
      break;
  }
}
</script>
