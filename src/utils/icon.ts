import { convertFileSrc } from "@tauri-apps/api/core";

const PASSTHROUGH_PREFIXES = ["http://", "https://", "data:", "asset:", "blob:"];

/**
 * Converts a local filesystem icon path into a WebView-loadable Tauri asset URL.
 */
export function resolveIconSrc(iconPath?: string | null, cacheBust?: number): string | null {
  if (!iconPath) return null;
  const trimmed = iconPath.trim();
  if (!trimmed) return null;

  const lower = trimmed.toLowerCase();
  if (PASSTHROUGH_PREFIXES.some(prefix => lower.startsWith(prefix))) {
    return trimmed;
  }

  const base = convertFileSrc(trimmed);
  if (cacheBust) {
    return `${base}${base.includes("?") ? "&" : "?"}v=${cacheBust}`;
  }
  return base;
}

export interface AvatarTone {
  bg: string;
  fg: string;
  border: string;
}

const AVATAR_TONES: AvatarTone[] = [
  {
    bg: "color-mix(in srgb, #0078d4 14%, transparent)",
    fg: "light-dark(#0063b1, #60b0ff)",
    border: "color-mix(in srgb, #0078d4 22%, transparent)",
  },
  {
    bg: "color-mix(in srgb, #10b981 14%, transparent)",
    fg: "light-dark(#047857, #34d399)",
    border: "color-mix(in srgb, #10b981 22%, transparent)",
  },
  {
    bg: "color-mix(in srgb, #8b5cf6 14%, transparent)",
    fg: "light-dark(#6d28d9, #a78bfa)",
    border: "color-mix(in srgb, #8b5cf6 22%, transparent)",
  },
  {
    bg: "color-mix(in srgb, #f59e0b 15%, transparent)",
    fg: "light-dark(#b45309, #fbbf24)",
    border: "color-mix(in srgb, #f59e0b 24%, transparent)",
  },
  {
    bg: "color-mix(in srgb, #06b6d4 14%, transparent)",
    fg: "light-dark(#0e7490, #22d3ee)",
    border: "color-mix(in srgb, #06b6d4 22%, transparent)",
  },
  {
    bg: "color-mix(in srgb, #e11d48 13%, transparent)",
    fg: "light-dark(#be123c, #fb7185)",
    border: "color-mix(in srgb, #e11d48 22%, transparent)",
  },
];

/**
 * Deterministic tinted Fluent avatar palette based on app name.
 */
export function getAvatarTone(name: string): AvatarTone {
  let hash = 0;
  for (let i = 0; i < name.length; i++) {
    hash = (hash * 31 + name.charCodeAt(i)) >>> 0;
  }
  return AVATAR_TONES[hash % AVATAR_TONES.length];
}

/**
 * Extracts a concise executable filename from a full path.
 */
export function getExeFileName(exePath?: string | null): string {
  if (!exePath) return "";
  const normalized = exePath.replace(/\\/g, "/");
  const parts = normalized.split("/").filter(Boolean);
  if (parts.length === 0) return exePath;
  return parts[parts.length - 1];
}
