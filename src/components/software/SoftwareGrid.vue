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

    <!-- Responsive Card Grid with Pointer-Events Reordering -->
    <div v-else ref="gridRef" class="grid p-0.5" :class="gridClass">
      <SoftwareCard
        v-for="(item, index) in softwareList"
        :key="item.id"
        :software="item"
        :is-dragging="draggingId === item.id"
        :drag-over="dragOverId === item.id && draggingId !== item.id"
        :class="index < 24 ? 'stagger-item' : 'deferred-card-item'"
        :style="index < 24 ? { '--stagger-index': index } : undefined"
        @item-pointerdown="onItemPointerDown"
      />
    </div>
  </div>
</template>

<script setup lang="ts">
import { computed, ref } from "vue";
import { NButton, useMessage } from "naive-ui";
import { Plus, FolderSearch, Inbox } from "@lucide/vue";
import type { Software } from "@/types";
import SoftwareCard from "./SoftwareCard.vue";
import { useLibraryStore } from "@/stores/library";
import { usePointerReorder } from "@/composables/usePointerReorder";

defineProps<{
  softwareList: Software[];
}>();

const libraryStore = useLibraryStore();
const message = useMessage();
const gridRef = ref<HTMLElement | null>(null);

const { draggingId, dragOverId, onItemPointerDown } = usePointerReorder({
  containerRef: gridRef,
  axis: "both",
  disabled: () => !libraryStore.canDragSort,
  onReorder: (fromId, toId) => {
    void libraryStore.reorderSoftware(fromId, toId).then(switched => {
      if (switched) {
        message.info("已切换为自定义排序");
      }
    });
  },
});

const gridClass = computed(() => {
  if (libraryStore.cardSize === "Small") {
    return "gap-3 grid-cols-[repeat(auto-fill,minmax(196px,1fr))]";
  }
  if (libraryStore.cardSize === "Large") {
    return "gap-4 grid-cols-[repeat(auto-fill,minmax(268px,1fr))]";
  }
  return "gap-3.5 grid-cols-[repeat(auto-fill,minmax(224px,1fr))]";
});
</script>
