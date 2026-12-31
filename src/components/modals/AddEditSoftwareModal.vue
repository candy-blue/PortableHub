<template>
  <NModal
    v-model:show="libraryStore.isAddEditModalOpen"
    preset="card"
    :title="isEditing ? '编辑应用' : '添加应用'"
    style="width: 580px; max-width: 95vw; background-color: var(--bg-surface); box-shadow: var(--shadow-lg);"
    :bordered="true"
    size="medium"
    :on-after-leave="handleAfterLeave"
  >
    <div class="space-y-4 text-[14px]">
      <!-- Top Card: Two-Column Icon Preview + Primary Paths (Reference Image 3) -->
      <div class="p-4 rounded-2xl bg-[var(--bg-ribbon)] border border-[var(--border-subtle)] grid grid-cols-[116px_1fr] gap-5 items-start">
        <!-- Left: Large Icon Preview + Change Icon Button -->
        <div class="flex flex-col items-center gap-2.5">
          <div
            class="w-22 h-22 rounded-2xl flex items-center justify-center overflow-hidden border shadow-[var(--shadow-sm)]"
            :class="previewHasIcon
              ? 'bg-[var(--bg-surface)] border-[var(--border-subtle)] p-2.5'
              : 'font-bold text-3xl'"
            :style="previewHasIcon ? undefined : {
              backgroundColor: previewTone.bg,
              color: previewTone.fg,
              borderColor: previewTone.border,
            }"
          >
            <img
              v-if="previewHasIcon"
              :src="previewIconSrc!"
              :alt="form.name || '应用图标'"
              class="w-full h-full object-contain"
              @error="previewIconFailed = true"
            />
            <span v-else>{{ (form.name.trim() || "A").slice(0, 1).toUpperCase() }}</span>
          </div>
          <NButton
            size="small"
            secondary
            block
            @click="handlePickIcon"
          >
            更换图标...
          </NButton>
        </div>

        <!-- Right: Name, Executable Path, Working Directory -->
        <div class="space-y-3 min-w-0">
          <div>
            <label class="block text-[13px] font-medium text-[var(--text-secondary)] mb-1">
              应用名称 <span class="text-rose-500">*</span>
            </label>
            <NInput
              v-model:value="form.name"
              placeholder="例如：Visual Studio Code"
              clearable
            />
          </div>

          <div>
            <label class="block text-[13px] font-medium text-[var(--text-secondary)] mb-1">
              可执行文件 <span class="text-rose-500">*</span>
            </label>
            <div class="flex items-center gap-2">
              <NInput
                v-model:value="form.exePath"
                placeholder="D:\PortableApps\VSCode\Code.exe"
                clearable
              />
              <NButton secondary @click="handlePickExe">
                浏览...
              </NButton>
            </div>
          </div>

          <div>
            <label class="block text-[13px] font-medium text-[var(--text-secondary)] mb-1">
              工作目录
            </label>
            <div class="flex items-center gap-2">
              <NInput
                v-model:value="form.workingDirectory"
                placeholder="留空默认程序所在目录"
                clearable
              />
              <NButton secondary @click="handlePickWorkingDir">
                浏览...
              </NButton>
            </div>
          </div>
        </div>
      </div>

      <!-- Lower Card: Metadata & Options (Reference Image 3) -->
      <div class="p-4 rounded-2xl bg-[var(--bg-ribbon)] border border-[var(--border-subtle)] space-y-3">
        <div class="grid grid-cols-[96px_1fr] gap-3 items-center">
          <label class="text-[13.5px] font-medium text-[var(--text-primary)]">分类</label>
          <NSelect
            v-model:value="form.categoryId"
            :options="categoryOptions"
          />
        </div>

        <div class="grid grid-cols-[96px_1fr] gap-3 items-center">
          <label class="text-[13.5px] font-medium text-[var(--text-primary)]">启动参数</label>
          <NInput
            v-model:value="form.arguments"
            placeholder="可选，如 --user-data-dir"
            clearable
          />
        </div>

        <div class="grid grid-cols-[96px_1fr] gap-3 items-center">
          <label class="text-[13.5px] font-medium text-[var(--text-primary)]">搜索标签</label>
          <NInput
            v-model:value="form.tags"
            placeholder="可选，如 Editor, 开发, IDE"
            clearable
          />
        </div>

        <div class="grid grid-cols-[96px_1fr] gap-3 items-center">
          <label class="text-[13.5px] font-medium text-[var(--text-primary)]">应用备注</label>
          <NInput
            v-model:value="form.description"
            placeholder="可选，简要功能描述"
            clearable
          />
        </div>

        <div class="h-px bg-[var(--border-subtle)] my-1"></div>

        <div class="flex items-center justify-between py-0.5">
          <span class="text-[14px] font-medium text-[var(--text-primary)]">以管理员身份运行</span>
          <NSwitch v-model:value="form.runAsAdmin" />
        </div>

        <div class="flex items-center justify-between py-0.5">
          <span class="text-[14px] font-medium text-[var(--text-primary)]">收藏</span>
          <NSwitch v-model:value="form.isFavorite" />
        </div>
      </div>
    </div>

    <template #footer>
      <div class="flex items-center justify-end gap-2.5">
        <NButton @click="closeModal">取消</NButton>
        <NButton
          type="primary"
          :disabled="!form.name.trim() || !form.exePath.trim()"
          @click="handleSubmit"
        >
          {{ isEditing ? "保存" : "添加" }}
        </NButton>
      </div>
    </template>
  </NModal>
</template>

<script setup lang="ts">
import { ref, computed, watch } from "vue";
import {
  NModal,
  NInput,
  NSelect,
  NSwitch,
  NButton,
  useMessage,
} from "naive-ui";
import { invoke, isTauri } from "@tauri-apps/api/core";
import { useLibraryStore } from "@/stores/library";
import { getAvatarTone, getExeFileName, resolveIconSrc } from "@/utils/icon";
import type { Software } from "@/types";

const libraryStore = useLibraryStore();
const message = useMessage();

const isEditing = computed(() => !!libraryStore.editingSoftware && libraryStore.editingSoftware.id > 0);
const previewIconFailed = ref(false);
const customIconSelected = ref(false);

const categoryOptions = computed(() =>
  libraryStore.categories.map(c => ({
    label: c.name,
    value: c.id,
  }))
);

const initialExePath = ref("");

const form = ref({
  name: "",
  exePath: "",
  categoryId: 1,
  description: "",
  arguments: "",
  workingDirectory: "",
  iconPath: "",
  tags: "",
  runAsAdmin: false,
  singleInstance: true,
  isFavorite: false,
});

const previewIconSrc = computed(() => resolveIconSrc(form.value.iconPath));
const previewHasIcon = computed(() => !!previewIconSrc.value && !previewIconFailed.value);
const previewTone = computed(() => getAvatarTone(form.value.name.trim() || "A"));

watch(
  () => form.value.iconPath,
  () => {
    previewIconFailed.value = false;
  }
);

watch(
  () => libraryStore.isAddEditModalOpen,
  open => {
    if (open) {
      customIconSelected.value = false;
      if (libraryStore.editingSoftware) {
        const item = libraryStore.editingSoftware;
        initialExePath.value = item.exePath || "";
        form.value = {
          name: item.name,
          exePath: item.exePath,
          categoryId: item.categoryId || (libraryStore.categories[0]?.id || 1),
          description: item.description || "",
          arguments: item.arguments || "",
          workingDirectory: item.workingDirectory || "",
          iconPath: item.iconPath || "",
          tags: item.tags || "",
          runAsAdmin: item.runAsAdmin,
          singleInstance: item.singleInstance,
          isFavorite: item.isFavorite,
        };
      } else {
        initialExePath.value = "";
        form.value = {
          name: "",
          exePath: "",
          categoryId: libraryStore.selectedCategoryId || (libraryStore.categories[0]?.id || 1),
          description: "",
          arguments: "",
          workingDirectory: "",
          iconPath: "",
          tags: "",
          runAsAdmin: false,
          singleInstance: true,
          isFavorite: false,
        };
      }
    }
  }
);

async function handlePickExe() {
  if (!isTauri()) {
    message.info("请在桌面客户端中使用文件浏览");
    return;
  }
  try {
    const selected = await invoke<string | null>("pick_executable_file");
    if (!selected) return;
    form.value.exePath = selected;
    if (!form.value.name.trim()) {
      const file = getExeFileName(selected);
      form.value.name = file.replace(/\.(exe|bat|cmd|lnk)$/i, "");
    }
    if (!form.value.workingDirectory.trim()) {
      const lastSlash = Math.max(selected.lastIndexOf("\\"), selected.lastIndexOf("/"));
      if (lastSlash > 0) {
        form.value.workingDirectory = selected.slice(0, lastSlash);
      }
    }
    if (!customIconSelected.value) {
      const icon = await invoke<string | null>("extract_icon", { exePath: selected });
      if (icon) {
        form.value.iconPath = icon;
      }
    }
  } catch (err) {
    message.error(`选择文件失败: ${err}`);
  }
}

async function handlePickWorkingDir() {
  if (!isTauri()) {
    message.info("请在桌面客户端中使用目录浏览");
    return;
  }
  try {
    const selected = await invoke<string | null>("pick_directory");
    if (selected) {
      form.value.workingDirectory = selected;
    }
  } catch (err) {
    message.error(`选择目录失败: ${err}`);
  }
}

async function handlePickIcon() {
  if (!isTauri()) {
    message.info("请在桌面客户端中更换自定义图标");
    return;
  }
  try {
    const icon = await invoke<string | null>("pick_custom_icon");
    if (icon) {
      form.value.iconPath = icon;
      customIconSelected.value = true;
    }
  } catch (err) {
    message.error(`更换图标失败: ${err}`);
  }
}

function closeModal() {
  libraryStore.isAddEditModalOpen = false;
  libraryStore.editingSoftware = null;
}

function handleAfterLeave() {
  libraryStore.editingSoftware = null;
}

async function handleSubmit() {
  if (!form.value.name.trim() || !form.value.exePath.trim()) return;

  const trimmedExePath = form.value.exePath.trim();
  const exeChanged =
    initialExePath.value.trim().toLowerCase() !== trimmedExePath.toLowerCase();
  const resolvedIconPath =
    exeChanged && !customIconSelected.value ? null : form.value.iconPath.trim() || null;

  if (isEditing.value && libraryStore.editingSoftware) {
    const updated: Software = {
      ...libraryStore.editingSoftware,
      name: form.value.name.trim(),
      exePath: trimmedExePath,
      categoryId: form.value.categoryId,
      categoryName: libraryStore.categories.find(c => c.id === form.value.categoryId)?.name || "",
      description: form.value.description.trim() || null,
      arguments: form.value.arguments.trim() || null,
      workingDirectory: form.value.workingDirectory.trim() || null,
      iconPath: resolvedIconPath,
      tags: form.value.tags.trim() || null,
      runAsAdmin: form.value.runAsAdmin,
      singleInstance: form.value.singleInstance,
      isFavorite: form.value.isFavorite,
    };
    await libraryStore.updateSoftware(updated);
    message.success(`已保存 "${updated.name}"`);
  } else {
    const created = await libraryStore.addSoftware({
      name: form.value.name.trim(),
      exePath: trimmedExePath,
      categoryId: form.value.categoryId,
      description: form.value.description.trim() || null,
      arguments: form.value.arguments.trim() || null,
      workingDirectory: form.value.workingDirectory.trim() || null,
      iconPath: resolvedIconPath,
      tags: form.value.tags.trim() || null,
      runAsAdmin: form.value.runAsAdmin,
      singleInstance: form.value.singleInstance,
      isFavorite: form.value.isFavorite,
    });
    if (created) {
      message.success(`已添加应用 "${created.name}"`);
    }
  }

  closeModal();
}
</script>
