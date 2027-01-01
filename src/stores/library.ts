import { defineStore } from "pinia";
import { ref, computed } from "vue";
import type {
  CardSizeSetting,
  Category,
  DroppedAppProposal,
  IconUpdate,
  LaunchResult,
  SettingsSectionKey,
  Software,
  SoftwareScanCandidate,
  SortBySetting,
  ViewModeSetting,
} from "@/types";
import { invoke, isTauri } from "@tauri-apps/api/core";
import PinyinMatch from "pinyin-match";
import { useSettingsStore } from "./settings";

const PREVIEW_CATEGORIES: Category[] = [
  { id: 1, name: "开发工具", icon: "Code", color: "#3b82f6", sortOrder: 1, isSystem: false },
  { id: 2, name: "系统工具", icon: "Wrench", color: "#10b981", sortOrder: 2, isSystem: false },
  { id: 3, name: "办公效率", icon: "Briefcase", color: "#8b5cf6", sortOrder: 3, isSystem: false },
  { id: 4, name: "网络工具", icon: "Globe", color: "#06b6d4", sortOrder: 4, isSystem: false },
  { id: 5, name: "多媒体", icon: "Play", color: "#ec4899", sortOrder: 5, isSystem: false },
  { id: 6, name: "其他", icon: "Box", color: "#6b7280", sortOrder: 99, isSystem: true },
];

const PREVIEW_SOFTWARE: Software[] = [
  {
    id: 1,
    name: "Visual Studio Code",
    exePath: "D:\\PortableApps\\VSCode\\Code.exe",
    description: "现代轻量级跨平台代码编辑器",
    categoryId: 1,
    categoryName: "开发工具",
    isFavorite: true,
    launchCount: 42,
    lastLaunchedAt: new Date(Date.now() - 3600000).toISOString(),
    sortOrder: 1,
    runAsAdmin: false,
    singleInstance: true,
    tags: "IDE, Editor, 开发, 微软",
    createdAt: new Date().toISOString(),
    updatedAt: new Date().toISOString(),
    isRunning: true,
  },
  {
    id: 2,
    name: "Everything 极速搜索",
    exePath: "D:\\PortableApps\\Everything\\Everything.exe",
    description: "Windows 秒级本地文件搜索引擎",
    categoryId: 2,
    categoryName: "系统工具",
    isFavorite: true,
    launchCount: 128,
    lastLaunchedAt: new Date(Date.now() - 7200000).toISOString(),
    sortOrder: 2,
    runAsAdmin: false,
    singleInstance: true,
    tags: "Search, 搜索, 文件",
    createdAt: new Date().toISOString(),
    updatedAt: new Date().toISOString(),
  },
  {
    id: 3,
    name: "Firefox Portable",
    exePath: "D:\\PortableApps\\Firefox\\firefox.exe",
    description: "注重隐私的便携网页浏览器",
    categoryId: 4,
    categoryName: "网络工具",
    isFavorite: true,
    launchCount: 64,
    lastLaunchedAt: new Date(Date.now() - 9400000).toISOString(),
    sortOrder: 3,
    runAsAdmin: false,
    singleInstance: true,
    tags: "Browser, 浏览器",
    createdAt: new Date().toISOString(),
    updatedAt: new Date().toISOString(),
  },
  {
    id: 4,
    name: "7-Zip Portable",
    exePath: "D:\\PortableApps\\7-Zip\\7zFM.exe",
    description: "高压缩比开源归档管理器",
    categoryId: 2,
    categoryName: "系统工具",
    isFavorite: false,
    launchCount: 19,
    lastLaunchedAt: new Date(Date.now() - 18000000).toISOString(),
    sortOrder: 4,
    runAsAdmin: false,
    singleInstance: true,
    tags: "Archive, 解压, zip",
    createdAt: new Date().toISOString(),
    updatedAt: new Date().toISOString(),
  },
];

export const useLibraryStore = defineStore("library", () => {
  const categories = ref<Category[]>([]);
  const softwareList = ref<Software[]>([]);

  const selectedNav = ref<"all" | "recent" | "favorites" | "category">("all");
  const selectedCategoryId = ref<number | null>(null);
  const searchQuery = ref("");
  const viewMode = ref<ViewModeSetting>("Grid");
  const cardSize = ref<CardSizeSetting>("Medium");
  const sortBy = ref<SortBySetting>("Custom");

  const isCommandPaletteOpen = ref(false);
  const wasSummonedByHotkey = ref(false);
  const isAddEditModalOpen = ref(false);
  const editingSoftware = ref<Software | null>(null);
  const isScannerModalOpen = ref(false);
  const isCategoryModalOpen = ref(false);
  const editingCategory = ref<Category | null>(null);
  const isSettingsModalOpen = ref(false);
  const settingsInitialSection = ref<SettingsSectionKey>("appearance");
  const isNative = ref(isTauri());

  async function loadFromBackend() {
    if (!isTauri()) {
      isNative.value = false;
      categories.value = [...PREVIEW_CATEGORIES];
      softwareList.value = [...PREVIEW_SOFTWARE];
      return;
    }

    isNative.value = true;
    try {
      const [cats, software] = await Promise.all([
        invoke<Category[]>("get_categories"),
        invoke<Software[]>("get_all_software"),
      ]);
      categories.value = Array.isArray(cats) ? cats : [];
      softwareList.value = Array.isArray(software) ? software : [];
      void refreshMissingIcons();
    } catch (err) {
      console.error("Failed to load library from backend:", err);
    }
  }

  async function refreshRunningStatus() {
    if (!isNative.value || softwareList.value.length === 0 || document.hidden) return;
    try {
      const runningIds = await invoke<number[]>("get_running_software_ids");
      const activeSet = new Set(runningIds);
      for (const item of softwareList.value) {
        const nextRunning = activeSet.has(item.id);
        if (item.isRunning !== nextRunning) {
          item.isRunning = nextRunning;
        }
      }
    } catch {
      // Ignore snapshot polling errors quietly
    }
  }

  async function refreshMissingIcons(): Promise<number> {
    if (!isNative.value) return 0;
    try {
      const updates = await invoke<IconUpdate[]>("refresh_missing_icons");
      if (!Array.isArray(updates) || updates.length === 0) return 0;

      const byId = new Map<number, string>(updates.map(u => [u.id, u.iconPath]));
      const now = Date.now();
      softwareList.value = softwareList.value.map(item => {
        const iconPath = byId.get(item.id);
        return iconPath ? { ...item, iconPath, iconCacheBust: now } : item;
      });
      return updates.length;
    } catch (err) {
      console.warn("Failed to refresh missing icons:", err);
      return 0;
    }
  }

  async function reextractIcon(id: number): Promise<boolean> {
    const item = softwareList.value.find(s => s.id === id);
    if (!item || !isNative.value) return false;
    try {
      const newIcon = await invoke<string | null>("reextract_software_icon", {
        id: item.id,
        exePath: item.exePath,
      });
      if (newIcon) {
        item.iconPath = newIcon;
        item.iconCacheBust = Date.now();
        return true;
      }
      return false;
    } catch (err) {
      console.warn("Failed to re-extract icon:", err);
      return false;
    }
  }

  async function relocateSoftwareExe(software: Software): Promise<boolean> {
    if (!isNative.value) return false;
    try {
      const selected = await invoke<string | null>("pick_executable_file");
      if (!selected) return false;
      const lastSlash = Math.max(selected.lastIndexOf("\\"), selected.lastIndexOf("/"));
      const workingDir = lastSlash > 0 ? selected.slice(0, lastSlash) : software.workingDirectory;
      const updatedPayload: Software = {
        ...software,
        exePath: selected,
        workingDirectory: workingDir || null,
        iconPath: null, // Trigger fresh extraction
      };
      const ok = await updateSoftware(updatedPayload);
      if (ok) {
        const idx = softwareList.value.findIndex(s => s.id === software.id);
        if (idx !== -1) {
          softwareList.value[idx].iconCacheBust = Date.now();
        }
      }
      return ok;
    } catch {
      return false;
    }
  }

  async function inspectDroppedPaths(paths: string[]): Promise<DroppedAppProposal[]> {
    if (!isNative.value || paths.length === 0) return [];
    const defaultCategoryId = selectedCategoryId.value || (categories.value[0]?.id || 1);
    try {
      return await invoke<DroppedAppProposal[]>("inspect_dropped_paths", {
        paths,
        defaultCategoryId,
      });
    } catch (err) {
      console.error("Failed to inspect dropped paths:", err);
      return [];
    }
  }

  const categoryCounts = computed(() => {
    const map = new Map<number, number>();
    for (const item of softwareList.value) {
      map.set(item.categoryId, (map.get(item.categoryId) || 0) + 1);
    }
    return map;
  });

  const favoritesCount = computed(() => softwareList.value.filter(s => s.isFavorite).length);
  const recentCount = computed(() => softwareList.value.filter(s => !!s.lastLaunchedAt).length);

  const canDragSort = computed(
    () => selectedNav.value !== "recent" && !searchQuery.value.trim()
  );

  const canCustomDragSort = computed(
    () =>
      sortBy.value === "Custom" &&
      selectedNav.value !== "recent" &&
      !searchQuery.value.trim()
  );

  const filteredSoftware = computed(() => {
    let items = [...softwareList.value];

    if (selectedNav.value === "favorites") {
      items = items.filter(s => s.isFavorite);
    } else if (selectedNav.value === "recent") {
      items = items.filter(s => !!s.lastLaunchedAt);
    } else if (selectedNav.value === "category" && selectedCategoryId.value) {
      items = items.filter(s => s.categoryId === selectedCategoryId.value);
    }

    const q = searchQuery.value.trim().toLowerCase();
    if (q) {
      items = items.filter(s => {
        const nameMatch = s.name.toLowerCase().includes(q) || PinyinMatch.match(s.name, q) !== false;
        const tagMatch = (s.tags || "").toLowerCase().includes(q);
        const descMatch = (s.description || "").toLowerCase().includes(q);
        return nameMatch || tagMatch || descMatch;
      });
    }

    if (selectedNav.value === "recent" && sortBy.value === "Custom") {
      items.sort(
        (a, b) =>
          new Date(b.lastLaunchedAt || 0).getTime() - new Date(a.lastLaunchedAt || 0).getTime()
      );
    } else if (sortBy.value === "Name") {
      items.sort((a, b) => a.name.localeCompare(b.name, "zh-CN"));
    } else if (sortBy.value === "LaunchCount") {
      items.sort((a, b) => b.launchCount - a.launchCount);
    } else if (sortBy.value === "LastLaunchedAt") {
      items.sort(
        (a, b) =>
          new Date(b.lastLaunchedAt || 0).getTime() - new Date(a.lastLaunchedAt || 0).getTime()
      );
    } else {
      items.sort((a, b) => a.sortOrder - b.sortOrder || a.id - b.id);
    }

    return items;
  });

  async function toggleFavorite(id: number): Promise<boolean> {
    const item = softwareList.value.find(s => s.id === id);
    if (!item) return false;

    const prev = item.isFavorite;
    item.isFavorite = !prev;

    if (!isNative.value) return item.isFavorite;

    try {
      const updated = await invoke<boolean>("toggle_favorite", { id });
      item.isFavorite = updated;
      return updated;
    } catch (err) {
      item.isFavorite = prev;
      console.error("Failed to toggle favorite:", err);
      return prev;
    }
  }

  async function launchSoftware(
    id: number,
    forceAdmin = false,
    _fromQuickPalette = false
  ): Promise<LaunchResult> {
    const item = softwareList.value.find(s => s.id === id);
    if (!item) {
      return { success: false, message: "未找到对应应用" };
    }

    const settingsStore = useSettingsStore();
    const prevCount = item.launchCount;
    const prevLastLaunchedAt = item.lastLaunchedAt;
    const prevRunning = item.isRunning;

    item.launchCount++;
    item.lastLaunchedAt = new Date().toISOString();
    item.isRunning = true;

    if (!isNative.value) {
      return { success: true };
    }

    try {
      const res = await invoke<LaunchResult>("launch_software", { software: item, forceAdmin });
      if (!res.success) {
        item.launchCount = prevCount;
        item.lastLaunchedAt = prevLastLaunchedAt;
        item.isRunning = prevRunning;
        return res;
      }

      const shouldHideFromHotkey =
        wasSummonedByHotkey.value && settingsStore.settings.hideAfterHotkeyLaunch;
      const shouldHideAlways = settingsStore.settings.hideAfterLaunch;

      if (shouldHideFromHotkey || shouldHideAlways) {
        wasSummonedByHotkey.value = false;
        void invoke("hide_main_window").catch(() => {});
      } else {
        // Schedule a real process verification shortly after launch
        window.setTimeout(() => {
          void refreshRunningStatus();
        }, 2200);
      }

      return res;
    } catch (err) {
      item.launchCount = prevCount;
      item.lastLaunchedAt = prevLastLaunchedAt;
      item.isRunning = prevRunning;
      const message = err instanceof Error ? err.message : String(err);
      console.warn("启动调用失败:", err);
      return { success: false, message: `启动失败: ${message}` };
    }
  }

  async function reorderSoftware(draggedId: number, targetId: number): Promise<boolean> {
    if (draggedId === targetId) return false;

    const settingsStore = useSettingsStore();
    const switchedToCustom = sortBy.value !== "Custom";

    // Build full ordering: if currently sorted by Name/LaunchCount/etc., freeze current visual order first
    let ordered: Software[];
    if (switchedToCustom) {
      const visible = filteredSoftware.value;
      const visibleIds = new Set(visible.map(s => s.id));
      const rest = softwareList.value
        .filter(s => !visibleIds.has(s.id))
        .sort((a, b) => a.sortOrder - b.sortOrder || a.id - b.id);
      ordered = [...visible, ...rest];
      sortBy.value = "Custom";
      void settingsStore.saveSettings({ sortBy: "Custom" }).catch(() => {});
    } else {
      ordered = [...softwareList.value].sort(
        (a, b) => a.sortOrder - b.sortOrder || a.id - b.id
      );
    }

    const fromIdx = ordered.findIndex(s => s.id === draggedId);
    const toIdx = ordered.findIndex(s => s.id === targetId);
    if (fromIdx === -1 || toIdx === -1) return false;

    const [moved] = ordered.splice(fromIdx, 1);
    ordered.splice(toIdx, 0, moved);

    ordered.forEach((item, index) => {
      item.sortOrder = index + 1;
    });
    softwareList.value = [...ordered];

    if (isNative.value) {
      try {
        await invoke("update_software_sort_orders", {
          orderedIds: ordered.map(s => s.id),
        });
      } catch (err) {
        console.error("Failed to persist software sort order:", err);
      }
    }
    return switchedToCustom;
  }

  async function reorderCategories(draggedId: number, targetId: number) {
    if (draggedId === targetId) return;
    const ordered = [...categories.value].sort(
      (a, b) => a.sortOrder - b.sortOrder || a.id - b.id
    );
    const fromIdx = ordered.findIndex(c => c.id === draggedId);
    const toIdx = ordered.findIndex(c => c.id === targetId);
    if (fromIdx === -1 || toIdx === -1) return;

    const [moved] = ordered.splice(fromIdx, 1);
    ordered.splice(toIdx, 0, moved);

    ordered.forEach((cat, index) => {
      cat.sortOrder = index + 1;
    });
    categories.value = [...ordered];

    if (isNative.value) {
      try {
        await invoke("update_category_sort_orders", {
          orderedIds: ordered.map(c => c.id),
        });
      } catch (err) {
        console.error("Failed to persist category sort order:", err);
      }
    }
  }

  async function deleteSoftware(id: number) {
    const index = softwareList.value.findIndex(s => s.id === id);
    if (index === -1) return;

    const [removed] = softwareList.value.splice(index, 1);
    if (!isNative.value) return;

    try {
      await invoke("delete_software", { id });
    } catch (err) {
      softwareList.value.splice(index, 0, removed);
      console.error("Failed to delete software:", err);
    }
  }

  async function scanDirectory(
    dirPath: string,
    defaultCategoryId: number
  ): Promise<SoftwareScanCandidate[]> {
    if (!isNative.value) return [];
    try {
      return await invoke<SoftwareScanCandidate[]>("scan_directory", {
        dirPath,
        defaultCategoryId,
      });
    } catch {
      return [];
    }
  }

  async function addSoftware(payload: Partial<Software>): Promise<Software | null> {
    const newSoftware: Software = {
      id: 0,
      name: payload.name || "未命名应用",
      exePath: payload.exePath || "",
      description: payload.description || null,
      arguments: payload.arguments || null,
      workingDirectory: payload.workingDirectory || null,
      iconPath: payload.iconPath || null,
      categoryId: payload.categoryId || (categories.value[0]?.id || 1),
      categoryName: categories.value.find(c => c.id === payload.categoryId)?.name || "其他",
      isFavorite: payload.isFavorite || false,
      launchCount: 0,
      lastLaunchedAt: null,
      sortOrder: softwareList.value.length + 1,
      runAsAdmin: payload.runAsAdmin || false,
      singleInstance: payload.singleInstance !== false,
      tags: payload.tags || null,
      createdAt: new Date().toISOString(),
      updatedAt: new Date().toISOString(),
      isMissing: false,
      isRunning: false,
    };

    if (!isNative.value) {
      newSoftware.id = Date.now();
      softwareList.value.push(newSoftware);
      return newSoftware;
    }

    try {
      const created = await invoke<Software>("add_software", { software: newSoftware });
      softwareList.value.push(created);
      return created;
    } catch (e) {
      console.error("Failed to add software:", e);
      return null;
    }
  }

  async function updateSoftware(software: Software): Promise<boolean> {
    if (!isNative.value) {
      const idx = softwareList.value.findIndex(s => s.id === software.id);
      if (idx !== -1) {
        softwareList.value[idx] = { ...software, updatedAt: new Date().toISOString() };
      }
      return true;
    }

    try {
      const updated = await invoke<Software>("update_software", { software });
      const idx = softwareList.value.findIndex(s => s.id === software.id);
      if (idx !== -1) {
        softwareList.value[idx] = {
          ...updated,
          iconCacheBust: Date.now(),
        };
      }
      return true;
    } catch (e) {
      console.error("Failed to update software:", e);
      return false;
    }
  }

  async function addCategory(payload: Partial<Category>): Promise<Category | null> {
    const newCat: Category = {
      id: 0,
      name: payload.name || "新分类",
      icon: payload.icon || "Folder",
      color: payload.color || "#6864f5",
      sortOrder: categories.value.length + 1,
      isSystem: false,
      createdAt: new Date().toISOString(),
      updatedAt: new Date().toISOString(),
    };

    if (!isNative.value) {
      newCat.id = Date.now();
      categories.value.push(newCat);
      return newCat;
    }

    try {
      const created = await invoke<Category>("add_category", { category: newCat });
      categories.value.push(created);
      return created;
    } catch (e) {
      console.error("Failed to add category:", e);
      return null;
    }
  }

  async function updateCategory(category: Category): Promise<boolean> {
    if (!isNative.value) {
      const idx = categories.value.findIndex(c => c.id === category.id);
      if (idx !== -1) {
        categories.value[idx] = { ...category, updatedAt: new Date().toISOString() };
      }
      softwareList.value = softwareList.value.map(s =>
        s.categoryId === category.id ? { ...s, categoryName: category.name } : s
      );
      return true;
    }

    try {
      const saved = await invoke<Category>("update_category", { category });
      const idx = categories.value.findIndex(c => c.id === category.id);
      if (idx !== -1) {
        categories.value[idx] = saved;
      }
      softwareList.value = softwareList.value.map(s =>
        s.categoryId === saved.id ? { ...s, categoryName: saved.name } : s
      );
      return true;
    } catch (e) {
      console.error("Failed to update category:", e);
      return false;
    }
  }

  async function deleteCategory(id: number): Promise<boolean> {
    const cat = categories.value.find(c => c.id === id);
    if (!cat || cat.isSystem) return false;

    const fallbackCat =
      categories.value.find(c => c.id !== id && c.isSystem) ||
      categories.value.find(c => c.id !== id);

    const settingsStore = useSettingsStore();
    const resetDefaultTabIfNeeded = () => {
      if (settingsStore.settings.defaultTab === `category:${id}`) {
        void settingsStore.saveSettings({ defaultTab: "all" }).catch(() => {});
      }
    };

    if (!isNative.value) {
      categories.value = categories.value.filter(c => c.id !== id);
      if (fallbackCat) {
        softwareList.value = softwareList.value.map(s =>
          s.categoryId === id
            ? { ...s, categoryId: fallbackCat.id, categoryName: fallbackCat.name }
            : s
        );
      }
      if (selectedNav.value === "category" && selectedCategoryId.value === id) {
        selectNav("all");
      }
      resetDefaultTabIfNeeded();
      return true;
    }

    try {
      await invoke("delete_category", { id });
      await loadFromBackend();
      if (selectedNav.value === "category" && selectedCategoryId.value === id) {
        selectNav("all");
      }
      resetDefaultTabIfNeeded();
      return true;
    } catch (e) {
      console.error("Failed to delete category:", e);
      return false;
    }
  }

  async function batchAddSoftware(candidates: SoftwareScanCandidate[]): Promise<number> {
    if (!isNative.value) return 0;
    try {
      const count = await invoke<number>("batch_add_software", { candidates });
      await loadFromBackend();
      return count;
    } catch (e) {
      console.error("Failed to batch add software:", e);
      return 0;
    }
  }

  async function openFolder(path: string) {
    if (!isNative.value) return;
    try {
      await invoke("open_folder", { path });
    } catch (err) {
      console.warn("Failed to open folder:", err);
    }
  }

  function openAddModal() {
    editingSoftware.value = null;
    isAddEditModalOpen.value = true;
  }

  function openEditModal(software: Software) {
    editingSoftware.value = { ...software };
    isAddEditModalOpen.value = true;
  }

  function openAddCategoryModal() {
    editingCategory.value = null;
    isCategoryModalOpen.value = true;
  }

  function openEditCategoryModal(category: Category) {
    editingCategory.value = { ...category };
    isCategoryModalOpen.value = true;
  }

  function openSettings(section?: SettingsSectionKey) {
    if (section) {
      settingsInitialSection.value = section;
    }
    isSettingsModalOpen.value = true;
  }

  function selectNav(nav: "all" | "recent" | "favorites") {
    selectedNav.value = nav;
    selectedCategoryId.value = null;
  }

  function selectCategory(categoryId: number) {
    selectedNav.value = "category";
    selectedCategoryId.value = categoryId;
  }

  function applyTabKey(tabKey?: string | null) {
    const key = (tabKey || "all").trim();
    if (key === "favorites") {
      selectNav("favorites");
      return;
    }
    if (key === "recent") {
      selectNav("recent");
      return;
    }
    if (key.startsWith("category:")) {
      const parsedId = Number(key.slice("category:".length));
      if (Number.isInteger(parsedId) && categories.value.some(c => c.id === parsedId)) {
        selectCategory(parsedId);
        return;
      }
    }
    selectNav("all");
  }

  return {
    categories,
    softwareList,
    selectedNav,
    selectedCategoryId,
    searchQuery,
    viewMode,
    cardSize,
    sortBy,
    isCommandPaletteOpen,
    wasSummonedByHotkey,
    isAddEditModalOpen,
    editingSoftware,
    isScannerModalOpen,
    isCategoryModalOpen,
    editingCategory,
    isSettingsModalOpen,
    settingsInitialSection,
    isNative,
    categoryCounts,
    favoritesCount,
    recentCount,
    canDragSort,
    canCustomDragSort,
    filteredSoftware,
    loadFromBackend,
    refreshRunningStatus,
    refreshMissingIcons,
    reextractIcon,
    relocateSoftwareExe,
    inspectDroppedPaths,
    toggleFavorite,
    launchSoftware,
    reorderSoftware,
    reorderCategories,
    deleteSoftware,
    addSoftware,
    updateSoftware,
    addCategory,
    updateCategory,
    deleteCategory,
    scanDirectory,
    batchAddSoftware,
    openFolder,
    openAddModal,
    openEditModal,
    openAddCategoryModal,
    openEditCategoryModal,
    openSettings,
    selectNav,
    selectCategory,
    applyTabKey,
  };
});
