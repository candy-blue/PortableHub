<template>
  <div class="flex-1 flex min-h-0 overflow-hidden bg-transparent">
    <!-- Unified Left Settings Sidebar (No redundant top header bar) -->
    <aside class="w-[224px] p-3.5 bg-[var(--bg-chrome)] glass-chrome border-r border-[var(--border-subtle)] flex flex-col shrink-0">
      <!-- Back Button + Brand Mark -->
      <button
        type="button"
        @click="handleBack"
        class="w-full h-9.5 px-3 rounded-xl bg-[var(--bg-surface)] hover:bg-[var(--bg-surface-hover)] border border-[var(--border-subtle)] shadow-[var(--shadow-sm)] text-[14px] font-medium text-[var(--text-primary)] inline-flex items-center gap-2 transition-quick cursor-pointer focus:outline-none focus-visible:ring-2 focus-visible:ring-[var(--accent)]"
      >
        <ArrowLeft class="w-4 h-4 text-[var(--text-secondary)] shrink-0" aria-hidden="true" />
        <span>返回应用库</span>
      </button>

      <div class="flex items-center gap-2 px-2.5 pt-4 pb-2">
        <img :src="appLogo" alt="PortableHub" class="w-5.5 h-5.5 rounded-md object-contain shrink-0" />
        <span class="text-[13.5px] font-semibold text-[var(--text-secondary)]">设置中心</span>
      </div>

      <!-- Grouped Navigation -->
      <nav class="app-scroll flex-1 overflow-y-auto space-y-4 mt-1 pr-0.5" aria-label="设置分类">
        <div
          v-for="group in navGroups"
          :key="group.title"
          class="space-y-1"
        >
          <div class="px-3 pb-0.5 text-[11.5px] font-semibold tracking-wide text-[var(--text-tertiary)]">
            {{ group.title }}
          </div>
          <button
            v-for="item in group.items"
            :key="item.key"
            type="button"
            @click="selectSection(item.key)"
            class="relative w-full h-9.5 px-3 rounded-xl flex items-center gap-2.5 text-[14px] transition-quick cursor-pointer focus:outline-none focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-[var(--accent)]"
            :class="activeSection === item.key
              ? 'bg-[var(--accent-soft)] text-[var(--accent-strong)] font-semibold'
              : 'text-[var(--text-secondary)] hover:bg-[var(--bg-pill)] hover:text-[var(--text-primary)] font-medium'"
          >
            <span
              v-if="activeSection === item.key"
              class="absolute left-0 top-1/2 -translate-y-1/2 w-[3.5px] h-5 rounded-full bg-[var(--accent)]"
            ></span>
            <component :is="item.icon" class="w-4 h-4 shrink-0" aria-hidden="true" />
            <span>{{ item.label }}</span>
            <span
              v-if="item.key === 'data' && (storageStats?.missingPathsCount || 0) > 0"
              class="ml-auto px-1.5 py-0.5 rounded-full text-[11px] font-semibold bg-[var(--status-missing-bg)] text-[var(--status-missing)] tabular-nums"
            >
              {{ storageStats?.missingPathsCount }}
            </span>
            <span
              v-if="item.key === 'about' && settingsStore.hasVisibleUpdate"
              class="ml-auto px-1.5 py-0.5 rounded-full text-[10.5px] font-semibold bg-[var(--accent)] text-white"
            >
              NEW
            </span>
          </button>
        </div>
      </nav>

      <!-- Subtle Version Footer -->
      <div class="px-3 pt-3 mt-2 border-t border-[var(--border-subtle)] text-[11.5px] font-mono text-[var(--text-tertiary)]">
        PortableHub v{{ appVersion }}
      </div>
    </aside>

    <!-- Main Centered Content Scroll Area -->
    <main class="app-scroll flex-1 overflow-y-auto px-8 py-6">
      <div class="max-w-[820px] mx-auto pb-12">
        <Transition name="settings-tab" mode="out-in" :css="settingsStore.settings.enableAnimations">
          <div :key="activeSection" class="space-y-5">
            <!-- 1. 外观 -->
        <template v-if="activeSection === 'appearance'">
          <div class="space-y-1">
            <h1 class="text-[22px] font-bold tracking-tight text-[var(--text-primary)]">外观</h1>
            <p class="text-[13.5px] text-[var(--text-secondary)]">
              自定义主题模式、界面质感风格、主题色与卡片密度，所有改动即时生效并自动保存。
            </p>
          </div>

          <!-- Top Full-Width Live Preview Banner -->
          <section class="p-4 rounded-[var(--surface-radius-panel)] bg-[var(--bg-surface)] glass-surface border border-[var(--border-subtle)] shadow-[var(--shadow-card)] space-y-3">
            <div class="flex items-center justify-between gap-3 flex-wrap">
              <div class="flex items-center gap-2 min-w-0">
                <span class="text-[13.5px] font-semibold text-[var(--text-primary)] shrink-0">实时效果预览</span>
                <span class="px-2 py-0.5 rounded-full text-[11.5px] font-medium bg-[var(--bg-pill)] text-[var(--text-secondary)] shrink-0">
                  {{ currentThemeLabel }} · {{ currentSurfaceLabel }}
                </span>
              </div>
              <span class="px-3 py-1 rounded-[var(--surface-radius-btn)] bg-[var(--accent)] text-white text-[12px] font-semibold shadow-[0_2px_8px_-2px_var(--accent-glow)] shrink-0">
                主按钮样式
              </span>
            </div>

            <div
              class="p-3 rounded-xl bg-[var(--bg-canvas)] border border-[var(--border-subtle)] space-y-2.5"
              style="background-image: var(--canvas-bg-image);"
            >
              <!-- 3-Column Real Horizontal App Cards -->
              <div class="grid grid-cols-3 gap-2.5">
                <div
                  v-for="(item, idx) in livePreviewApps"
                  :key="item.name"
                  class="relative px-3 rounded-[var(--surface-radius-card)] border border-[var(--border-subtle)] bg-[var(--bg-surface)] glass-surface shadow-[var(--shadow-card)] flex items-center gap-2.5 transition-quick min-w-0 overflow-hidden"
                  :class="previewDensityPadding"
                >
                  <div
                    class="rounded-[var(--surface-radius-well)] flex items-center justify-center shrink-0 overflow-hidden"
                    :class="item.iconSrc ? 'p-1 border border-[var(--border-subtle)]' : 'border font-bold'"
                    :style="{
                      width: `${Math.round(settingsStore.settings.iconSize * 0.78)}px`,
                      height: `${Math.round(settingsStore.settings.iconSize * 0.78)}px`,
                      fontSize: '11.5px',
                      ...(item.iconSrc
                        ? { backgroundImage: 'var(--icon-well-bg)' }
                        : {
                            backgroundColor: getAvatarTone(item.name).bg,
                            color: getAvatarTone(item.name).fg,
                            borderColor: getAvatarTone(item.name).border,
                          }),
                    }"
                  >
                    <img
                      v-if="item.iconSrc"
                      :src="item.iconSrc"
                      alt=""
                      class="w-full h-full object-contain"
                    />
                    <span v-else>{{ item.short }}</span>
                  </div>

                  <div class="min-w-0 flex-1">
                    <div class="text-[14.5px] font-semibold text-[var(--text-primary)] truncate">
                      {{ item.name }}
                    </div>
                    <div
                      v-if="settingsStore.settings.showCategory"
                      class="text-[12.5px] text-[var(--text-secondary)] truncate"
                    >
                      {{ item.cat }}
                    </div>
                  </div>

                  <Star
                    class="w-3.5 h-3.5 shrink-0"
                    :class="idx < 2 ? 'text-[var(--accent)] fill-[var(--accent)]' : 'text-[var(--text-tertiary)]'"
                    aria-hidden="true"
                  />
                </div>
              </div>

              <!-- Mixed CJK / Latin / Numeric Specimen Line -->
              <div class="pt-2 border-t border-[var(--border-subtle)] flex items-center justify-between gap-4 text-[12.5px] text-[var(--text-secondary)]">
                <span class="truncate">Google Sans · PortableHub 2.0 · 便携软件中心 · 1234567890</span>
                <span class="shrink-0 text-[12px] text-[var(--text-tertiary)]">Ctrl + Alt + Space</span>
              </div>
            </div>
          </section>

          <!-- Surface Style Selector Card -->
          <section class="p-5 rounded-[var(--surface-radius-panel)] bg-[var(--bg-surface)] glass-surface border border-[var(--border-subtle)] shadow-[var(--shadow-card)] space-y-3.5">
            <div>
              <h2 class="text-[15.5px] font-semibold text-[var(--text-primary)]">界面质感风格</h2>
              <p class="text-[13px] text-[var(--text-secondary)] mt-0.5">
                在经典纯净、柔雾微光、雾面玻璃与锐利高效之间切换不同的圆角、边框与光影层次。
              </p>
            </div>

            <div class="grid grid-cols-1 sm:grid-cols-2 gap-3">
              <button
                v-for="styleOpt in SURFACE_STYLE_PRESETS"
                :key="styleOpt.value"
                type="button"
                @click="handleSurfaceStyleChange(styleOpt.value)"
                class="p-3.5 rounded-xl border text-left transition-quick cursor-pointer flex flex-col gap-2.5 focus:outline-none focus-visible:ring-2 focus-visible:ring-[var(--accent)]"
                :class="currentSurfaceStyle === styleOpt.value
                  ? 'border-[var(--accent)] bg-[var(--accent-soft)] shadow-[0_0_0_1px_var(--accent)]'
                  : 'border-[var(--border-subtle)] bg-[var(--bg-canvas)] hover:border-[var(--border-strong)] hover:bg-[var(--bg-surface-hover)]'"
              >
                <!-- Mini Visual Swatch -->
                <div
                  class="relative w-full h-14 p-2 border overflow-hidden flex items-center gap-1.5"
                  :class="[
                    styleOpt.value === 'Aura'
                      ? 'rounded-xl border-[var(--border-subtle)] bg-[var(--bg-surface)]'
                      : styleOpt.value === 'Glass'
                        ? 'rounded-xl border-white/60 dark:border-white/18 bg-[#eaeef8] dark:bg-[#0f1320]'
                        : styleOpt.value === 'Crisp'
                          ? 'rounded-md border-[var(--border-strong)] bg-[var(--bg-surface)]'
                          : 'rounded-lg border-[var(--border-subtle)] bg-[var(--bg-surface)] shadow-[var(--shadow-sm)]',
                  ]"
                  :style="styleOpt.value === 'Aura'
                    ? { backgroundImage: 'radial-gradient(ellipse 90% 90% at 15% 0%, var(--accent-tint-chrome) 0%, transparent 70%), radial-gradient(ellipse 80% 80% at 95% 100%, var(--accent-tint-canvas) 0%, transparent 70%)' }
                    : undefined"
                >
                  <!-- Colorful blurred orbs behind frosted mini-cards for Glass swatch -->
                  <template v-if="styleOpt.value === 'Glass'">
                    <span class="pointer-events-none absolute -top-2 -left-1 w-12 h-12 rounded-full bg-[var(--accent)]/45 blur-md"></span>
                    <span class="pointer-events-none absolute -bottom-3 right-6 w-14 h-14 rounded-full bg-sky-400/45 blur-md"></span>
                    <span class="pointer-events-none absolute top-1 right-0 w-10 h-10 rounded-full bg-purple-400/40 blur-md"></span>
                  </template>

                  <div
                    class="relative z-10 flex-1 h-full border flex items-center gap-1.5 px-1.5"
                    :class="styleOpt.value === 'Aura'
                      ? 'rounded-lg border-[var(--accent)]/40 bg-[var(--bg-surface)]/90 shadow-[0_3px_10px_-4px_var(--accent-glow)]'
                      : styleOpt.value === 'Glass'
                        ? 'rounded-lg border-white/75 dark:border-white/20 bg-white/60 dark:bg-white/10 backdrop-blur-md shadow-[inset_0_1px_0_rgba(255,255,255,0.75)] dark:shadow-[inset_0_1px_0_rgba(255,255,255,0.18)]'
                        : styleOpt.value === 'Crisp'
                          ? 'rounded-[4px] border-[var(--border-strong)] bg-[var(--bg-canvas)]'
                          : 'rounded-md border-[var(--border-subtle)] bg-[var(--bg-canvas)] shadow-[var(--shadow-sm)]'"
                  >
                    <span
                      class="w-4 h-4 shrink-0 bg-[var(--accent)]"
                      :class="styleOpt.value === 'Aura' || styleOpt.value === 'Glass' ? 'rounded-md' : styleOpt.value === 'Crisp' ? 'rounded-[3px]' : 'rounded-[4px]'"
                    ></span>
                    <div class="flex-1 space-y-1">
                      <div class="h-1.5 w-3/4 rounded-full bg-[var(--text-primary)]/35"></div>
                      <div class="h-1 w-1/2 rounded-full bg-[var(--text-tertiary)]/35"></div>
                    </div>
                  </div>
                  <div
                    class="relative z-10 flex-1 h-full border opacity-85"
                    :class="styleOpt.value === 'Aura'
                      ? 'rounded-lg border-[var(--border-subtle)] bg-[var(--bg-surface)]/80'
                      : styleOpt.value === 'Glass'
                        ? 'rounded-lg border-white/65 dark:border-white/16 bg-white/50 dark:bg-white/8 backdrop-blur-md shadow-[inset_0_1px_0_rgba(255,255,255,0.6)] dark:shadow-[inset_0_1px_0_rgba(255,255,255,0.14)]'
                        : styleOpt.value === 'Crisp'
                          ? 'rounded-[4px] border-[var(--border-strong)] bg-[var(--bg-canvas)]'
                          : 'rounded-md border-[var(--border-subtle)] bg-[var(--bg-canvas)]'"
                  ></div>
                </div>

                <div>
                  <div class="flex items-center justify-between gap-2">
                    <span class="text-[14px] font-semibold text-[var(--text-primary)] truncate">
                      {{ styleOpt.label }}
                    </span>
                    <span
                      v-if="currentSurfaceStyle === styleOpt.value"
                      class="px-1.5 py-0.5 rounded-md bg-[var(--accent)] text-white text-[10.5px] font-medium shrink-0"
                    >
                      使用中
                    </span>
                    <span
                      v-else
                      class="px-1.5 py-0.5 rounded-md bg-[var(--bg-pill)] text-[var(--text-tertiary)] text-[10.5px] font-medium shrink-0"
                    >
                      {{ styleOpt.badge }}
                    </span>
                  </div>
                  <p class="text-[12px] text-[var(--text-secondary)] mt-1 leading-snug">
                    {{ styleOpt.desc }}
                  </p>
                </div>
              </button>
            </div>
          </section>

          <!-- Theme & Accent Card -->
          <section class="p-5 rounded-[var(--surface-radius-panel)] bg-[var(--bg-surface)] glass-surface border border-[var(--border-subtle)] shadow-[var(--shadow-card)] space-y-5">
            <div class="space-y-3">
              <h2 class="text-[15.5px] font-semibold text-[var(--text-primary)]">主题模式</h2>
              <div class="grid grid-cols-3 gap-4">
                <button
                  v-for="opt in themeOptions"
                  :key="opt.value"
                  type="button"
                  @click="handleThemeChange(opt.value)"
                  class="flex flex-col items-center gap-2 group cursor-pointer focus:outline-none"
                >
                  <div
                    class="w-full h-20 rounded-xl overflow-hidden border-2 transition-quick relative p-2 flex flex-col gap-1.5 group-focus-visible:ring-2 group-focus-visible:ring-[var(--accent)]"
                    :class="[
                      themeStore.mode === opt.value
                        ? 'border-[var(--accent)] ring-3 ring-[var(--accent-soft)]'
                        : 'border-[var(--border-strong)] group-hover:border-[var(--accent)]',
                      opt.value === 'Dark' ? 'bg-[#141720]' : 'bg-[#f4f5f9]',
                    ]"
                  >
                    <div
                      v-if="opt.value === 'System'"
                      class="absolute inset-0 bg-[#141720]"
                      style="clip-path: polygon(62% 0, 100% 0, 100% 100%, 38% 100%)"
                    ></div>

                    <div class="relative z-10 flex items-center justify-between">
                      <div class="w-10 h-1.5 rounded-full" :class="opt.value === 'Dark' ? 'bg-white/25' : 'bg-slate-400/40'"></div>
                      <div class="flex gap-1">
                        <span class="w-1 h-1 rounded-full" :class="opt.value === 'Light' ? 'bg-slate-400/50' : 'bg-white/30'"></span>
                        <span class="w-1 h-1 rounded-full" :class="opt.value === 'Light' ? 'bg-slate-400/50' : 'bg-white/30'"></span>
                      </div>
                    </div>
                    <div class="relative z-10 grid grid-cols-3 gap-1.5 flex-1 pt-1">
                      <div
                        v-for="n in 6"
                        :key="n"
                        class="rounded-[4px]"
                        :class="opt.value === 'Dark' ? 'bg-white/12' : 'bg-slate-400/20'"
                      ></div>
                    </div>
                  </div>

                  <span class="inline-flex items-center gap-1.5 text-[13.5px]" :class="themeStore.mode === opt.value ? 'font-semibold text-[var(--text-primary)]' : 'text-[var(--text-secondary)]'">
                    <span
                      class="w-3.5 h-3.5 rounded-full border-2 flex items-center justify-center"
                      :class="themeStore.mode === opt.value ? 'border-[var(--accent)]' : 'border-[var(--border-strong)]'"
                    >
                      <span v-if="themeStore.mode === opt.value" class="w-1.5 h-1.5 rounded-full bg-[var(--accent)]"></span>
                    </span>
                    {{ opt.label }}
                  </span>
                </button>
              </div>
            </div>

            <template v-if="dataInfo?.isWin11">
              <div class="h-px bg-[var(--border-subtle)]"></div>
              <div class="flex items-center justify-between gap-4">
                <div>
                  <div class="text-[14.5px] font-medium text-[var(--text-primary)]">使用 Mica 云母背景</div>
                  <div class="text-[13px] text-[var(--text-secondary)]">在 Windows 11 上启用原生云母半透明背景材质</div>
                </div>
                <NSwitch
                  :value="settingsStore.settings.useMica"
                  @update:value="val => updateSimple({ useMica: val })"
                />
              </div>
            </template>

            <div class="h-px bg-[var(--border-subtle)]"></div>

            <div class="space-y-3">
              <div class="flex items-center justify-between gap-4 flex-wrap">
                <div>
                  <h2 class="text-[15px] font-semibold text-[var(--text-primary)]">主题色</h2>
                  <p class="text-[13px] text-[var(--text-secondary)]">全局高亮按钮、选中卡片与分类指示色</p>
                </div>
                <div class="flex items-center gap-2">
                  <span class="text-[12.5px] font-mono text-[var(--text-secondary)]">
                    {{ settingsStore.settings.accentColor.toUpperCase() }}
                  </span>
                  <div class="w-9">
                    <NColorPicker
                      :value="settingsStore.settings.accentColor"
                      :show-alpha="false"
                      :render-label="() => ''"
                      size="small"
                      @complete="handleAccentChange"
                    />
                  </div>
                </div>
              </div>

              <div class="flex items-center gap-2.5 flex-wrap">
                <button
                  v-for="swatch in ACCENT_PRESETS"
                  :key="swatch.hex"
                  type="button"
                  :title="swatch.name"
                  :aria-label="`主题色 ${swatch.name}`"
                  @click="handleAccentChange(swatch.hex)"
                  class="w-8 h-8 rounded-lg transition-quick cursor-pointer focus:outline-none focus-visible:ring-2 focus-visible:ring-offset-2 focus-visible:ring-[var(--text-primary)]"
                  :style="{
                    backgroundColor: swatch.hex,
                    boxShadow: settingsStore.settings.accentColor.toLowerCase() === swatch.hex.toLowerCase()
                      ? `0 0 0 2px var(--bg-surface), 0 0 0 4px ${swatch.hex}`
                      : 'none',
                  }"
                ></button>
              </div>
            </div>
          </section>

          <!-- Card Density & Icon Size Card -->
          <section class="p-5 rounded-[var(--surface-radius-panel)] bg-[var(--bg-surface)] glass-surface border border-[var(--border-subtle)] shadow-[var(--shadow-card)] space-y-4">
            <h2 class="text-[15.5px] font-semibold text-[var(--text-primary)]">卡片与图标</h2>

            <div class="flex items-center justify-between gap-4">
              <div>
                <div class="text-[14.5px] font-medium text-[var(--text-primary)]">应用卡片密度</div>
                <div class="text-[13px] text-[var(--text-secondary)]">调整网格视图中单张卡片的留白与每行容纳数量</div>
              </div>
              <NSelect
                :value="libraryStore.cardSize"
                :options="densityOptions"
                style="width: 156px"
                @update:value="val => updateSimple({ cardSize: val })"
              />
            </div>

            <div class="h-px bg-[var(--border-subtle)]"></div>

            <div class="flex items-center justify-between gap-4">
              <div>
                <div class="text-[14.5px] font-medium text-[var(--text-primary)]">应用图标大小</div>
                <div class="text-[13px] text-[var(--text-secondary)]">同时作用于网格卡片与列表行中的程序图标</div>
              </div>
              <NSelect
                :value="settingsStore.settings.iconSize"
                :options="iconSizeOptions"
                style="width: 156px"
                @update:value="val => updateSimple({ iconSize: val })"
              />
            </div>

            <div class="h-px bg-[var(--border-subtle)]"></div>

            <div class="flex items-center justify-between gap-4">
              <div>
                <div class="text-[14.5px] font-medium text-[var(--text-primary)]">显示所属分类标签</div>
                <div class="text-[13px] text-[var(--text-secondary)]">在应用名称下方展示分类副标题</div>
              </div>
              <NSwitch
                :value="settingsStore.settings.showCategory"
                @update:value="val => updateSimple({ showCategory: val })"
              />
            </div>

            <div class="h-px bg-[var(--border-subtle)]"></div>

            <div class="flex items-center justify-between gap-4">
              <div>
                <div class="text-[14.5px] font-medium text-[var(--text-primary)]">界面切换动画</div>
                <div class="text-[13px] text-[var(--text-secondary)]">开启标签页、设置页、快速启动面板与卡片过渡动画</div>
              </div>
              <NSwitch
                :value="settingsStore.settings.enableAnimations"
                @update:value="val => updateSimple({ enableAnimations: val })"
              />
            </div>
          </section>
        </template>

        <!-- 2. 常规 -->
        <template v-else-if="activeSection === 'general'">
          <div class="space-y-1">
            <h1 class="text-[22px] font-bold tracking-tight text-[var(--text-primary)]">常规</h1>
            <p class="text-[13.5px] text-[var(--text-secondary)]">
              配置应用库的默认视图、排序规则与启动点击习惯。
            </p>
          </div>

          <section class="p-5 rounded-[var(--surface-radius-panel)] bg-[var(--bg-surface)] glass-surface border border-[var(--border-subtle)] shadow-[var(--shadow-card)] space-y-4">
            <div class="flex items-center justify-between gap-4">
              <div>
                <div class="text-[14.5px] font-medium text-[var(--text-primary)]">默认选中标签页</div>
                <div class="text-[13px] text-[var(--text-secondary)]">打开主界面时默认激活的导航标签或应用分类</div>
              </div>
              <NSelect
                :value="defaultTabSelectValue"
                :options="defaultTabOptions"
                style="width: 190px"
                @update:value="handleDefaultTabChange"
              />
            </div>

            <div class="h-px bg-[var(--border-subtle)]"></div>

            <div class="flex items-center justify-between gap-4">
              <div>
                <div class="text-[14.5px] font-medium text-[var(--text-primary)]">默认视图模式</div>
                <div class="text-[13px] text-[var(--text-secondary)]">打开主界面时使用的应用展示布局</div>
              </div>
              <NRadioGroup
                :value="libraryStore.viewMode"
                @update:value="val => updateSimple({ viewMode: val })"
              >
                <NRadioButton value="Grid">网格</NRadioButton>
                <NRadioButton value="List">列表</NRadioButton>
              </NRadioGroup>
            </div>

            <div class="h-px bg-[var(--border-subtle)]"></div>

            <div class="flex items-center justify-between gap-4">
              <div>
                <div class="text-[14.5px] font-medium text-[var(--text-primary)]">默认排序方式</div>
                <div class="text-[13px] text-[var(--text-secondary)]">选择“默认排序”时支持直接拖拽卡片与分类调整顺序</div>
              </div>
              <NSelect
                :value="libraryStore.sortBy"
                :options="sortOptions"
                style="width: 164px"
                @update:value="val => updateSimple({ sortBy: val })"
              />
            </div>

            <div class="h-px bg-[var(--border-subtle)]"></div>

            <div class="flex items-center justify-between gap-4">
              <div>
                <div class="text-[14.5px] font-medium text-[var(--text-primary)]">卡片点击启动方式</div>
                <div class="text-[13px] text-[var(--text-secondary)]">推荐“双击启动”防止误触，也可切换为单击直接启动</div>
              </div>
              <NSelect
                :value="settingsStore.settings.launchClickMode"
                :options="clickModeOptions"
                style="width: 190px"
                @update:value="val => updateSimple({ launchClickMode: val })"
              />
            </div>

            <div class="h-px bg-[var(--border-subtle)]"></div>

            <div class="flex items-center justify-between gap-4">
              <div>
                <div class="text-[14.5px] font-medium text-[var(--text-primary)]">启动软件后自动隐藏主窗口</div>
                <div class="text-[13px] text-[var(--text-secondary)]">从主界面成功运行便携软件后自动退回系统托盘</div>
              </div>
              <NSwitch
                :value="settingsStore.settings.hideAfterLaunch"
                @update:value="val => updateSimple({ hideAfterLaunch: val })"
              />
            </div>
          </section>

          <section class="p-5 rounded-[var(--surface-radius-panel)] bg-[var(--bg-surface)] glass-surface border border-[var(--border-subtle)] shadow-[var(--shadow-card)] space-y-4">
            <h2 class="text-[15.5px] font-semibold text-[var(--text-primary)]">界面元素显隐</h2>

            <div class="flex items-center justify-between gap-4">
              <div>
                <div class="text-[14.5px] font-medium text-[var(--text-primary)]">显示“已固定”顶部快捷胶囊栏</div>
                <div class="text-[13px] text-[var(--text-secondary)]">将收藏与高频便携应用固定在分类栏下方一键直达</div>
              </div>
              <NSwitch
                :value="settingsStore.settings.showPinnedBar"
                @update:value="val => updateSimple({ showPinnedBar: val })"
              />
            </div>

            <div class="h-px bg-[var(--border-subtle)]"></div>

            <div class="flex items-center justify-between gap-4">
              <div>
                <div class="text-[14.5px] font-medium text-[var(--text-primary)]">显示底部键盘快捷键提示栏</div>
                <div class="text-[13px] text-[var(--text-secondary)]">关闭后主界面底部将预留更多应用展示空间</div>
              </div>
              <NSwitch
                :value="settingsStore.settings.showFooterHints"
                @update:value="val => updateSimple({ showFooterHints: val })"
              />
            </div>
          </section>
        </template>

        <!-- 3. 快捷键 -->
        <template v-else-if="activeSection === 'hotkeys'">
          <div class="space-y-1">
            <h1 class="text-[22px] font-bold tracking-tight text-[var(--text-primary)]">快捷键</h1>
            <p class="text-[13.5px] text-[var(--text-secondary)]">
              设置全局呼出组合键，随时在任意窗口下显示或收起 PortableHub。
            </p>
          </div>

          <section class="p-5 rounded-[var(--surface-radius-panel)] bg-[var(--bg-surface)] glass-surface border border-[var(--border-subtle)] shadow-[var(--shadow-card)] space-y-4">
            <div class="flex items-center justify-between gap-4">
              <div>
                <div class="text-[14.5px] font-medium text-[var(--text-primary)]">启用全局快捷键呼出</div>
                <div class="text-[13px] text-[var(--text-secondary)]">按下组合键呼出主窗口；窗口已激活时再次按下自动隐藏</div>
              </div>
              <NSwitch
                :value="settingsStore.settings.hotkeyEnabled"
                @update:value="handleToggleHotkey"
              />
            </div>

            <div class="flex items-center gap-3 pt-1">
              <button
                ref="recordBtnRef"
                type="button"
                :disabled="!settingsStore.settings.hotkeyEnabled"
                @click="toggleRecording"
                class="flex-1 h-11 px-4 rounded-xl border text-[15px] font-mono flex items-center justify-between transition-quick cursor-pointer disabled:opacity-50 disabled:cursor-not-allowed"
                :class="isRecording
                  ? 'border-[var(--accent)] bg-[var(--accent-soft)] text-[var(--accent-strong)] ring-3 ring-[var(--accent-soft)]'
                  : 'border-[var(--border-strong)] bg-[var(--bg-canvas)] text-[var(--text-primary)] hover:border-[var(--accent)]'"
              >
                <span>
                  {{ isRecording ? (recordingPreview || "请按下组合键（支持 Alt + Space 等任意组合）") : displayHotkey }}
                </span>
                <span class="text-[12.5px] font-sans text-[var(--text-secondary)]">
                  {{ isRecording ? "Esc 取消" : "点击录制" }}
                </span>
              </button>

              <NButton
                secondary
                :disabled="!settingsStore.settings.hotkeyEnabled"
                @click="resetHotkey"
              >
                恢复默认
              </NButton>
            </div>

            <!-- Live Registration Status Bar -->
            <div
              v-if="settingsStore.settings.hotkeyEnabled && settingsStore.hotkeyStatus"
              class="flex items-center justify-between gap-3 px-3.5 py-2 rounded-xl text-[13px]"
              :class="settingsStore.hotkeyStatus.registered
                ? 'bg-[var(--status-running-bg)] text-[var(--status-running)]'
                : 'bg-[var(--status-danger-bg)] text-[var(--status-danger)]'"
            >
              <div class="flex items-center gap-2 min-w-0">
                <span
                  class="w-2 h-2 rounded-full shrink-0"
                  :class="settingsStore.hotkeyStatus.registered ? 'bg-[var(--status-running)]' : 'bg-[var(--status-danger)]'"
                ></span>
                <span class="truncate">
                  {{
                    settingsStore.hotkeyStatus.registered
                      ? `已生效：${formatHotkeyDisplay(settingsStore.hotkeyStatus.activeHotkey || settingsStore.settings.globalHotkey)}`
                      : (settingsStore.hotkeyStatus.lastError || "当前快捷键未注册生效，请更换组合或重试")
                  }}
                </span>
              </div>
              <NButton
                v-if="!settingsStore.hotkeyStatus.registered"
                size="tiny"
                secondary
                @click="retryCurrentHotkey"
              >
                重试注册
              </NButton>
            </div>

            <!-- Quick Presets -->
            <div class="flex items-center gap-2 flex-wrap">
              <span class="text-[12.5px] text-[var(--text-tertiary)] shrink-0">快捷预设：</span>
              <button
                v-for="preset in HOTKEY_PRESETS"
                :key="preset"
                type="button"
                :disabled="!settingsStore.settings.hotkeyEnabled"
                @click="applyHotkey(preset)"
                class="h-7 px-2.5 rounded-lg border text-[12px] font-mono transition-quick cursor-pointer disabled:opacity-40 disabled:cursor-not-allowed"
                :class="settingsStore.settings.globalHotkey.toLowerCase() === preset.toLowerCase()
                  ? 'border-[var(--accent)] bg-[var(--accent-soft)] text-[var(--accent-strong)] font-semibold'
                  : 'border-[var(--border-subtle)] bg-[var(--bg-ribbon)] text-[var(--text-secondary)] hover:text-[var(--text-primary)] hover:border-[var(--border-strong)]'"
              >
                {{ formatHotkeyDisplay(preset) }}
              </button>
            </div>

            <div class="h-px bg-[var(--border-subtle)]"></div>

            <div class="flex items-center justify-between gap-4">
              <div>
                <div class="text-[14.5px] font-medium text-[var(--text-primary)]">热键呼出时同时打开搜索面板</div>
                <div class="text-[13px] text-[var(--text-secondary)]">
                  关闭时按快捷键仅呼出或收起主窗口；如需快速搜索可随时按 Ctrl + K
                </div>
              </div>
              <NSwitch
                :value="settingsStore.settings.hotkeyOpenSearch"
                @update:value="val => updateSimple({ hotkeyOpenSearch: val })"
              />
            </div>

            <div class="h-px bg-[var(--border-subtle)]"></div>

            <div class="flex items-center justify-between gap-4">
              <div>
                <div class="text-[14.5px] font-medium text-[var(--text-primary)]">热键呼出并启动应用后自动收起窗口</div>
                <div class="text-[13px] text-[var(--text-secondary)]">
                  通过全局快捷键唤起主窗口或搜索面板后，运行软件即自动退回后台，不遮挡工作窗口
                </div>
              </div>
              <NSwitch
                :value="settingsStore.settings.hideAfterHotkeyLaunch"
                @update:value="val => updateSimple({ hideAfterHotkeyLaunch: val })"
              />
            </div>
          </section>

          <section class="p-5 rounded-[var(--surface-radius-panel)] bg-[var(--bg-surface)] glass-surface border border-[var(--border-subtle)] shadow-[var(--shadow-card)] space-y-3 text-[13.5px]">
            <h2 class="text-[15.5px] font-semibold text-[var(--text-primary)]">内置键盘操作一览</h2>
            <div
              v-for="hk in builtinHotkeys"
              :key="hk.keys"
              class="flex items-center justify-between py-0.5"
            >
              <span class="text-[var(--text-secondary)]">{{ hk.desc }}</span>
              <kbd class="px-2 py-0.5 rounded-md bg-[var(--bg-pill)] border border-[var(--border-subtle)] font-mono text-[12px] text-[var(--text-primary)]">
                {{ hk.keys }}
              </kbd>
            </div>
          </section>
        </template>

        <!-- 4. 启动与托盘 -->
        <template v-else-if="activeSection === 'startup'">
          <div class="space-y-1">
            <h1 class="text-[22px] font-bold tracking-tight text-[var(--text-primary)]">启动与托盘</h1>
            <p class="text-[13.5px] text-[var(--text-secondary)]">
              管理 Windows 开机自启与窗口最小化/关闭后的托盘驻留行为。
            </p>
          </div>

          <section class="p-5 rounded-[var(--surface-radius-panel)] bg-[var(--bg-surface)] glass-surface border border-[var(--border-subtle)] shadow-[var(--shadow-card)] space-y-4">
            <div class="flex items-center justify-between gap-4">
              <div>
                <div class="text-[14.5px] font-medium text-[var(--text-primary)]">开机自动启动</div>
                <div class="text-[13px] text-[var(--text-secondary)]">登录 Windows 时自动运行当前路径下的 PortableHub</div>
              </div>
              <NSwitch
                :value="settingsStore.settings.startWithWindows"
                @update:value="handleToggleAutoStart"
              />
            </div>

            <div class="h-px bg-[var(--border-subtle)]"></div>

            <div class="flex items-center justify-between gap-4" :class="{ 'opacity-50': !settingsStore.settings.startWithWindows }">
              <div>
                <div class="text-[14.5px] font-medium text-[var(--text-primary)]">开机自启时静默驻留托盘</div>
                <div class="text-[13px] text-[var(--text-secondary)]">开机后隐藏主窗口在后台待命，随时通过全局快捷键呼出</div>
              </div>
              <NSwitch
                :value="settingsStore.settings.startMinimizedToTray"
                :disabled="!settingsStore.settings.startWithWindows"
                @update:value="val => updateSimple({ startMinimizedToTray: val })"
              />
            </div>

            <div class="h-px bg-[var(--border-subtle)]"></div>

            <div class="flex items-center justify-between gap-4">
              <div>
                <div class="text-[14.5px] font-medium text-[var(--text-primary)]">点击最小化按钮时缩入系统托盘</div>
                <div class="text-[13px] text-[var(--text-secondary)]">最小化时不占用底部 Windows 任务栏图标</div>
              </div>
              <NSwitch
                :value="settingsStore.settings.minimizeToTray"
                @update:value="val => updateSimple({ minimizeToTray: val })"
              />
            </div>

            <div class="h-px bg-[var(--border-subtle)]"></div>

            <div class="flex items-center justify-between gap-4">
              <div>
                <div class="text-[14.5px] font-medium text-[var(--text-primary)]">点击关闭按钮时最小化到托盘</div>
                <div class="text-[13px] text-[var(--text-secondary)]">保持后台常驻，确保全局快捷键随时可用（可通过托盘菜单彻底退出）</div>
              </div>
              <NSwitch
                :value="settingsStore.settings.closeToTray"
                @update:value="val => updateSimple({ closeToTray: val })"
              />
            </div>
          </section>

          <section class="p-4 rounded-[var(--surface-radius-panel)] bg-[var(--bg-surface)] glass-surface border border-[var(--border-subtle)] shadow-[var(--shadow-card)] flex items-start gap-3">
            <ShieldCheck class="w-5 h-5 text-[var(--status-running)] shrink-0 mt-0.5" aria-hidden="true" />
            <div class="text-[13px] text-[var(--text-secondary)] leading-relaxed">
              <span class="font-semibold text-[var(--text-primary)]">单实例互斥与窗口记忆已启用：</span>
              重复启动 PortableHub 会自动唤醒后台已运行的实例窗口；窗口尺寸、屏幕位置与最大化状态将在关闭时自动保存。
            </div>
          </section>
        </template>

        <!-- 5. 数据与备份 -->
        <template v-else-if="activeSection === 'data'">
          <div class="space-y-1">
            <h1 class="text-[22px] font-bold tracking-tight text-[var(--text-primary)]">数据与备份</h1>
            <p class="text-[13.5px] text-[var(--text-secondary)]">
              便携数据存储概览、全量快照备份与 U 盘换盘符一键路径修复。
            </p>
          </div>

          <section class="p-5 rounded-[var(--surface-radius-panel)] bg-[var(--bg-surface)] glass-surface border border-[var(--border-subtle)] shadow-[var(--shadow-card)] space-y-4">
            <div class="flex items-start gap-3">
              <ShieldCheck class="w-5 h-5 text-[var(--status-running)] shrink-0 mt-0.5" aria-hidden="true" />
              <div class="space-y-1">
                <div class="text-[15px] font-semibold text-[var(--text-primary)]">
                  {{ dataInfo?.isPortable ? "便携模式已启用 (程序同级 data/)" : "本地数据目录已就绪（C 盘 AppData）" }}
                </div>
                <div class="text-[13px] text-[var(--text-secondary)] leading-relaxed">
                  默认存储在 C 盘 AppData，重装或升级版本不会丢失软件索引与设置；在程序同级新建 <code class="px-1 py-0.5 rounded bg-[var(--bg-pill)] font-mono text-[12px]">portable.flag</code> 可切换为便携目录模式。
                </div>
              </div>
            </div>

            <div
              v-if="storageStats"
              class="grid grid-cols-3 gap-3"
            >
              <div class="p-3 rounded-xl bg-[var(--bg-ribbon)] border border-[var(--border-subtle)]">
                <div class="text-[12px] text-[var(--text-tertiary)]">应用总数</div>
                <div class="text-[17px] font-bold text-[var(--text-primary)] tabular-nums mt-0.5">
                  {{ libraryStore.softwareList.length }} 款
                </div>
              </div>
              <div class="p-3 rounded-xl bg-[var(--bg-ribbon)] border border-[var(--border-subtle)]">
                <div class="text-[12px] text-[var(--text-tertiary)]">数据库体积</div>
                <div class="text-[17px] font-bold text-[var(--text-primary)] tabular-nums mt-0.5">
                  {{ formatBytes(storageStats.dbSizeBytes) }}
                </div>
              </div>
              <div class="p-3 rounded-xl bg-[var(--bg-ribbon)] border border-[var(--border-subtle)]">
                <div class="text-[12px] text-[var(--text-tertiary)]">图标缓存 ({{ storageStats.iconsCount }} 个)</div>
                <div class="text-[17px] font-bold text-[var(--text-primary)] tabular-nums mt-0.5">
                  {{ formatBytes(storageStats.iconsSizeBytes) }}
                </div>
              </div>
            </div>

            <div v-if="dataInfo" class="p-3.5 rounded-xl bg-[var(--bg-ribbon)] border border-[var(--border-subtle)] space-y-1.5 text-[12.5px] font-mono text-[var(--text-secondary)]">
              <div class="truncate" :title="dataInfo.dbPath">数据库: {{ dataInfo.dbPath }}</div>
              <div class="truncate" :title="dataInfo.settingsPath">配置文件: {{ dataInfo.settingsPath }}</div>
              <div class="truncate" :title="dataInfo.iconsDir">图标缓存: {{ dataInfo.iconsDir }}</div>
            </div>

            <div class="flex items-center gap-2.5 flex-wrap">
              <NButton secondary @click="openDataDir">
                <template #icon>
                  <FolderOpen class="w-4 h-4" aria-hidden="true" />
                </template>
                打开数据目录
              </NButton>
              <NButton secondary @click="openScanner">
                智能扫描目录
              </NButton>
              <NButton
                secondary
                :loading="isMaintainingIcons"
                @click="handleRefreshIcons"
              >
                <template #icon>
                  <RefreshCw class="w-4 h-4" aria-hidden="true" />
                </template>
                补全缺失图标
              </NButton>
              <NButton
                v-if="(storageStats?.orphanIconsCount || 0) > 0"
                secondary
                :loading="isCleaningCache"
                @click="handleCleanupOrphans"
              >
                清理孤立缓存 ({{ storageStats?.orphanIconsCount }} 个 / {{ formatBytes(storageStats?.orphanIconsBytes || 0) }})
              </NButton>
            </div>
          </section>

          <section class="p-5 rounded-[var(--surface-radius-panel)] bg-[var(--bg-surface)] glass-surface border border-[var(--border-subtle)] shadow-[var(--shadow-card)] space-y-4">
            <div>
              <h2 class="text-[15.5px] font-semibold text-[var(--text-primary)]">快照备份与配置迁移</h2>
              <p class="text-[13px] text-[var(--text-secondary)] mt-0.5">
                全量快照（.phbackup）包含分类、软件列表、图标缓存与全部设置；恢复前会自动在 backups/ 生成安全回滚点。
              </p>
            </div>

            <div class="flex items-center gap-2.5 flex-wrap">
              <NButton type="primary" :loading="isBackupBusy" @click="handleExportBackup">
                <template #icon>
                  <Download class="w-4 h-4" aria-hidden="true" />
                </template>
                导出全量备份 (.phbackup)
              </NButton>

              <NButton secondary :loading="isBackupBusy" @click="handleRestoreBackup">
                <template #icon>
                  <Upload class="w-4 h-4" aria-hidden="true" />
                </template>
                从备份包恢复...
              </NButton>

              <span class="w-px h-5 bg-[var(--border-strong)] mx-1" aria-hidden="true"></span>

              <NButton secondary :loading="isBackupBusy" @click="handleExportJson">
                导出 JSON 清单
              </NButton>

              <NButton secondary :loading="isBackupBusy" @click="handleImportJson">
                导入合并 JSON...
              </NButton>
            </div>
          </section>

          <section class="p-5 rounded-[var(--surface-radius-panel)] bg-[var(--bg-surface)] glass-surface border border-[var(--border-subtle)] shadow-[var(--shadow-card)] space-y-4">
            <div class="flex items-start justify-between gap-4">
              <div>
                <h2 class="text-[15.5px] font-semibold text-[var(--text-primary)]">U 盘盘符变更与批量路径修复</h2>
                <p class="text-[13px] text-[var(--text-secondary)] mt-0.5">
                  当移动硬盘或 U 盘更换电脑导致盘符变化（如 E:\ 变为 F:\）时，可一键批量迁移程序路径与工作目录。
                </p>
              </div>
              <span
                class="px-2.5 py-1 rounded-full text-[12px] font-semibold shrink-0"
                :class="(missingAnalysis?.missingCount || 0) > 0
                  ? 'bg-[var(--status-missing-bg)] text-[var(--status-missing)]'
                  : 'bg-[var(--status-running-bg)] text-[var(--status-running)]'"
              >
                {{ (missingAnalysis?.missingCount || 0) > 0
                  ? `发现 ${missingAnalysis?.missingCount} 个失效路径`
                  : "所有路径均有效" }}
              </span>
            </div>

            <div
              v-if="missingAnalysis && missingAnalysis.suggestions.length > 0"
              class="p-3.5 rounded-xl bg-[var(--accent-soft)] border border-[var(--accent)]/30 space-y-2"
            >
              <div class="text-[13px] font-semibold text-[var(--accent-strong)]">
                智能检测到可用新盘符匹配：
              </div>
              <div
                v-for="sug in missingAnalysis.suggestions"
                :key="sug.oldPrefix + sug.newPrefix"
                class="flex items-center justify-between gap-3 bg-[var(--bg-surface)] px-3 py-2 rounded-lg border border-[var(--border-subtle)]"
              >
                <span class="text-[13.5px] font-mono text-[var(--text-primary)]">
                  {{ sug.oldPrefix }} → {{ sug.newPrefix }}
                  <span class="font-sans text-[12.5px] text-[var(--text-secondary)] ml-1.5">
                    （已验证匹配 {{ sug.matchCount }} 款应用）
                  </span>
                </span>
                <NButton
                  type="primary"
                  size="small"
                  @click="applyPathRepair(sug.oldPrefix, sug.newPrefix)"
                >
                  一键修复
                </NButton>
              </div>
            </div>

            <div class="grid grid-cols-1 sm:grid-cols-[1fr_1fr_auto] gap-2.5 items-center">
              <NInput
                v-model:value="oldPathPrefix"
                placeholder="原路径前缀，如 E:\PortableApps"
                clearable
              />
              <NInput
                v-model:value="newPathPrefix"
                placeholder="新路径前缀，如 F:\PortableApps"
                clearable
              />
              <NButton
                secondary
                :disabled="!oldPathPrefix.trim() || !newPathPrefix.trim()"
                @click="applyPathRepair(oldPathPrefix, newPathPrefix)"
              >
                批量替换路径
              </NButton>
            </div>
          </section>
        </template>

        <!-- 6. 关于与更新 -->
        <template v-else-if="activeSection === 'about'">
          <div class="space-y-1">
            <h1 class="text-[22px] font-bold tracking-tight text-[var(--text-primary)]">关于与更新</h1>
            <p class="text-[13.5px] text-[var(--text-secondary)]">
              查看版本信息、项目主页与 GitHub Releases 自动更新状态。
            </p>
          </div>

          <section class="p-6 rounded-[var(--surface-radius-panel)] bg-[var(--bg-surface)] glass-surface border border-[var(--border-subtle)] shadow-[var(--shadow-card)] flex flex-col gap-4">
            <div class="flex items-center justify-between gap-4 flex-wrap">
              <div class="flex items-center gap-4">
                <img :src="appLogo" alt="PortableHub" class="w-14 h-14 rounded-2xl object-contain shadow-[var(--shadow-sm)]" />
                <div>
                  <div class="flex items-center gap-2.5">
                    <span class="text-[21px] font-bold text-[var(--text-primary)]">PortableHub</span>
                    <span class="px-2.5 py-0.5 rounded-full text-[12px] font-mono font-semibold bg-[var(--accent-soft)] text-[var(--accent-strong)]">
                      v{{ appVersion }}
                    </span>
                  </div>
                  <div class="text-[13px] text-[var(--text-secondary)] font-mono mt-0.5">
                    Tauri 2 · Vue 3 · Rust · SQLite · Win32 Native
                  </div>
                </div>
              </div>

              <div class="flex items-center gap-2">
                <NButton secondary @click="openRepoUrl">
                  <template #icon>
                    <ExternalLink class="w-4 h-4" aria-hidden="true" />
                  </template>
                  GitHub 主页
                </NButton>
                <NButton secondary @click="openIssuesUrl">
                  问题反馈
                </NButton>
              </div>
            </div>

            <p class="text-[13.5px] text-[var(--text-secondary)] leading-relaxed">
              Windows 平台轻量级便携软件启动与管理中心。支持 Win32 原生高清图标提取、.lnk 快捷方式穿透解析、拖拽导入、开机自启、全局快捷键呼出与便携数据无损备份迁移。
            </p>
          </section>

          <section class="p-5 rounded-[var(--surface-radius-panel)] bg-[var(--bg-surface)] glass-surface border border-[var(--border-subtle)] shadow-[var(--shadow-card)] space-y-4">
            <div class="flex items-center justify-between gap-4 flex-wrap">
              <div>
                <h2 class="text-[15.5px] font-semibold text-[var(--text-primary)]">版本更新检查</h2>
                <p class="text-[13px] text-[var(--text-secondary)] mt-0.5">
                  {{ lastCheckedText }}
                </p>
              </div>

              <NButton
                type="primary"
                :loading="settingsStore.isCheckingUpdate"
                @click="handleManualCheckUpdate"
              >
                <template #icon>
                  <RefreshCw class="w-4 h-4" :class="{ 'animate-spin': settingsStore.isCheckingUpdate }" aria-hidden="true" />
                </template>
                {{ settingsStore.isCheckingUpdate ? "正在检查..." : "检查更新" }}
              </NButton>
            </div>

            <div
              v-if="settingsStore.updateInfo"
              class="p-4 rounded-xl border space-y-3"
              :class="settingsStore.updateInfo.hasUpdate
                ? 'bg-[var(--accent-soft)] border-[var(--accent)]/40'
                : settingsStore.updateInfo.errorMessage
                  ? 'bg-[var(--status-missing-bg)] border-[var(--status-missing)]/30'
                  : 'bg-[var(--status-running-bg)] border-[var(--status-running)]/30'"
            >
              <template v-if="settingsStore.updateInfo.hasUpdate">
                <div class="flex items-center justify-between gap-3 flex-wrap">
                  <div class="flex items-center gap-2">
                    <ArrowUpCircle class="w-5 h-5 text-[var(--accent-strong)] shrink-0" aria-hidden="true" />
                    <span class="text-[15px] font-bold text-[var(--text-primary)]">
                      发现新版本 {{ settingsStore.updateInfo.latestVersion }}
                    </span>
                    <span
                      v-if="settingsStore.updateInfo.publishedAt"
                      class="text-[12.5px] text-[var(--text-secondary)]"
                    >
                      · 发布于 {{ formatDateShort(settingsStore.updateInfo.publishedAt) }}
                    </span>
                  </div>

                  <div class="flex items-center gap-2">
                    <NButton
                      v-if="settingsStore.updateInfo.downloadUrl && !settingsStore.isDownloadingUpdate && settingsStore.downloadProgress?.stage !== 'ready'"
                      type="primary"
                      size="small"
                      @click="handleStartInAppUpdate"
                    >
                      <template #icon>
                        <Download class="w-3.5 h-3.5" aria-hidden="true" />
                      </template>
                      {{ isUpdateInstaller ? '立即下载并更新' : '软件内下载更新包' }}
                      <span v-if="settingsStore.updateInfo.assetSize" class="ml-1 opacity-85">
                        ({{ formatBytes(settingsStore.updateInfo.assetSize) }})
                      </span>
                    </NButton>
                    <NButton
                      secondary
                      size="small"
                      @click="settingsStore.openExternalUrl(settingsStore.updateInfo.releaseUrl)"
                    >
                      前往发布页
                    </NButton>
                    <NButton
                      v-if="settingsStore.settings.skippedVersion !== settingsStore.updateInfo.latestVersion && !settingsStore.isDownloadingUpdate"
                      quaternary
                      size="small"
                      @click="skipVersion(settingsStore.updateInfo.latestVersion)"
                    >
                      忽略此版本
                    </NButton>
                  </div>
                </div>

                <!-- In-App Download Progress Panel -->
                <div
                  v-if="settingsStore.downloadProgress"
                  class="p-3 rounded-lg bg-[var(--bg-surface)] border border-[var(--border-subtle)] space-y-2.5"
                >
                  <!-- Active Download / Verifying -->
                  <template v-if="['starting', 'downloading', 'verifying'].includes(settingsStore.downloadProgress.stage)">
                    <div class="flex items-center justify-between gap-3 text-[13px]">
                      <div class="flex items-center gap-2 min-w-0 text-[var(--text-primary)] font-medium">
                        <RefreshCw class="w-3.5 h-3.5 text-[var(--accent)] animate-spin shrink-0" aria-hidden="true" />
                        <span class="truncate">
                          <template v-if="settingsStore.downloadProgress.stage === 'starting'">正在连接下载服务器...</template>
                          <template v-else-if="settingsStore.downloadProgress.stage === 'verifying'">正在校验安装包完整性...</template>
                          <template v-else>正在下载 {{ settingsStore.downloadProgress.fileName || settingsStore.updateInfo.assetName }}</template>
                        </span>
                      </div>
                      <span
                        v-if="settingsStore.downloadProgress.totalBytes"
                        class="tabular-nums font-semibold text-[var(--accent-strong)] shrink-0"
                      >
                        {{ Math.round(settingsStore.downloadProgress.percent) }}%
                      </span>
                    </div>

                    <div class="h-2 w-full rounded-full bg-[var(--bg-pill)] overflow-hidden">
                      <div
                        class="h-full rounded-full bg-[var(--accent)] transition-all duration-150"
                        :class="!settingsStore.downloadProgress.totalBytes ? 'w-1/3 animate-pulse' : ''"
                        :style="settingsStore.downloadProgress.totalBytes ? { width: `${Math.min(100, Math.max(2, settingsStore.downloadProgress.percent))}%` } : undefined"
                      ></div>
                    </div>

                    <div class="flex items-center justify-between gap-3 text-[12px] text-[var(--text-secondary)]">
                      <div class="flex items-center gap-2 tabular-nums">
                        <span>
                          {{ formatBytes(settingsStore.downloadProgress.downloadedBytes) }}
                          <template v-if="settingsStore.downloadProgress.totalBytes">
                            / {{ formatBytes(settingsStore.downloadProgress.totalBytes) }}
                          </template>
                        </span>
                        <span v-if="settingsStore.downloadProgress.speedBytesPerSec > 0">
                          · {{ formatBytes(settingsStore.downloadProgress.speedBytesPerSec) }}/s
                        </span>
                      </div>
                      <NButton
                        v-if="settingsStore.downloadProgress.stage !== 'verifying'"
                        size="tiny"
                        quaternary
                        @click="handleCancelInAppUpdate"
                      >
                        取消下载
                      </NButton>
                    </div>
                  </template>

                  <!-- Installing -->
                  <template v-else-if="settingsStore.downloadProgress.stage === 'installing'">
                    <div class="flex items-center gap-2 text-[13px] font-medium text-[var(--accent-strong)]">
                      <RefreshCw class="w-4 h-4 animate-spin shrink-0" aria-hidden="true" />
                      <span>{{ settingsStore.downloadProgress.message || '下载完成，正在启动安装向导并退出当前窗口...' }}</span>
                    </div>
                  </template>

                  <!-- Ready -->
                  <template v-else-if="settingsStore.downloadProgress.stage === 'ready'">
                    <div class="flex items-center justify-between gap-3 flex-wrap">
                      <div class="flex items-center gap-2 text-[13px] font-medium text-[var(--status-running)] min-w-0">
                        <ShieldCheck class="w-4 h-4 shrink-0" aria-hidden="true" />
                        <span class="truncate">
                          更新包已下载就绪：{{ settingsStore.downloadProgress.fileName }}
                        </span>
                      </div>
                      <div class="flex items-center gap-2 shrink-0">
                        <NButton
                          v-if="isReadyExe"
                          type="primary"
                          size="small"
                          @click="handleInstallDownloadedUpdate"
                        >
                          <template #icon>
                            <PlayCircle class="w-3.5 h-3.5" aria-hidden="true" />
                          </template>
                          立即安装并重启
                        </NButton>
                        <NButton
                          :type="isReadyExe ? 'default' : 'primary'"
                          :secondary="isReadyExe"
                          size="small"
                          @click="handleRevealDownloadedUpdate"
                        >
                          <template #icon>
                            <FolderOpen class="w-3.5 h-3.5" aria-hidden="true" />
                          </template>
                          打开所在目录
                        </NButton>
                      </div>
                    </div>
                  </template>

                  <!-- Cancelled -->
                  <template v-else-if="settingsStore.downloadProgress.stage === 'cancelled'">
                    <div class="flex items-center justify-between gap-3 text-[12.5px] text-[var(--text-secondary)]">
                      <span>已取消下载，你可以随时重新在软件内下载。</span>
                    </div>
                  </template>

                  <!-- Error -->
                  <template v-else-if="settingsStore.downloadProgress.stage === 'error'">
                    <div class="flex items-center justify-between gap-3 flex-wrap">
                      <span class="text-[12.5px] text-[var(--status-missing)] font-medium min-w-0 break-all">
                        下载失败：{{ settingsStore.downloadProgress.message }}
                      </span>
                      <div class="flex items-center gap-2 shrink-0">
                        <NButton
                          v-if="settingsStore.updateInfo.downloadUrl"
                          type="primary"
                          size="tiny"
                          @click="handleStartInAppUpdate"
                        >
                          重试下载
                        </NButton>
                        <NButton
                          v-if="settingsStore.updateInfo.downloadUrl"
                          size="tiny"
                          secondary
                          @click="settingsStore.openExternalUrl(settingsStore.updateInfo.downloadUrl!)"
                        >
                          改用浏览器下载
                        </NButton>
                      </div>
                    </div>
                  </template>
                </div>

                <div
                  v-if="settingsStore.updateInfo.releaseNotes"
                  class="app-scroll max-h-[200px] overflow-y-auto p-3 rounded-lg bg-[var(--bg-surface)] border border-[var(--border-subtle)] text-[13px] text-[var(--text-secondary)] whitespace-pre-wrap leading-relaxed font-sans"
                >{{ settingsStore.updateInfo.releaseNotes }}</div>

                <div class="text-[12.5px] text-[var(--text-secondary)]">
                  <template v-if="isUpdateInstaller">
                    提示：点击「立即下载并更新」将在软件内完成下载并自动启动安装向导覆盖升级，存储在 C 盘 AppData 的全部数据与设置均会完整保留。
                  </template>
                  <template v-else>
                    提示：便携版将在软件内下载更新压缩包，下载完成后可一键定位文件并替换 <code class="px-1.5 py-0.5 rounded bg-[var(--bg-surface)] font-mono">PortableHub.exe</code>。默认存储在 C 盘 AppData 的数据与设置会自动完整保留。
                  </template>
                </div>
              </template>

              <template v-else-if="settingsStore.updateInfo.errorMessage">
                <div class="flex items-center justify-between gap-3 flex-wrap">
                  <span class="text-[13.5px] text-[var(--status-missing)] font-medium">
                    {{ settingsStore.updateInfo.errorMessage }}
                  </span>
                  <NButton
                    size="small"
                    secondary
                    @click="settingsStore.openExternalUrl(settingsStore.updateInfo.releaseUrl)"
                  >
                    手动打开 Releases 页面
                  </NButton>
                </div>
              </template>

              <template v-else>
                <div class="flex items-center justify-between gap-3">
                  <div class="flex items-center gap-2 text-[14px] font-semibold text-[var(--status-running)]">
                    <ShieldCheck class="w-4.5 h-4.5 shrink-0" aria-hidden="true" />
                    <span>当前已是最新版本 ({{ settingsStore.updateInfo.currentVersion }})</span>
                  </div>
                  <button
                    type="button"
                    @click="settingsStore.openExternalUrl(settingsStore.updateInfo.releaseUrl)"
                    class="text-[12.5px] text-[var(--text-secondary)] hover:text-[var(--text-primary)] underline cursor-pointer"
                  >
                    查看历史版本记录
                  </button>
                </div>
              </template>
            </div>

            <div class="h-px bg-[var(--border-subtle)]"></div>

            <div class="flex items-center justify-between gap-4">
              <div>
                <div class="text-[14.5px] font-medium text-[var(--text-primary)]">启动时自动静默检查更新</div>
                <div class="text-[13px] text-[var(--text-secondary)]">每 24 小时最多后台检查一次，发现新版时仅以轻量角标提示，绝不弹窗打扰</div>
              </div>
              <NSwitch
                :value="settingsStore.settings.autoCheckUpdates"
                @update:value="val => updateSimple({ autoCheckUpdates: val })"
              />
            </div>
          </section>
        </template>
          </div>
        </Transition>
      </div>
    </main>
  </div>
</template>

<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, watch } from "vue";
import {
  NButton,
  NColorPicker,
  NInput,
  NRadioButton,
  NRadioGroup,
  NSelect,
  NSwitch,
  useDialog,
  useMessage,
  type SelectGroupOption,
  type SelectOption,
} from "naive-ui";
import { invoke, isTauri } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import {
  ArrowLeft,
  ArrowUpCircle,
  Database,
  Download,
  ExternalLink,
  FolderOpen,
  Info,
  Keyboard,
  Palette,
  PlayCircle,
  RefreshCw,
  Settings,
  ShieldCheck,
  Star,
  Upload,
} from "@lucide/vue";
import appLogo from "@/assets/app.png";
import { useLibraryStore } from "@/stores/library";
import { useThemeStore, type ThemeMode } from "@/stores/theme";
import { ACCENT_PRESETS, SURFACE_STYLE_PRESETS, useSettingsStore } from "@/stores/settings";
import { getAvatarTone, resolveIconSrc } from "@/utils/icon";
import type {
  AppDataInfo,
  BackupSummary,
  CleanupResult,
  MissingPathAnalysis,
  SettingsSectionKey,
  StorageStats,
  SurfaceStyleSetting,
  UserSettings,
} from "@/types";

const DEFAULT_HOTKEY = "Ctrl+Alt+Space";
const HOTKEY_PRESETS = ["Ctrl+Alt+Space", "Alt+Space", "Ctrl+Shift+P", "Alt+Q"];
const DEFAULT_REPO_URL = "https://github.com/candy-blue/PortableHub";

const emit = defineEmits<{
  (e: "back"): void;
}>();

const libraryStore = useLibraryStore();
const themeStore = useThemeStore();
const settingsStore = useSettingsStore();
const dialog = useDialog();
const message = useMessage();

const activeSection = ref<SettingsSectionKey>(libraryStore.settingsInitialSection || "appearance");
const isRecording = ref(false);
const recordingPreview = ref("");
const recordBtnRef = ref<HTMLButtonElement | null>(null);
let unlistenCapture: UnlistenFn | null = null;
let ignoreRecordClickUntil = 0;
const dataInfo = ref<AppDataInfo | null>(null);
const storageStats = ref<StorageStats | null>(null);
const missingAnalysis = ref<MissingPathAnalysis | null>(null);

const isBackupBusy = ref(false);
const isMaintainingIcons = ref(false);
const isCleaningCache = ref(false);
const oldPathPrefix = ref("");
const newPathPrefix = ref("");

watch(
  () => libraryStore.settingsInitialSection,
  next => {
    if (next) {
      activeSection.value = next;
    }
  }
);

watch(activeSection, section => {
  if (section === "data") {
    void loadDataDiagnostics();
  } else if (section === "hotkeys") {
    void settingsStore.refreshHotkeyStatus();
  }
});

const navGroups: Array<{
  title: string;
  items: Array<{ key: SettingsSectionKey; label: string; icon: typeof Settings }>;
}> = [
  {
    title: "个性化",
    items: [
      { key: "appearance", label: "外观", icon: Palette },
      { key: "general", label: "常规", icon: Settings },
    ],
  },
  {
    title: "系统集成",
    items: [
      { key: "hotkeys", label: "快捷键", icon: Keyboard },
      { key: "startup", label: "启动与托盘", icon: PlayCircle },
    ],
  },
  {
    title: "维护",
    items: [
      { key: "data", label: "数据与备份", icon: Database },
      { key: "about", label: "关于与更新", icon: Info },
    ],
  },
];

const themeOptions: Array<{ label: string; value: ThemeMode }> = [
  { label: "浅色", value: "Light" },
  { label: "深色", value: "Dark" },
  { label: "跟随系统", value: "System" },
];

const densityOptions = [
  { label: "紧凑", value: "Small" },
  { label: "适中", value: "Medium" },
  { label: "宽松", value: "Large" },
];

const iconSizeOptions = [
  { label: "小 (32 px)", value: 32 },
  { label: "中 (40 px)", value: 40 },
  { label: "大 (48 px)", value: 48 },
];

const sortOptions = [
  { label: "默认排序", value: "Custom" },
  { label: "名称 (A-Z)", value: "Name" },
  { label: "启动频率", value: "LaunchCount" },
  { label: "最近启动", value: "LastLaunchedAt" },
];

const defaultTabOptions = computed<Array<SelectGroupOption | SelectOption>>(() => [
  {
    type: "group",
    label: "常用视图",
    key: "common",
    children: [
      { label: "全部", value: "all" },
      { label: "收藏", value: "favorites" },
      { label: "最近", value: "recent" },
    ],
  },
  {
    type: "group",
    label: "应用分类",
    key: "categories",
    children: libraryStore.categories.map(cat => ({
      label: cat.name,
      value: `category:${cat.id}`,
    })),
  },
]);

const defaultTabSelectValue = computed(() => {
  const cur = (settingsStore.settings.defaultTab || "all").trim();
  if (cur === "all" || cur === "favorites" || cur === "recent") return cur;
  if (cur.startsWith("category:")) {
    const id = Number(cur.slice("category:".length));
    if (Number.isInteger(id) && libraryStore.categories.some(c => c.id === id)) {
      return cur;
    }
  }
  return "all";
});

function handleDefaultTabChange(val: string) {
  void updateSimple({ defaultTab: val });
  libraryStore.applyTabKey(val);
}

const clickModeOptions = [
  { label: "双击启动（推荐）", value: "DoubleClick" },
  { label: "单击直接启动", value: "SingleClick" },
];

const builtinHotkeys = [
  { desc: "打开应用内快速启动面板", keys: "Ctrl + K" },
  { desc: "聚焦主界面搜索框", keys: "Ctrl + F" },
  { desc: "启动当前聚焦应用", keys: "Enter" },
  { desc: "以管理员身份启动当前聚焦应用", keys: "Ctrl + Enter" },
  { desc: "编辑当前聚焦应用信息", keys: "F2" },
];

const fallbackPreviewItems = [
  { name: "Visual Studio Code", short: "V", cat: "开发工具", iconSrc: null as string | null },
  { name: "Firefox Portable", short: "F", cat: "网络工具", iconSrc: null as string | null },
  { name: "Everything", short: "E", cat: "系统工具", iconSrc: null as string | null },
];

const livePreviewApps = computed(() => {
  if (libraryStore.softwareList.length >= 2) {
    return libraryStore.softwareList.slice(0, 3).map(s => ({
      name: s.name,
      short: s.name.slice(0, 1).toUpperCase(),
      cat: s.categoryName || "其他",
      iconSrc: resolveIconSrc(s.iconPath, s.iconCacheBust),
    }));
  }
  return fallbackPreviewItems;
});

const previewDensityPadding = computed(() => {
  if (libraryStore.cardSize === "Small") return "py-1.5";
  if (libraryStore.cardSize === "Large") return "py-3";
  return "py-2";
});

const currentSurfaceStyle = computed<SurfaceStyleSetting>(() => {
  const s = settingsStore.settings.surfaceStyle;
  return s === "Aura" || s === "Glass" || s === "Crisp" ? s : "Studio";
});

const currentSurfaceLabel = computed(() => {
  const found = SURFACE_STYLE_PRESETS.find(p => p.value === currentSurfaceStyle.value);
  return found ? found.label : "经典纯净 Studio";
});

const currentThemeLabel = computed(() => {
  const found = themeOptions.find(o => o.value === themeStore.mode);
  return found ? found.label : "浅色";
});

const appVersion = computed(() => dataInfo.value?.appVersion || "2.3.0");

function formatHotkeyDisplay(spec: string): string {
  return (spec || DEFAULT_HOTKEY).replace(/\+/g, " + ");
}

const displayHotkey = computed(() =>
  formatHotkeyDisplay(settingsStore.settings.globalHotkey || DEFAULT_HOTKEY)
);

const lastCheckedText = computed(() => {
  const raw = settingsStore.settings.lastUpdateCheckAt;
  if (!raw) return "支持 GitHub Releases API / Atom 免限流双通道检查更新";
  const d = new Date(raw);
  if (Number.isNaN(d.getTime())) return "支持 GitHub Releases 免限流检查更新";
  return `上次检查时间：${d.toLocaleString("zh-CN", { hour12: false })}`;
});

function selectSection(key: SettingsSectionKey) {
  stopRecording(true);
  activeSection.value = key;
  libraryStore.settingsInitialSection = key;
}

function formatBytes(bytes: number): string {
  if (!bytes || bytes <= 0) return "0 B";
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
}

function formatDateShort(iso: string): string {
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return iso;
  return d.toLocaleDateString("zh-CN");
}

async function updateSimple(patch: Partial<UserSettings>) {
  try {
    await settingsStore.saveSettings(patch);
  } catch (err) {
    message.error(String(err));
  }
}

function handleSurfaceStyleChange(style: SurfaceStyleSetting) {
  void settingsStore.saveSettings({ surfaceStyle: style }).catch(() => {});
}

function handleThemeChange(mode: ThemeMode) {
  themeStore.applyTheme(mode);
  void settingsStore.saveSettings({ theme: mode }).catch(() => {});
}

function handleAccentChange(hex: string) {
  if (!/^#[0-9a-fA-F]{6}$/.test(hex)) return;
  void settingsStore.saveSettings({ accentColor: hex }).catch(() => {});
}

async function handleToggleAutoStart(enabled: boolean) {
  try {
    await settingsStore.saveSettings({
      startWithWindows: enabled,
      startMinimizedToTray: enabled ? settingsStore.settings.startMinimizedToTray : false,
    });
    message.success(enabled ? "已开启开机自动启动" : "已关闭开机自动启动");
  } catch (err) {
    message.error(`设置开机自启失败: ${err}`);
  }
}

async function handleToggleHotkey(enabled: boolean) {
  try {
    await settingsStore.applyGlobalHotkey(
      enabled,
      settingsStore.settings.globalHotkey || DEFAULT_HOTKEY
    );
    message.success(
      enabled ? `已启用全局快捷键 (${displayHotkey.value})` : "已停用全局快捷键"
    );
  } catch (err) {
    void settingsStore.refreshHotkeyStatus();
    message.error(`${err}`);
  }
}

const MODIFIER_CODES = new Set([
  "ControlLeft",
  "ControlRight",
  "AltLeft",
  "AltRight",
  "ShiftLeft",
  "ShiftRight",
  "MetaLeft",
  "MetaRight",
]);

const CODE_KEY_MAP: Record<string, string> = {
  Space: "Space",
  Tab: "Tab",
  Enter: "Enter",
  NumpadEnter: "Enter",
  Backspace: "Backspace",
  Insert: "Insert",
  Delete: "Delete",
  Home: "Home",
  End: "End",
  PageUp: "PageUp",
  PageDown: "PageDown",
  ArrowUp: "Up",
  ArrowDown: "Down",
  ArrowLeft: "Left",
  ArrowRight: "Right",
  Backquote: "`",
  Minus: "-",
  Equal: "=",
  BracketLeft: "[",
  BracketRight: "]",
  Backslash: "\\",
  Semicolon: ";",
  Quote: "'",
  Comma: ",",
  Period: ".",
  Slash: "/",
};

function formatKeyCode(code: string): string | null {
  if (CODE_KEY_MAP[code]) return CODE_KEY_MAP[code];
  if (code.startsWith("Key") && code.length === 4) {
    return code.slice(3).toUpperCase();
  }
  if (code.startsWith("Digit") && code.length === 6) {
    return code.slice(5);
  }
  if (code.startsWith("Numpad") && code.length === 7 && /[0-9]/.test(code[6])) {
    return code;
  }
  if (/^F([1-9]|1[0-2])$/.test(code)) {
    return code;
  }
  return null;
}

function collectActiveMods(e: KeyboardEvent): string[] {
  const mods: string[] = [];
  if (e.ctrlKey) mods.push("Ctrl");
  if (e.altKey) mods.push("Alt");
  if (e.shiftKey) mods.push("Shift");
  if (e.metaKey) mods.push("Win");
  return mods;
}

function onRecordKeydown(e: KeyboardEvent) {
  e.preventDefault();
  e.stopImmediatePropagation();

  if (e.code === "Escape") {
    ignoreRecordClickUntil = Date.now() + 250;
    stopRecording(true);
    recordBtnRef.value?.blur();
    return;
  }

  const mods = collectActiveMods(e);
  if (MODIFIER_CODES.has(e.code)) {
    recordingPreview.value = mods.length > 0 ? `${mods.join(" + ")} + ...` : "";
    return;
  }

  if (mods.length === 0) {
    message.warning("请至少按住一个修饰键（Ctrl / Alt / Shift / Win）");
    return;
  }

  const mainKey = formatKeyCode(e.code);
  if (!mainKey) {
    message.warning(`暂不支持该按键 (${e.code})，请尝试字母、数字、方向键、F1-F12 或 Space`);
    return;
  }

  const combo = [...mods, mainKey].join("+");
  ignoreRecordClickUntil = Date.now() + 250;
  stopRecording(false);
  recordBtnRef.value?.blur();
  void applyHotkey(combo);
}

function onRecordKeyup(e: KeyboardEvent) {
  e.preventDefault();
  e.stopImmediatePropagation();
  if (!isRecording.value) return;
  const mods = collectActiveMods(e);
  recordingPreview.value = mods.length > 0 ? `${mods.join(" + ")} + ...` : "";
}

function onRecordWindowBlur() {
  if (isRecording.value) {
    stopRecording(true);
  }
}

async function applyHotkey(combo: string) {
  if (isRecording.value) {
    stopRecording(false, true);
  }
  try {
    await settingsStore.applyGlobalHotkey(true, combo);
    message.success(`全局快捷键已更新并生效：${formatHotkeyDisplay(combo)}`);
  } catch (err) {
    await settingsStore.resumeHotkey();
    await settingsStore.refreshHotkeyStatus();
    message.error(`${err}`);
  }
}

async function retryCurrentHotkey() {
  await applyHotkey(settingsStore.settings.globalHotkey || DEFAULT_HOTKEY);
}

async function resetHotkey() {
  await applyHotkey(DEFAULT_HOTKEY);
}

function toggleRecording() {
  if (Date.now() < ignoreRecordClickUntil) return;
  if (isRecording.value) {
    stopRecording(true);
    return;
  }
  void startRecording();
}

function startRecording() {
  if (!settingsStore.settings.hotkeyEnabled || isRecording.value) return;
  isRecording.value = true;
  recordingPreview.value = "";
  document.body.dataset.recordingHotkey = "true";
  recordBtnRef.value?.blur();

  // ALWAYS keep DOM keydown/keyup active for single modifiers (Alt/Ctrl/Shift/Win) & single keys (Space),
  // while WebView2 AcceleratorKeyPressed intercepts OS/browser combos like Alt+Space, Alt+F4, Ctrl+W, etc.
  window.addEventListener("keydown", onRecordKeydown, true);
  window.addEventListener("keyup", onRecordKeyup, true);
  window.addEventListener("blur", onRecordWindowBlur);
  void settingsStore.setHotkeyRecording(true, false);
}

function stopRecording(shouldResume = true, notifyBackend = true) {
  if (!isRecording.value) return;
  isRecording.value = false;
  recordingPreview.value = "";
  delete document.body.dataset.recordingHotkey;
  window.removeEventListener("keydown", onRecordKeydown, true);
  window.removeEventListener("keyup", onRecordKeyup, true);
  window.removeEventListener("blur", onRecordWindowBlur);
  if (notifyBackend) {
    void settingsStore
      .setHotkeyRecording(false, shouldResume && settingsStore.settings.hotkeyEnabled)
      .then(() => settingsStore.refreshHotkeyStatus());
  }
}

async function loadDataDiagnostics() {
  if (!isTauri()) return;
  try {
    const [stats, analysis] = await Promise.all([
      invoke<StorageStats>("get_storage_stats"),
      invoke<MissingPathAnalysis>("analyze_missing_paths"),
    ]);
    storageStats.value = stats;
    missingAnalysis.value = analysis;
  } catch (err) {
    console.warn("Failed to load storage diagnostics:", err);
  }
}

async function handleRefreshIcons() {
  isMaintainingIcons.value = true;
  try {
    const count = await libraryStore.refreshMissingIcons();
    await loadDataDiagnostics();
    message.success(count > 0 ? `已成功提取并补全 ${count} 个应用图标` : "所有有效路径应用均已有缓存图标");
  } finally {
    isMaintainingIcons.value = false;
  }
}

async function handleCleanupOrphans() {
  if (!isTauri()) return;
  isCleaningCache.value = true;
  try {
    const res = await invoke<CleanupResult>("cleanup_orphan_icons");
    await loadDataDiagnostics();
    message.success(`已清理 ${res.removedCount} 个孤立图标文件，释放 ${formatBytes(res.freedBytes)}`);
  } catch (err) {
    message.error(`清理缓存失败: ${err}`);
  } finally {
    isCleaningCache.value = false;
  }
}

async function handleExportBackup() {
  if (!isTauri()) {
    message.info("请在桌面客户端中导出备份包");
    return;
  }
  isBackupBusy.value = true;
  try {
    const res = await invoke<BackupSummary | null>("export_backup_archive");
    if (res) {
      message.success(
        `全量备份已保存（含 ${res.softwareCount} 款应用、${res.categoriesCount} 个分类与 ${res.iconsCount} 个图标）`
      );
    }
  } catch (err) {
    message.error(`导出备份失败: ${err}`);
  } finally {
    isBackupBusy.value = false;
  }
}

function handleRestoreBackup() {
  if (!isTauri()) {
    message.info("请在桌面客户端中恢复备份包");
    return;
  }
  dialog.warning({
    title: "从备份包恢复",
    content: "恢复将使用备份包中的软件库与设置替换当前数据（系统会自动在 data/backups/ 下生成当前数据的安全回滚备份）。是否继续选择备份文件？",
    positiveText: "选择备份文件",
    negativeText: "取消",
    onPositiveClick: async () => {
      isBackupBusy.value = true;
      try {
        const res = await invoke<BackupSummary | null>("restore_backup_archive");
        if (res) {
          await settingsStore.loadSettings();
          await libraryStore.loadFromBackend();
          await loadDataDiagnostics();
          message.success(`成功恢复 ${res.softwareCount} 款应用与全部个性化配置`);
        }
      } catch (err) {
        message.error(`恢复备份失败: ${err}`);
      } finally {
        isBackupBusy.value = false;
      }
    },
  });
}

async function handleExportJson() {
  if (!isTauri()) {
    message.info("请在桌面客户端中导出 JSON 清单");
    return;
  }
  isBackupBusy.value = true;
  try {
    const res = await invoke<BackupSummary | null>("export_software_json");
    if (res) {
      message.success(`已导出 ${res.softwareCount} 款应用至 JSON 清单`);
    }
  } catch (err) {
    message.error(`导出 JSON 失败: ${err}`);
  } finally {
    isBackupBusy.value = false;
  }
}

async function handleImportJson() {
  if (!isTauri()) {
    message.info("请在桌面客户端中导入 JSON 清单");
    return;
  }
  isBackupBusy.value = true;
  try {
    const count = await invoke<number | null>("import_software_json");
    if (count !== null) {
      await libraryStore.loadFromBackend();
      await loadDataDiagnostics();
      message.success(
        count > 0 ? `成功合并导入 ${count} 款新便携应用` : "清单中的应用均已存在于当前库中"
      );
    }
  } catch (err) {
    message.error(`导入 JSON 失败: ${err}`);
  } finally {
    isBackupBusy.value = false;
  }
}

async function applyPathRepair(oldPref: string, newPref: string) {
  if (!isTauri()) return;
  try {
    const updated = await invoke<number>("batch_repair_paths", {
      oldPrefix: oldPref.trim(),
      newPrefix: newPref.trim(),
    });
    if (updated > 0) {
      await libraryStore.loadFromBackend();
      await loadDataDiagnostics();
      oldPathPrefix.value = "";
      newPathPrefix.value = "";
      message.success(`已批量修复 ${updated} 款应用的路径前缀`);
    } else {
      message.info("未匹配到包含该原路径前缀的应用");
    }
  } catch (err) {
    message.error(`路径替换失败: ${err}`);
  }
}

const isUpdateInstaller = computed(() =>
  !!settingsStore.updateInfo?.assetName?.toLowerCase().endsWith(".exe")
);

const isReadyExe = computed(() => {
  const name = settingsStore.downloadProgress?.fileName || settingsStore.downloadProgress?.filePath || "";
  return name.toLowerCase().endsWith(".exe");
});

async function handleManualCheckUpdate() {
  settingsStore.resetDownloadState();
  const res = await settingsStore.checkForUpdates(true);
  if (!res) return;
  if (res.errorMessage) {
    message.warning(res.errorMessage);
  } else if (res.hasUpdate) {
    message.info(`发现新版本 ${res.latestVersion}`);
  } else {
    message.success(`当前已是最新版本 (${res.currentVersion})`);
  }
}

async function handleStartInAppUpdate() {
  try {
    const saved = await settingsStore.startInAppUpdate(true);
    if (saved && !saved.toLowerCase().endsWith(".exe")) {
      message.success("更新包下载完成，点击「打开所在目录」即可解压替换");
    }
  } catch (err) {
    const msg = String(err);
    if (!msg.includes("已取消")) {
      message.error(`软件内下载失败：${msg}`);
    }
  }
}

async function handleCancelInAppUpdate() {
  try {
    await settingsStore.cancelInAppUpdate();
    message.info("已取消更新下载");
  } catch (err) {
    message.error(String(err));
  }
}

async function handleInstallDownloadedUpdate() {
  try {
    await settingsStore.installDownloadedUpdate();
  } catch (err) {
    message.error(`启动安装程序失败：${err}`);
  }
}

async function handleRevealDownloadedUpdate() {
  try {
    await settingsStore.revealDownloadedUpdate();
  } catch (err) {
    message.error(`打开目录失败：${err}`);
  }
}

async function skipVersion(version: string) {
  await updateSimple({ skippedVersion: version });
  message.info(`已忽略 ${version} 的自动更新角标提醒`);
}

function openRepoUrl() {
  void settingsStore.openExternalUrl(dataInfo.value?.repoUrl || DEFAULT_REPO_URL);
}

function openIssuesUrl() {
  const base = dataInfo.value?.repoUrl || DEFAULT_REPO_URL;
  void settingsStore.openExternalUrl(`${base}/issues`);
}

function openDataDir() {
  if (dataInfo.value?.settingsPath) {
    void libraryStore.openFolder(dataInfo.value.settingsPath);
  }
}

function openScanner() {
  emit("back");
  libraryStore.isScannerModalOpen = true;
}

function handleBack() {
  stopRecording(true);
  emit("back");
}

onMounted(async () => {
  void settingsStore.refreshHotkeyStatus();
  if (!isTauri()) return;
  try {
    unlistenCapture = await listen<{ kind: string; value?: string }>(
      "hotkey-capture-event",
      event => {
        if (!isRecording.value) return;
        const payload = event.payload;
        if (!payload) return;
        switch (payload.kind) {
          case "preview":
            recordingPreview.value = payload.value || "";
            break;
          case "complete":
            if (payload.value) {
              ignoreRecordClickUntil = Date.now() + 250;
              stopRecording(false, false);
              void applyHotkey(payload.value);
            }
            break;
          case "cancelled":
            ignoreRecordClickUntil = Date.now() + 250;
            stopRecording(false, false);
            void settingsStore.refreshHotkeyStatus();
            break;
          case "error":
            if (payload.value) {
              message.warning(payload.value);
            }
            break;
        }
      }
    );
  } catch (err) {
    console.warn("Failed to listen for hotkey-capture-event:", err);
  }
  try {
    dataInfo.value = await invoke<AppDataInfo>("get_app_data_info");
    await loadDataDiagnostics();
  } catch {
    // Ignore info fetch failure
  }
});

onUnmounted(() => {
  if (unlistenCapture) {
    unlistenCapture();
    unlistenCapture = null;
  }
  stopRecording(true);
});
</script>
