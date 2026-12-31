<template>
  <NModal
    v-model:show="libraryStore.isCategoryModalOpen"
    preset="card"
    :title="isEditing ? '编辑软件分类' : '新建软件分类'"
    style="width: 440px; max-width: 95vw; background-color: var(--bg-surface); box-shadow: var(--shadow-lg);"
    :bordered="true"
    size="medium"
    :on-after-leave="handleAfterLeave"
  >
    <div class="space-y-4 text-[14px]">
      <!-- Live Pill Preview -->
      <div class="p-3.5 rounded-2xl bg-[var(--bg-ribbon)] border border-[var(--border-subtle)] flex items-center justify-between">
        <span class="text-[13px] text-[var(--text-secondary)]">导航标签预览</span>
        <div
          class="px-3.5 py-1.5 rounded-xl bg-[var(--bg-surface)] border border-[var(--border-subtle)] shadow-[var(--shadow-sm)] inline-flex items-center gap-2 text-[14px] font-semibold text-[var(--text-primary)]"
        >
          <component
            :is="resolveCategoryIcon(selectedIcon)"
            class="w-4 h-4 shrink-0"
            :style="{ color: selectedColor }"
            aria-hidden="true"
          />
          <span>{{ name.trim() || "示例分类" }}</span>
        </div>
      </div>

      <!-- Category Name -->
      <div>
        <label class="block text-[13.5px] font-medium text-[var(--text-primary)] mb-1.5">
          分类名称 <span class="text-rose-500">*</span>
        </label>
        <NInput
          v-model:value="name"
          placeholder="例如：开发工具、设计创作、游戏娱乐..."
          clearable
          maxlength="24"
          @keydown.enter="handleSubmit"
        />
      </div>

      <!-- Category Icon Grid -->
      <div>
        <label class="block text-[13.5px] font-medium text-[var(--text-primary)] mb-1.5">
          分类图标
        </label>
        <div class="grid grid-cols-7 gap-2 p-3 rounded-2xl bg-[var(--bg-ribbon)] border border-[var(--border-subtle)]">
          <button
            v-for="preset in CATEGORY_ICON_PRESETS"
            :key="preset.key"
            type="button"
            :title="preset.label"
            :aria-label="preset.label"
            @click="selectedIcon = preset.key"
            class="h-10 rounded-xl flex items-center justify-center border transition-quick cursor-pointer"
            :class="selectedIcon === preset.key
              ? 'bg-[var(--accent-soft)] border-[var(--accent)] text-[var(--accent-strong)]'
              : 'bg-[var(--bg-surface)] border-[var(--border-subtle)] text-[var(--text-secondary)] hover:text-[var(--text-primary)] hover:border-[var(--border-strong)]'"
          >
            <component :is="preset.component" class="w-4.5 h-4.5" aria-hidden="true" />
          </button>
        </div>
      </div>

      <!-- Category Color -->
      <div>
        <div class="flex items-center justify-between mb-2">
          <label class="text-[13.5px] font-medium text-[var(--text-primary)]">
            标识颜色
          </label>
          <div class="flex items-center gap-2">
            <span class="text-[12px] font-mono text-[var(--text-secondary)]">
              {{ selectedColor.toUpperCase() }}
            </span>
            <div class="w-8">
              <NColorPicker
                v-model:value="selectedColor"
                :show-alpha="false"
                :render-label="() => ''"
                size="small"
              />
            </div>
          </div>
        </div>
        <div class="flex items-center gap-2 flex-wrap">
          <button
            v-for="hex in colorPresets"
            :key="hex"
            type="button"
            :aria-label="`选择颜色 ${hex}`"
            @click="selectedColor = hex"
            class="w-7.5 h-7.5 rounded-lg transition-quick cursor-pointer"
            :style="{
              backgroundColor: hex,
              boxShadow: selectedColor.toLowerCase() === hex.toLowerCase()
                ? `0 0 0 2px var(--bg-surface), 0 0 0 4px ${hex}`
                : 'none',
            }"
          ></button>
        </div>
      </div>
    </div>

    <template #footer>
      <div class="flex items-center justify-end gap-2.5">
        <NButton @click="closeModal">取消</NButton>
        <NButton
          type="primary"
          :disabled="!name.trim()"
          @click="handleSubmit"
        >
          {{ isEditing ? "保存修改" : "创建分类" }}
        </NButton>
      </div>
    </template>
  </NModal>
</template>

<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { NModal, NInput, NColorPicker, NButton, useMessage } from "naive-ui";
import { useLibraryStore } from "@/stores/library";
import { useSettingsStore } from "@/stores/settings";
import { CATEGORY_ICON_PRESETS, resolveCategoryIcon } from "@/utils/categoryIcons";

const libraryStore = useLibraryStore();
const settingsStore = useSettingsStore();
const message = useMessage();

const isEditing = computed(
  () => !!libraryStore.editingCategory && libraryStore.editingCategory.id > 0
);

const name = ref("");
const selectedColor = ref("#6864f5");
const selectedIcon = ref("Folder");

const colorPresets = [
  "#6864f5",
  "#3b82f6",
  "#0ea5e9",
  "#10b981",
  "#22c55e",
  "#f59e0b",
  "#ef4444",
  "#d946ef",
  "#64748b",
];

watch(
  () => libraryStore.isCategoryModalOpen,
  open => {
    if (open) {
      if (libraryStore.editingCategory) {
        const cat = libraryStore.editingCategory;
        name.value = cat.name;
        selectedColor.value = cat.color || settingsStore.settings.accentColor || "#6864f5";
        selectedIcon.value = cat.icon || "Folder";
      } else {
        name.value = "";
        selectedColor.value = settingsStore.settings.accentColor || "#6864f5";
        selectedIcon.value = "Folder";
      }
    }
  }
);

function closeModal() {
  libraryStore.isCategoryModalOpen = false;
}

function handleAfterLeave() {
  libraryStore.editingCategory = null;
}

async function handleSubmit() {
  const trimmed = name.value.trim();
  if (!trimmed) return;

  if (isEditing.value && libraryStore.editingCategory) {
    const ok = await libraryStore.updateCategory({
      ...libraryStore.editingCategory,
      name: trimmed,
      color: selectedColor.value,
      icon: selectedIcon.value,
    });
    if (ok) {
      message.success(`已更新分类 "${trimmed}"`);
    } else {
      message.error("保存分类失败");
    }
  } else {
    const created = await libraryStore.addCategory({
      name: trimmed,
      color: selectedColor.value,
      icon: selectedIcon.value,
    });
    if (created) {
      message.success(`已创建分类 "${created.name}"`);
    }
  }
  closeModal();
}
</script>
