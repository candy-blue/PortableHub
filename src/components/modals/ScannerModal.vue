<template>
  <NModal
    v-model:show="libraryStore.isScannerModalOpen"
    preset="card"
    title="智能扫描目录导入"
    style="width: 640px; max-width: 95vw; background-color: var(--bg-surface); box-shadow: var(--shadow-lg);"
    :bordered="true"
    size="medium"
    :on-after-leave="handleAfterLeave"
  >
    <div class="space-y-4 text-[14px]">
      <!-- Scan Folder Selection Card -->
      <div class="p-4 rounded-2xl border border-[var(--border-subtle)] bg-[var(--bg-ribbon)] space-y-3">
        <label class="block text-[13.5px] font-medium text-[var(--text-primary)]">
          选择要扫描的便携软件根目录
        </label>

        <div class="flex items-center gap-2">
          <NInput
            v-model:value="scanPath"
            placeholder="例如：D:\PortableApps 或 U 盘根目录 E:\Tools"
            clearable
            @keydown.enter="startScan"
          />
          <NButton secondary @click="handlePickFolder">
            <template #icon>
              <FolderOpen class="w-4 h-4" aria-hidden="true" />
            </template>
            浏览...
          </NButton>
          <NButton
            type="primary"
            :loading="isScanning"
            :disabled="!scanPath.trim()"
            @click="startScan"
          >
            <template #icon>
              <RefreshCw class="w-3.5 h-3.5" :class="{ 'animate-spin': isScanning }" aria-hidden="true" />
            </template>
            <span>开始扫描</span>
          </NButton>
        </div>

        <div class="flex items-center justify-between pt-1 flex-wrap gap-2">
          <div class="flex items-center gap-2.5">
            <span class="text-[13px] text-[var(--text-secondary)]">默认归入分类：</span>
            <NSelect
              :value="defaultCatId"
              :options="categoryOptions"
              size="small"
              style="width: 150px"
              @update:value="handleDefaultCategoryChange"
            />
          </div>

          <div v-if="candidates.length > 0" class="flex items-center gap-3 text-[13px]">
            <NButton text type="primary" size="small" @click="selectAll(true)">全选</NButton>
            <NButton text size="small" @click="selectAll(false)">取消全选</NButton>
          </div>
        </div>
      </div>

      <!-- Candidate Results -->
      <div v-if="hasScanned" class="space-y-2.5">
        <div class="flex items-center justify-between">
          <span class="text-[13.5px] font-semibold text-[var(--text-primary)]">
            发现便携应用候选（已选 {{ selectedCount }} / {{ candidates.length }}）
          </span>
          <span v-if="alreadyExistsCount > 0" class="text-[12.5px] text-[var(--text-tertiary)]">
            已自动跳过 {{ alreadyExistsCount }} 个库内已有程序
          </span>
        </div>

        <NEmpty
          v-if="candidates.length === 0 && !isScanning"
          description="未在该目录中发现新的便携可执行程序"
          class="py-8 rounded-2xl border border-[var(--border-subtle)] bg-[var(--bg-ribbon)]"
        />

        <div
          v-else
          class="app-scroll max-h-[300px] overflow-y-auto pr-1 space-y-2"
        >
          <div
            v-for="item in candidates"
            :key="item.exePath"
            class="flex items-center justify-between gap-3 p-3 rounded-xl border transition-quick cursor-pointer"
            :class="item.selected
              ? 'border-[var(--accent)]/60 bg-[var(--bg-surface)] shadow-[var(--shadow-sm)]'
              : 'border-[var(--border-subtle)] bg-[var(--bg-ribbon)] opacity-75 hover:opacity-100'"
            @click="item.selected = !item.selected"
          >
            <div class="flex items-center gap-3 min-w-0 flex-1">
              <NCheckbox
                v-model:checked="item.selected"
                @click.stop
              />

              <!-- Extracted App Icon Preview -->
              <div
                class="w-9 h-9 rounded-lg flex items-center justify-center shrink-0 overflow-hidden"
                :class="hasCandidateIcon(item) ? 'bg-[var(--bg-icon-well)] p-1 border border-[var(--border-subtle)]' : 'border font-bold text-[13px]'"
                :style="hasCandidateIcon(item) ? undefined : getToneStyle(item.name)"
              >
                <img
                  v-if="hasCandidateIcon(item)"
                  :src="resolveIconSrc(item.iconPath)!"
                  :alt="item.name"
                  class="w-full h-full object-contain"
                  @error="markBroken(item.exePath)"
                />
                <span v-else>{{ item.name.slice(0, 1).toUpperCase() }}</span>
              </div>

              <div class="min-w-0 flex-1">
                <div class="text-[14px] font-semibold text-[var(--text-primary)] truncate">
                  {{ item.name }}
                </div>
                <div class="text-[12px] text-[var(--text-tertiary)] font-mono truncate" :title="item.exePath">
                  {{ item.exePath }}
                </div>
              </div>
            </div>

            <!-- Per-Candidate Category Selector -->
            <div class="shrink-0" @click.stop>
              <NSelect
                v-model:value="item.suggestedCategoryId"
                :options="categoryOptions"
                size="small"
                style="width: 126px"
              />
            </div>
          </div>
        </div>
      </div>
    </div>

    <template #footer>
      <div class="flex items-center justify-between w-full gap-4">
        <span class="text-[12.5px] text-[var(--text-tertiary)]">
          自动过滤 unins000、crashpad、vc_redist 等辅助与卸载程序
        </span>
        <div class="flex items-center gap-2.5 shrink-0">
          <NButton @click="closeModal">取消</NButton>
          <NButton
            type="primary"
            :loading="isImporting"
            :disabled="selectedCount === 0"
            @click="handleImport"
          >
            导入选中应用 ({{ selectedCount }})
          </NButton>
        </div>
      </div>
    </template>
  </NModal>
</template>

<script setup lang="ts">
import { ref, computed, watch } from "vue";
import {
  NModal,
  NInput,
  NButton,
  NSelect,
  NEmpty,
  NCheckbox,
  useMessage,
} from "naive-ui";
import { invoke, isTauri } from "@tauri-apps/api/core";
import { FolderOpen, RefreshCw } from "@lucide/vue";
import { useLibraryStore } from "@/stores/library";
import { getAvatarTone, resolveIconSrc } from "@/utils/icon";
import type { SoftwareScanCandidate } from "@/types";

const LAST_SCAN_KEY = "portablehub_last_scan_dir";

const libraryStore = useLibraryStore();
const message = useMessage();

const scanPath = ref(localStorage.getItem(LAST_SCAN_KEY) || "");
const defaultCatId = ref(1);
const isScanning = ref(false);
const isImporting = ref(false);
const hasScanned = ref(false);
const alreadyExistsCount = ref(0);
const candidates = ref<SoftwareScanCandidate[]>([]);
const brokenIcons = ref<Set<string>>(new Set());

const selectedCount = computed(() => candidates.value.filter(c => c.selected).length);

const categoryOptions = computed(() =>
  libraryStore.categories.map(c => ({
    label: c.name,
    value: c.id,
  }))
);

watch(
  () => libraryStore.isScannerModalOpen,
  open => {
    if (open) {
      defaultCatId.value =
        libraryStore.selectedCategoryId || (libraryStore.categories[0]?.id || 1);
    }
  }
);

function hasCandidateIcon(item: SoftwareScanCandidate): boolean {
  return !!resolveIconSrc(item.iconPath) && !brokenIcons.value.has(item.exePath);
}

function markBroken(exePath: string) {
  const next = new Set(brokenIcons.value);
  next.add(exePath);
  brokenIcons.value = next;
}

function getToneStyle(name: string) {
  const tone = getAvatarTone(name);
  return {
    backgroundColor: tone.bg,
    color: tone.fg,
    borderColor: tone.border,
  };
}

function handleDefaultCategoryChange(catId: number) {
  const prev = defaultCatId.value;
  defaultCatId.value = catId;
  for (const item of candidates.value) {
    if (item.suggestedCategoryId === prev) {
      item.suggestedCategoryId = catId;
    }
  }
}

async function handlePickFolder() {
  if (!isTauri()) {
    message.info("请在桌面客户端中选择扫描目录");
    return;
  }
  try {
    const picked = await invoke<string | null>("pick_directory");
    if (picked) {
      scanPath.value = picked;
      await startScan();
    }
  } catch (err) {
    message.error(`选择目录失败: ${err}`);
  }
}

function closeModal() {
  libraryStore.isScannerModalOpen = false;
}

function handleAfterLeave() {
  candidates.value = [];
  brokenIcons.value.clear();
  alreadyExistsCount.value = 0;
  hasScanned.value = false;
}

function selectAll(val: boolean) {
  for (const item of candidates.value) {
    item.selected = val;
  }
}

async function startScan() {
  const target = scanPath.value.trim();
  if (!target) return;

  try {
    localStorage.setItem(LAST_SCAN_KEY, target);
  } catch {
    // Ignore storage error
  }

  isScanning.value = true;
  hasScanned.value = true;
  brokenIcons.value.clear();
  try {
    const list = await libraryStore.scanDirectory(target, defaultCatId.value);
    const existingPaths = new Set(
      libraryStore.softwareList.map(s => s.exePath.trim().toLowerCase())
    );
    const fresh = list.filter(
      item => !existingPaths.has(item.exePath.trim().toLowerCase())
    );
    alreadyExistsCount.value = list.length - fresh.length;
    candidates.value = fresh.map(item => ({ ...item, selected: true }));

    if (candidates.value.length === 0) {
      message.info(
        alreadyExistsCount.value > 0
          ? `扫描完成，发现的 ${alreadyExistsCount.value} 个程序均已在软件库中`
          : "未发现新的可执行程序"
      );
    } else {
      message.success(`扫描完成，发现 ${candidates.value.length} 个新候选应用`);
    }
  } catch {
    message.error("扫描目录失败，请确认路径存在且有访问权限");
  } finally {
    isScanning.value = false;
  }
}

async function handleImport() {
  const selected = candidates.value.filter(c => c.selected);
  if (selected.length === 0) return;

  isImporting.value = true;
  try {
    const count = await libraryStore.batchAddSoftware(selected);
    message.success(`成功导入 ${count} 个便携应用`);
    closeModal();
  } catch {
    message.error("批量导入失败");
  } finally {
    isImporting.value = false;
  }
}
</script>
