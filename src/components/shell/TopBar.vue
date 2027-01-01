<template>
  <div
    class="h-8 w-full flex items-center justify-end bg-[var(--bg-chrome)] glass-chrome select-none shrink-0 z-30"
    data-tauri-drag-region
    @dblclick="toggleMaximize"
  >
    <!-- Right: Native-Feel Caption Controls -->
    <div class="flex items-center h-full shrink-0">
      <button
        type="button"
        @click.stop="minimizeWindow"
        class="w-11 h-full flex items-center justify-center text-[var(--text-secondary)] hover:text-[var(--text-primary)] hover:bg-[var(--bg-subtle-hover)] transition-quick cursor-pointer focus:outline-none focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-[var(--accent)]"
        title="最小化"
        aria-label="最小化窗口"
      >
        <Minus class="w-3.5 h-3.5" aria-hidden="true" />
      </button>

      <button
        type="button"
        @click.stop="toggleMaximize"
        class="w-11 h-full flex items-center justify-center text-[var(--text-secondary)] hover:text-[var(--text-primary)] hover:bg-[var(--bg-subtle-hover)] transition-quick cursor-pointer focus:outline-none focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-[var(--accent)]"
        title="最大化 / 还原"
        aria-label="最大化或还原窗口"
      >
        <Square class="w-3 h-3" aria-hidden="true" />
      </button>

      <button
        type="button"
        @click.stop="closeWindow"
        class="w-11 h-full flex items-center justify-center text-[var(--text-secondary)] hover:text-white hover:bg-[#e81123] transition-quick cursor-pointer focus:outline-none focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-[#e81123]"
        title="关闭"
        aria-label="关闭窗口"
      >
        <X class="w-4 h-4" aria-hidden="true" />
      </button>
    </div>
  </div>
</template>

<script setup lang="ts">
import { Minus, Square, X } from "@lucide/vue";
import { getCurrentWindow } from "@tauri-apps/api/window";

async function minimizeWindow() {
  try {
    await getCurrentWindow().minimize();
  } catch (e) {
    console.error("Window minimize error:", e);
  }
}

async function toggleMaximize() {
  try {
    await getCurrentWindow().toggleMaximize();
  } catch (e) {
    console.error("Window toggleMaximize error:", e);
  }
}

async function closeWindow() {
  try {
    await getCurrentWindow().close();
  } catch (e) {
    console.error("Window close error:", e);
  }
}
</script>
