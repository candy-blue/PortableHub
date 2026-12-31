import type { Component } from "vue";
import {
  Box,
  Briefcase,
  Code,
  Cpu,
  Database,
  Folder,
  Gamepad2,
  Globe,
  Layers,
  Palette,
  Play,
  Shield,
  Terminal,
  Wrench,
} from "@lucide/vue";

export interface CategoryIconPreset {
  key: string;
  label: string;
  component: Component;
}

export const CATEGORY_ICON_PRESETS: CategoryIconPreset[] = [
  { key: "Folder", label: "文件夹", component: Folder },
  { key: "Code", label: "开发", component: Code },
  { key: "Wrench", label: "工具", component: Wrench },
  { key: "Globe", label: "网络", component: Globe },
  { key: "Play", label: "多媒体", component: Play },
  { key: "Palette", label: "设计", component: Palette },
  { key: "Briefcase", label: "办公", component: Briefcase },
  { key: "Terminal", label: "终端", component: Terminal },
  { key: "Database", label: "数据库", component: Database },
  { key: "Shield", label: "安全", component: Shield },
  { key: "Gamepad2", label: "游戏", component: Gamepad2 },
  { key: "Cpu", label: "硬件", component: Cpu },
  { key: "Layers", label: "效率", component: Layers },
  { key: "Box", label: "其他", component: Box },
];

const ICON_MAP = new Map<string, Component>(
  CATEGORY_ICON_PRESETS.map(item => [item.key.toLowerCase(), item.component])
);
ICON_MAP.set("apps24", Box);

export function resolveCategoryIcon(iconName?: string | null): Component {
  if (!iconName) return Folder;
  return ICON_MAP.get(iconName.trim().toLowerCase()) || Folder;
}
