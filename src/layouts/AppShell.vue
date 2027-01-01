<template>
  <div
    class="h-screen w-screen flex flex-col overflow-hidden bg-[var(--bg-canvas)] text-[var(--text-primary)] border border-[var(--border-subtle)] select-none"
    style="background-image: var(--canvas-bg-image);"
  >
    <!-- Slim Frameless Window Caption Bar -->
    <TopBar />

    <!-- Full-Page Settings View (Reference Image 4) -->
    <SettingsView
      v-if="libraryStore.isSettingsModalOpen"
      @back="libraryStore.isSettingsModalOpen = false"
    />

    <!-- Main App Center View -->
    <template v-else>
      <!-- 1. Compact Single-Row Top Toolbar -->
      <header
        class="px-6 py-2.5 bg-[var(--bg-chrome)] glass-chrome border-b border-[var(--border-subtle)] flex items-center gap-4 shrink-0"
        style="background-image: var(--chrome-bg-image);"
      >
        <!-- Brand Identity (Original app.png) -->
        <div class="flex items-center gap-2.5 shrink-0">
          <img
            :src="appLogo"
            alt="PortableHub"
            class="w-8 h-8 rounded-lg object-contain shrink-0"
          />
          <span class="text-[17px] font-bold tracking-tight text-[var(--text-primary)]">
            PortableHub
          </span>
        </div>

        <!-- Search Input with Ctrl+K Trigger -->
        <div class="flex-1 max-w-[440px] min-w-[180px]">
          <div
            class="h-10 px-3.5 rounded-[var(--surface-radius-btn)] bg-[var(--bg-surface)] glass-surface border border-[var(--border-strong)] shadow-[var(--search-inner-shadow)] focus-within:border-[var(--accent)] focus-within:ring-3 focus-within:ring-[var(--accent-soft)] focus-within:shadow-[0_0_0_1px_var(--accent),0_4px_12px_-4px_var(--accent-glow)] flex items-center gap-2.5 transition-quick"
          >
            <Search class="w-4 h-4 text-[var(--text-tertiary)] shrink-0" aria-hidden="true" />
            <input
              ref="searchInputRef"
              v-model="libraryStore.searchQuery"
              type="text"
              spellcheck="false"
              placeholder="搜索应用、标签或拼音..."
              aria-label="搜索应用"
              class="flex-1 min-w-0 bg-transparent text-[14.5px] text-[var(--text-primary)] placeholder:text-[var(--text-tertiary)] outline-none focus-visible:outline-none"
              @keydown.esc="libraryStore.searchQuery = ''"
            />
            <button
              v-if="libraryStore.searchQuery"
              type="button"
              @click="libraryStore.searchQuery = ''"
              aria-label="清空搜索"
              class="w-5.5 h-5.5 rounded-md flex items-center justify-center text-[var(--text-tertiary)] hover:text-[var(--text-primary)] hover:bg-[var(--bg-pill)] transition-quick cursor-pointer shrink-0"
            >
              <X class="w-3.5 h-3.5" aria-hidden="true" />
            </button>
            <button
              type="button"
              @click="openManualCommandPalette"
              class="hidden sm:inline-flex items-center px-2 py-0.5 rounded-md text-[12px] font-medium bg-[var(--bg-pill)] hover:bg-[var(--bg-pill-hover)] border border-[var(--border-subtle)] text-[var(--text-secondary)] hover:text-[var(--text-primary)] transition-quick cursor-pointer shrink-0"
              title="打开快速启动面板 (Ctrl+K)"
              aria-label="打开快速启动面板"
            >
              Ctrl + K
            </button>
          </div>
        </div>

        <!-- Right Toolbar Actions -->
        <div class="ml-auto flex items-center gap-2 shrink-0">
          <!-- Subtle Update Available Pill -->
          <button
            v-if="settingsStore.hasVisibleUpdate"
            type="button"
            @click="libraryStore.openSettings('about')"
            class="h-8.5 px-3 rounded-full bg-[var(--accent-soft)] hover:bg-[var(--accent-soft-hover)] text-[var(--accent-strong)] text-[12.5px] font-semibold inline-flex items-center gap-1.5 transition-quick cursor-pointer"
            :title="`发现新版本 ${settingsStore.updateInfo?.latestVersion}，点击查看更新详情`"
          >
            <ArrowUpCircle class="w-3.5 h-3.5" aria-hidden="true" />
            <span>有新版 {{ settingsStore.updateInfo?.latestVersion }}</span>
          </button>

          <button
            type="button"
            @click="libraryStore.openAddModal"
            class="h-9.5 px-4 rounded-[var(--surface-radius-btn)] bg-[var(--accent)] hover:bg-[var(--accent-hover)] text-white text-[14px] font-semibold inline-flex items-center gap-1.5 shadow-[0_2px_10px_-2px_var(--accent-glow)] transition-quick active:scale-[0.97] cursor-pointer"
          >
            <Plus class="w-4 h-4" aria-hidden="true" />
            <span class="hidden md:inline">添加应用</span>
          </button>

          <NSelect
            :value="libraryStore.sortBy"
            size="medium"
            :options="sortOptions"
            style="width: 138px"
            aria-label="排序方式"
            @update:value="handleSortChange"
          />

          <div
            class="flex items-center gap-0.5 p-0.5 rounded-xl bg-[var(--bg-pill)] border border-[var(--border-subtle)]"
            role="group"
            aria-label="视图模式"
          >
            <button
              type="button"
              @click="setViewMode('Grid')"
              title="网格视图"
              aria-label="网格视图"
              :aria-pressed="libraryStore.viewMode === 'Grid'"
              class="w-8 h-8 rounded-lg flex items-center justify-center transition-quick cursor-pointer"
              :class="libraryStore.viewMode === 'Grid'
                ? 'bg-[var(--accent-soft)] text-[var(--accent-strong)] shadow-[var(--shadow-sm)]'
                : 'text-[var(--text-secondary)] hover:text-[var(--text-primary)]'"
            >
              <LayoutGrid class="w-4 h-4" aria-hidden="true" />
            </button>
            <button
              type="button"
              @click="setViewMode('List')"
              title="列表视图"
              aria-label="列表视图"
              :aria-pressed="libraryStore.viewMode === 'List'"
              class="w-8 h-8 rounded-lg flex items-center justify-center transition-quick cursor-pointer"
              :class="libraryStore.viewMode === 'List'
                ? 'bg-[var(--accent-soft)] text-[var(--accent-strong)] shadow-[var(--shadow-sm)]'
                : 'text-[var(--text-secondary)] hover:text-[var(--text-primary)]'"
            >
              <List class="w-4 h-4" aria-hidden="true" />
            </button>
          </div>

          <span class="w-px h-5 bg-[var(--border-strong)] mx-0.5" aria-hidden="true"></span>

          <button
            type="button"
            @click="libraryStore.isScannerModalOpen = true"
            title="智能扫描目录"
            aria-label="智能扫描目录"
            class="w-9.5 h-9.5 rounded-xl hover:bg-[var(--bg-pill)] text-[var(--text-secondary)] hover:text-[var(--text-primary)] flex items-center justify-center transition-quick active:scale-[0.97] cursor-pointer"
          >
            <FolderSearch class="w-4.5 h-4.5" aria-hidden="true" />
          </button>

          <button
            type="button"
            @click="libraryStore.openSettings()"
            :title="settingsStore.hasVisibleUpdate ? '设置（有可用更新）' : '设置'"
            aria-label="设置"
            class="relative h-9.5 px-3 rounded-xl hover:bg-[var(--bg-pill)] text-[var(--text-primary)] text-[14px] font-medium inline-flex items-center gap-1.5 transition-quick active:scale-[0.97] cursor-pointer"
          >
            <Settings class="w-4.5 h-4.5 text-[var(--text-secondary)]" aria-hidden="true" />
            <span class="hidden lg:inline">设置</span>
            <span
              v-if="settingsStore.hasVisibleUpdate"
              class="absolute top-1.5 right-1.5 w-2 h-2 rounded-full bg-[var(--accent)] ring-2 ring-[var(--bg-chrome)]"
              aria-hidden="true"
            ></span>
          </button>
        </div>
      </header>

      <!-- 2. Horizontal Category Navigation Tabs (Supports Drag Reorder & Right-Click Edit) -->
      <nav
        class="px-6 py-1.5 bg-[var(--bg-chrome)] glass-chrome border-b border-[var(--border-subtle)] flex items-center gap-1 overflow-x-auto app-scroll shrink-0"
        aria-label="分类导航"
      >
        <button
          type="button"
          @click="libraryStore.selectNav('all')"
          :aria-current="libraryStore.selectedNav === 'all' ? 'page' : undefined"
          class="relative px-3 py-1.5 text-[14px] inline-flex items-center gap-1.5 transition-quick cursor-pointer shrink-0 rounded-lg focus:outline-none focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-[var(--accent)]"
          :class="libraryStore.selectedNav === 'all'
            ? 'bg-[var(--accent-soft)] text-[var(--accent-strong)] font-semibold'
            : 'text-[var(--text-secondary)] hover:bg-[var(--bg-subtle-hover)] hover:text-[var(--text-primary)] font-medium'"
        >
          <span>全部</span>
          <span class="text-[11.5px] opacity-70 tabular-nums">{{ libraryStore.softwareList.length }}</span>
          <span
            v-if="libraryStore.selectedNav === 'all'"
            class="absolute left-3 right-3 bottom-0 h-[2px] rounded-full bg-[var(--accent)]"
          ></span>
        </button>

        <button
          type="button"
          @click="libraryStore.selectNav('favorites')"
          :aria-current="libraryStore.selectedNav === 'favorites' ? 'page' : undefined"
          class="relative px-3 py-1.5 text-[14px] inline-flex items-center gap-1.5 transition-quick cursor-pointer shrink-0 rounded-lg focus:outline-none focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-[var(--accent)]"
          :class="libraryStore.selectedNav === 'favorites'
            ? 'bg-[var(--accent-soft)] text-[var(--accent-strong)] font-semibold'
            : 'text-[var(--text-secondary)] hover:bg-[var(--bg-subtle-hover)] hover:text-[var(--text-primary)] font-medium'"
        >
          <Star class="w-3.5 h-3.5" :class="libraryStore.selectedNav === 'favorites' ? 'fill-current' : ''" aria-hidden="true" />
          <span>收藏</span>
          <span v-if="libraryStore.favoritesCount > 0" class="text-[11.5px] opacity-70 tabular-nums">{{ libraryStore.favoritesCount }}</span>
          <span
            v-if="libraryStore.selectedNav === 'favorites'"
            class="absolute left-3 right-3 bottom-0 h-[2px] rounded-full bg-[var(--accent)]"
          ></span>
        </button>

        <button
          type="button"
          @click="libraryStore.selectNav('recent')"
          :aria-current="libraryStore.selectedNav === 'recent' ? 'page' : undefined"
          class="relative px-3 py-1.5 text-[14px] inline-flex items-center gap-1.5 transition-quick cursor-pointer shrink-0 rounded-lg focus:outline-none focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-[var(--accent)]"
          :class="libraryStore.selectedNav === 'recent'
            ? 'bg-[var(--accent-soft)] text-[var(--accent-strong)] font-semibold'
            : 'text-[var(--text-secondary)] hover:bg-[var(--bg-subtle-hover)] hover:text-[var(--text-primary)] font-medium'"
        >
          <Clock class="w-3.5 h-3.5" aria-hidden="true" />
          <span>最近</span>
          <span
            v-if="libraryStore.selectedNav === 'recent'"
            class="absolute left-3 right-3 bottom-0 h-[2px] rounded-full bg-[var(--accent)]"
          ></span>
        </button>

        <span class="w-px h-4 bg-[var(--border-subtle)] mx-1.5 shrink-0" aria-hidden="true"></span>

        <div
          ref="categoryNavRef"
          class="inline-flex items-center gap-1 shrink-0"
        >
          <div
            v-for="cat in libraryStore.categories"
            :key="cat.id"
            :data-reorder-id="cat.id"
            class="group relative inline-flex items-center shrink-0"
            @pointerdown="onCatPointerDown($event, cat.id)"
          >
            <button
              type="button"
              @click="libraryStore.selectCategory(cat.id)"
              @dblclick="!cat.isSystem && libraryStore.openEditCategoryModal(cat)"
              @contextmenu.prevent="openCategoryContextMenu($event, cat)"
              :aria-current="isCategoryActive(cat.id) ? 'page' : undefined"
              :title="cat.isSystem ? cat.name : `${cat.name}（右键可编辑或删除，拖动可调整顺序）`"
              class="relative px-3 py-1.5 text-[14px] inline-flex items-center gap-1.5 transition-quick cursor-pointer rounded-lg focus:outline-none focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-[var(--accent)]"
              :class="[
                isCategoryActive(cat.id)
                  ? 'bg-[var(--accent-soft)] text-[var(--accent-strong)] font-semibold'
                  : 'text-[var(--text-secondary)] hover:bg-[var(--bg-subtle-hover)] hover:text-[var(--text-primary)] font-medium',
                draggingCategoryId === cat.id ? 'opacity-40' : '',
                dragOverCategoryId === cat.id && draggingCategoryId !== cat.id
                  ? 'bg-[var(--accent-soft)] ring-1 ring-[var(--accent)]'
                  : '',
              ]"
            >
              <component
                :is="resolveCategoryIcon(cat.icon)"
                class="w-3.5 h-3.5 shrink-0"
                :style="cat.color && !isCategoryActive(cat.id) ? { color: cat.color } : undefined"
                aria-hidden="true"
              />
              <span>{{ cat.name }}</span>
              <span
                v-if="(libraryStore.categoryCounts.get(cat.id) || 0) > 0"
                class="text-[11.5px] opacity-65 tabular-nums"
              >
                {{ libraryStore.categoryCounts.get(cat.id) }}
              </span>
              <span
                v-if="isCategoryActive(cat.id)"
                class="absolute left-3 right-3 bottom-0 h-[2px] rounded-full bg-[var(--accent)]"
              ></span>
            </button>
          </div>
        </div>

        <button
          type="button"
          @click="libraryStore.openAddCategoryModal()"
          title="新建分类"
          aria-label="新建分类"
          class="w-7.5 h-7.5 ml-1 rounded-lg text-[var(--text-secondary)] hover:text-[var(--text-primary)] hover:bg-[var(--bg-pill)] inline-flex items-center justify-center transition-quick cursor-pointer shrink-0"
        >
          <Plus class="w-4 h-4" aria-hidden="true" />
        </button>
      </nav>

      <!-- Category Right-Click Context Menu -->
      <NDropdown
        placement="bottom-start"
        trigger="manual"
        :x="catMenuX"
        :y="catMenuY"
        :options="categoryMenuOptions"
        :show="showCatMenu"
        :on-clickoutside="() => (showCatMenu = false)"
        @select="handleCategoryMenuSelect"
      />

      <!-- 3. Pinned Quick-Launch Strip (Pointer-Events Reorderable Pills) -->
      <section
        v-if="settingsStore.settings.showPinnedBar && pinnedApps.length > 0"
        class="px-6 py-2.5 border-b border-[var(--border-subtle)] bg-[var(--bg-ribbon)] glass-ribbon flex items-center gap-2.5 overflow-x-auto app-scroll shrink-0"
        aria-label="已固定"
      >
        <span class="text-[13px] font-semibold text-[var(--text-secondary)] shrink-0">
          已固定
        </span>
        <span class="w-px h-4 bg-[var(--border-strong)] mx-0.5 shrink-0" aria-hidden="true"></span>
        <div ref="pinnedBarRef" class="flex items-center gap-2.5 shrink-0">
          <button
            v-for="app in pinnedApps"
            :key="app.id"
            :data-reorder-id="app.id"
            type="button"
            @pointerdown="onPinnedPointerDown($event, app.id)"
            @click="launchPinned(app)"
            :title="`快速启动 ${app.name}（拖动可调整顺序）`"
            class="h-8.5 px-3 rounded-full bg-[var(--bg-surface)] glass-surface hover:bg-[var(--bg-surface-hover)] border border-[var(--border-subtle)] hover:border-[var(--accent)] shadow-[var(--shadow-sm)] hover:shadow-[var(--shadow-md)] hover:-translate-y-[0.5px] active:scale-[0.98] inline-flex items-center gap-2 shrink-0 cursor-pointer transition-quick"
            :class="[
              draggingPinnedId === app.id ? 'opacity-40' : '',
              dragOverPinnedId === app.id && draggingPinnedId !== app.id
                ? 'ring-2 ring-[var(--accent)]'
                : '',
            ]"
          >
            <div
              class="w-5.5 h-5.5 rounded-[6px] flex items-center justify-center overflow-hidden shrink-0"
              :class="hasPinnedIcon(app) ? 'bg-[var(--bg-icon-well)] border border-[var(--border-subtle)] p-[1px]' : 'text-[10.5px] font-bold'"
              :style="hasPinnedIcon(app) ? undefined : getToneStyle(app.name)"
            >
              <img
                v-if="hasPinnedIcon(app)"
                :src="getPinnedIconSrc(app)!"
                :alt="app.name"
                class="w-full h-full object-contain"
                draggable="false"
                @error="markPinnedIconBroken(app.iconPath)"
              />
              <span v-else>{{ app.name.slice(0, 1).toUpperCase() }}</span>
            </div>
            <span class="text-[13.5px] font-medium text-[var(--text-primary)] whitespace-nowrap">
              {{ app.name }}
            </span>
            <span
              v-if="app.isRunning"
              class="w-1.5 h-1.5 rounded-full bg-[var(--status-running)] shrink-0"
              title="运行中"
            ></span>
          </button>
        </div>
      </section>

      <!-- 4. Scrollable Main App Grid / List -->
      <main class="app-scroll flex-1 overflow-y-auto px-6 py-5">
        <div class="w-full max-w-[1480px] mx-auto">
          <div class="flex items-center justify-between gap-4 mb-4">
            <div class="flex items-center gap-3 min-w-0">
              <h1 class="text-[18px] font-bold tracking-tight text-[var(--text-primary)] truncate">
                {{ currentTitle }}
              </h1>
              <span class="w-px h-4 bg-[var(--border-strong)] shrink-0" aria-hidden="true"></span>
              <span class="text-[13.5px] text-[var(--text-secondary)] tabular-nums shrink-0">
                {{ countLabel }}
              </span>
              <button
                v-if="libraryStore.searchQuery.trim()"
                type="button"
                @click="libraryStore.searchQuery = ''"
                class="inline-flex items-center gap-1 px-2.5 py-0.5 rounded-full text-[12.5px] font-medium bg-[var(--accent-soft)] text-[var(--accent-strong)] hover:opacity-85 transition-quick cursor-pointer shrink-0"
              >
                <span>清除筛选</span>
                <X class="w-3.5 h-3.5" aria-hidden="true" />
              </button>
            </div>

            <span
              v-if="libraryStore.canDragSort && libraryStore.filteredSoftware.length > 1"
              class="hidden md:inline text-[12.5px] text-[var(--text-tertiary)]"
            >
              直接拖动卡片、分类或“已固定”胶囊即可排序
            </span>
          </div>

          <Transition name="fade" mode="out-in">
            <SoftwareGrid
              v-if="libraryStore.viewMode === 'Grid'"
              :key="'grid-' + libraryStore.selectedNav + '-' + libraryStore.selectedCategoryId"
              :software-list="libraryStore.filteredSoftware"
            />
            <SoftwareList
              v-else
              :key="'list-' + libraryStore.selectedNav + '-' + libraryStore.selectedCategoryId"
              :software-list="libraryStore.filteredSoftware"
            />
          </Transition>
        </div>
      </main>

      <!-- 5. Bottom Keyboard Hint Footer -->
      <footer
        v-if="settingsStore.settings.showFooterHints"
        class="h-10 px-6 bg-[var(--bg-chrome)] glass-chrome border-t border-[var(--border-subtle)] flex items-center justify-between text-[12.5px] text-[var(--text-secondary)] shrink-0"
      >
        <div class="flex items-center gap-4.5 overflow-hidden">
          <span class="inline-flex items-center gap-1.5 whitespace-nowrap text-[var(--text-tertiary)]">
            {{ settingsStore.settings.launchClickMode === "DoubleClick" ? "双击启动" : "单击直接启动" }}
          </span>
          <span class="hidden sm:inline w-px h-3.5 bg-[var(--border-subtle)]" aria-hidden="true"></span>
          <span class="inline-flex items-center gap-1.5 whitespace-nowrap">
            <kbd class="px-1.5 py-0.5 rounded bg-[var(--bg-surface)] border border-[var(--border-subtle)] text-[11px] font-mono text-[var(--text-primary)]">Ctrl + K</kbd>
            <span>快速启动</span>
          </span>
          <span class="hidden sm:inline-flex items-center gap-1.5 whitespace-nowrap">
            <kbd class="px-1.5 py-0.5 rounded bg-[var(--bg-surface)] border border-[var(--border-subtle)] text-[11px] font-mono text-[var(--text-primary)]">Ctrl + F</kbd>
            <span>搜索</span>
          </span>
          <span class="hidden md:inline-flex items-center gap-1.5 whitespace-nowrap">
            <kbd class="px-1.5 py-0.5 rounded bg-[var(--bg-surface)] border border-[var(--border-subtle)] text-[11px] font-mono text-[var(--text-primary)]">Enter</kbd>
            <span>启动</span>
          </span>
          <span class="hidden lg:inline-flex items-center gap-1.5 whitespace-nowrap">
            <kbd class="px-1.5 py-0.5 rounded bg-[var(--bg-surface)] border border-[var(--border-subtle)] text-[11px] font-mono text-[var(--text-primary)]">右键</kbd>
            <span>更多操作</span>
          </span>
        </div>

        <div class="flex items-center gap-2 shrink-0">
          <button
            type="button"
            @click="toggleThemeQuick"
            class="h-7 px-2 rounded-lg hover:bg-[var(--bg-pill)] text-[var(--text-secondary)] hover:text-[var(--text-primary)] inline-flex items-center gap-1.5 transition-quick cursor-pointer"
            :title="themeStore.isDark ? '切换至浅色模式' : '切换至深色模式'"
          >
            <Sun v-if="themeStore.isDark" class="w-3.5 h-3.5" aria-hidden="true" />
            <Moon v-else class="w-3.5 h-3.5" aria-hidden="true" />
            <span class="hidden sm:inline text-[12.5px]">{{ themeStore.isDark ? "深色" : "浅色" }}</span>
          </button>
        </div>
      </footer>
    </template>

    <!-- Native Drag-and-Drop Overlay -->
    <Transition name="fade">
      <div
        v-if="isDraggingFiles"
        class="fixed inset-0 z-50 flex items-center justify-center bg-[var(--bg-overlay)] backdrop-blur-xs pointer-events-none"
      >
        <div class="px-10 py-8 rounded-2xl border-2 border-dashed border-[var(--accent)] bg-[var(--bg-surface)] shadow-[var(--shadow-lg)] flex flex-col items-center gap-3 text-center">
          <div class="w-14 h-14 rounded-2xl bg-[var(--accent-soft)] text-[var(--accent)] flex items-center justify-center">
            <Upload class="w-7 h-7" aria-hidden="true" />
          </div>
          <p class="text-[17px] font-semibold text-[var(--text-primary)]">释放以导入便携软件</p>
          <p class="text-[14px] text-[var(--text-secondary)]">支持 .exe / .lnk / .bat / .cmd 或软件目录</p>
        </div>
      </div>
    </Transition>

    <!-- Modals & Quick Launch Palette -->
    <CommandPalette />
    <AddEditSoftwareModal />
    <ScannerModal />
    <CategoryModal />
  </div>
</template>

<script setup lang="ts">
import { computed, h, nextTick, onMounted, onUnmounted, ref } from "vue";
import { NDropdown, NSelect, useDialog, useMessage, type DropdownOption } from "naive-ui";
import { isTauri } from "@tauri-apps/api/core";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import type { UnlistenFn } from "@tauri-apps/api/event";
import {
  Search,
  Plus,
  FolderSearch,
  Settings,
  LayoutGrid,
  List,
  Upload,
  Sun,
  Moon,
  X,
  Star,
  Clock,
  Edit3,
  Trash2,
  ArrowUpCircle,
} from "@lucide/vue";
import appLogo from "@/assets/app.png";
import TopBar from "@/components/shell/TopBar.vue";
import SoftwareGrid from "@/components/software/SoftwareGrid.vue";
import SoftwareList from "@/components/software/SoftwareList.vue";
import CommandPalette from "@/components/search/CommandPalette.vue";
import AddEditSoftwareModal from "@/components/modals/AddEditSoftwareModal.vue";
import ScannerModal from "@/components/modals/ScannerModal.vue";
import CategoryModal from "@/components/modals/CategoryModal.vue";
import SettingsView from "@/components/settings/SettingsView.vue";
import { useLibraryStore } from "@/stores/library";
import { useSettingsStore } from "@/stores/settings";
import { useThemeStore } from "@/stores/theme";
import { getAvatarTone, resolveIconSrc } from "@/utils/icon";
import { resolveCategoryIcon } from "@/utils/categoryIcons";
import { usePointerReorder } from "@/composables/usePointerReorder";
import type { Category, Software, SoftwareScanCandidate, SortBySetting } from "@/types";

const libraryStore = useLibraryStore();
const settingsStore = useSettingsStore();
const themeStore = useThemeStore();
const dialog = useDialog();
const message = useMessage();

const searchInputRef = ref<HTMLInputElement | null>(null);
const isDraggingFiles = ref(false);
const brokenPinnedIcons = ref<Set<string>>(new Set());

// Category context menu & pointer-events drag reordering state
const activeContextCat = ref<Category | null>(null);
const showCatMenu = ref(false);
const catMenuX = ref(0);
const catMenuY = ref(0);
const categoryNavRef = ref<HTMLElement | null>(null);
const pinnedBarRef = ref<HTMLElement | null>(null);

const {
  draggingId: draggingCategoryId,
  dragOverId: dragOverCategoryId,
  onItemPointerDown: onCatPointerDown,
} = usePointerReorder({
  containerRef: categoryNavRef,
  axis: "x",
  onReorder: (fromId, toId) => {
    void libraryStore.reorderCategories(fromId, toId);
  },
});

const {
  draggingId: draggingPinnedId,
  dragOverId: dragOverPinnedId,
  onItemPointerDown: onPinnedPointerDown,
} = usePointerReorder({
  containerRef: pinnedBarRef,
  axis: "x",
  onReorder: (fromId, toId) => {
    handleReorderPinned(fromId, toId);
  },
});

let unlistenDragDrop: UnlistenFn | null = null;

const sortOptions = [
  { label: "默认排序", value: "Custom" },
  { label: "名称 (A-Z)", value: "Name" },
  { label: "启动频率", value: "LaunchCount" },
  { label: "最近启动", value: "LastLaunchedAt" },
];

const categoryMenuOptions = computed<DropdownOption[]>(() => {
  const cat = activeContextCat.value;
  if (!cat) return [];
  const isDefault = settingsStore.settings.defaultTab === `category:${cat.id}`;
  const opts: DropdownOption[] = [
    {
      label: isDefault ? "已设为默认标签页" : "设为默认标签页",
      key: "set-default",
      disabled: isDefault,
    },
    { type: "divider", key: "d0" },
    {
      label: "编辑分类名称与外观",
      key: "edit",
      disabled: cat.isSystem,
      icon: () => h(Edit3, { class: "w-4 h-4" }),
    },
  ];
  if (!cat.isSystem) {
    opts.push(
      { type: "divider", key: "d1" },
      {
        label: "删除此分类",
        key: "delete",
        icon: () => h(Trash2, { class: "w-4 h-4 text-rose-500" }),
      }
    );
  }
  return opts;
});

const currentTitle = computed(() => {
  if (libraryStore.selectedNav === "favorites") return "我的收藏";
  if (libraryStore.selectedNav === "recent") return "最近启动";
  if (libraryStore.selectedNav === "category") {
    const cat = libraryStore.categories.find(c => c.id === libraryStore.selectedCategoryId);
    return cat ? cat.name : "分类";
  }
  return "全部应用";
});

const countLabel = computed(() => {
  const shown = libraryStore.filteredSoftware.length;
  const total = libraryStore.softwareList.length;
  if (libraryStore.searchQuery.trim() && shown !== total) {
    return `${shown} / ${total}`;
  }
  return `共 ${shown} 个应用`;
});

const pinnedApps = computed(() => {
  const favs = libraryStore.softwareList.filter(s => s.isFavorite);
  const base =
    favs.length > 0
      ? [...favs].sort((a, b) => b.launchCount - a.launchCount).slice(0, 8)
      : [...libraryStore.softwareList]
          .sort((a, b) => b.launchCount - a.launchCount)
          .slice(0, 6);

  const order = settingsStore.settings.pinnedOrder || [];
  if (order.length === 0) return base;

  const rankMap = new Map<number, number>(order.map((id, idx) => [id, idx]));
  return [...base].sort((a, b) => {
    const ra = rankMap.has(a.id) ? rankMap.get(a.id)! : 10000;
    const rb = rankMap.has(b.id) ? rankMap.get(b.id)! : 10000;
    if (ra !== rb) return ra - rb;
    return b.launchCount - a.launchCount;
  });
});

function handleReorderPinned(fromId: number, toId: number) {
  const ids = pinnedApps.value.map(a => a.id);
  const fromIdx = ids.indexOf(fromId);
  const toIdx = ids.indexOf(toId);
  if (fromIdx === -1 || toIdx === -1) return;
  const [moved] = ids.splice(fromIdx, 1);
  ids.splice(toIdx, 0, moved);
  void settingsStore.saveSettings({ pinnedOrder: ids }).catch(() => {});
}

function openManualCommandPalette() {
  libraryStore.wasSummonedByHotkey = false;
  libraryStore.isCommandPaletteOpen = true;
}

function isCategoryActive(categoryId: number): boolean {
  return libraryStore.selectedNav === "category" && libraryStore.selectedCategoryId === categoryId;
}

function getPinnedIconSrc(app: Software): string | null {
  return resolveIconSrc(app.iconPath, app.iconCacheBust);
}

function hasPinnedIcon(app: Software): boolean {
  return !!getPinnedIconSrc(app) && !!app.iconPath && !brokenPinnedIcons.value.has(app.iconPath);
}

function markPinnedIconBroken(iconPath?: string | null) {
  if (!iconPath) return;
  const next = new Set(brokenPinnedIcons.value);
  next.add(iconPath);
  brokenPinnedIcons.value = next;
}

function getToneStyle(name: string) {
  const tone = getAvatarTone(name);
  return {
    backgroundColor: tone.bg,
    color: tone.fg,
  };
}

function handleSortChange(nextSort: SortBySetting) {
  libraryStore.sortBy = nextSort;
  void settingsStore.saveSettings({ sortBy: nextSort }).catch(() => {});
}

function setViewMode(mode: "Grid" | "List") {
  libraryStore.viewMode = mode;
  void settingsStore.saveSettings({ viewMode: mode }).catch(() => {});
}

function toggleThemeQuick() {
  const next = themeStore.isDark ? "Light" : "Dark";
  themeStore.applyTheme(next);
  void settingsStore.saveSettings({ theme: next }).catch(() => {});
}

async function launchPinned(app: Software) {
  const res = await libraryStore.launchSoftware(app.id, false);
  if (!res.success && res.message) {
    message.error(res.message);
  }
}

function openCategoryContextMenu(e: MouseEvent, cat: Category) {
  activeContextCat.value = cat;
  showCatMenu.value = false;
  nextTick(() => {
    catMenuX.value = e.clientX;
    catMenuY.value = e.clientY;
    showCatMenu.value = true;
  });
}

function handleCategoryMenuSelect(key: string | number) {
  showCatMenu.value = false;
  const cat = activeContextCat.value;
  if (!cat) return;
  if (key === "set-default") {
    void settingsStore
      .saveSettings({ defaultTab: `category:${cat.id}` })
      .then(() => {
        message.success(`已将 "${cat.name}" 设为默认标签页`);
      })
      .catch(err => {
        message.error(String(err));
      });
  } else if (key === "edit" && !cat.isSystem) {
    libraryStore.openEditCategoryModal(cat);
  } else if (key === "delete" && !cat.isSystem) {
    confirmDeleteCategory(cat.id, cat.name);
  }
}

function confirmDeleteCategory(id: number, name: string) {
  dialog.warning({
    title: "删除分类",
    content: `确定删除分类 "${name}" 吗？该分类下的应用将自动移至其他分类。`,
    positiveText: "确认删除",
    negativeText: "取消",
    onPositiveClick: async () => {
      const ok = await libraryStore.deleteCategory(id);
      if (ok) {
        message.success(`已删除分类 "${name}"`);
      } else {
        message.error("删除分类失败");
      }
    },
  });
}

function handleKeydown(e: KeyboardEvent) {
  if (
    libraryStore.isSettingsModalOpen ||
    libraryStore.isCommandPaletteOpen ||
    libraryStore.isAddEditModalOpen ||
    libraryStore.isScannerModalOpen ||
    libraryStore.isCategoryModalOpen
  ) {
    return;
  }

  if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "f") {
    e.preventDefault();
    searchInputRef.value?.focus();
    searchInputRef.value?.select();
  }
}

async function handleNativeDrop(paths: string[]) {
  if (!paths || paths.length === 0) return;

  const proposals = await libraryStore.inspectDroppedPaths(paths);
  if (proposals.length === 0) {
    message.warning("未识别到受支持的程序（支持 .exe / .lnk / .bat / .cmd 或软件目录）");
    return;
  }

  if (proposals.length === 1) {
    const p = proposals[0];
    libraryStore.editingSoftware = {
      id: 0,
      name: p.name,
      exePath: p.exePath,
      description: p.description || null,
      arguments: p.arguments || null,
      workingDirectory: p.workingDirectory || null,
      iconPath: p.iconPath || null,
      categoryId: p.suggestedCategoryId,
      categoryName: libraryStore.categories.find(c => c.id === p.suggestedCategoryId)?.name || "",
      isFavorite: false,
      launchCount: 0,
      lastLaunchedAt: null,
      sortOrder: libraryStore.softwareList.length + 1,
      runAsAdmin: false,
      singleInstance: true,
      tags: null,
      createdAt: "",
      updatedAt: "",
      isMissing: false,
      isRunning: false,
    };
    libraryStore.isAddEditModalOpen = true;
    return;
  }

  const candidates: SoftwareScanCandidate[] = proposals.map(p => ({
    name: p.name,
    exePath: p.exePath,
    iconPath: p.iconPath || null,
    suggestedCategoryId: p.suggestedCategoryId,
    description: p.description || null,
    selected: true,
  }));
  const count = await libraryStore.batchAddSoftware(candidates);
  message.success(`已成功批量导入 ${count} 个便携软件`);
}

onMounted(async () => {
  window.addEventListener("keydown", handleKeydown);

  if (!isTauri()) return;
  try {
    unlistenDragDrop = await getCurrentWebview().onDragDropEvent(event => {
      const payload = event.payload;
      if (payload.type === "enter" || payload.type === "over") {
        isDraggingFiles.value = true;
      } else if (payload.type === "leave") {
        isDraggingFiles.value = false;
      } else if (payload.type === "drop") {
        isDraggingFiles.value = false;
        void handleNativeDrop(payload.paths);
      }
    });
  } catch (err) {
    console.warn("Failed to attach native drag-drop listener:", err);
  }
});

onUnmounted(() => {
  window.removeEventListener("keydown", handleKeydown);
  if (unlistenDragDrop) {
    unlistenDragDrop();
    unlistenDragDrop = null;
  }
});
</script>

<style scoped>
.fade-enter-active,
.fade-leave-active {
  transition: opacity 140ms ease, transform 140ms ease;
}

.fade-enter-from {
  opacity: 0;
  transform: translateY(4px);
}

.fade-leave-to {
  opacity: 0;
  transform: translateY(-4px);
}
</style>
