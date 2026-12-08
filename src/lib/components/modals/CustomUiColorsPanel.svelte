<script lang="ts">
  import { appState } from '$lib/stores/appState.svelte';
  import { PALETTES, type CustomColorMode, type CustomColorTokenKey } from '$lib/types';
  import {
    ACCENT_PRESET_COLORS,
    BASE_THEME_TOKEN_DEFAULTS,
    CUSTOM_COLOR_TOKEN_METADATA,
    SURFACE_PRESET_COLORS,
    hexToRgb,
    isDarkBaseTheme,
    parseHexColor,
    parseRgbColor,
  } from '$lib/utils/customColors';
  import { RotateCcw, Palette, AlertTriangle, Check } from '@lucide/svelte';

  let selectedTokenKey = $state<CustomColorTokenKey>('accent');
  let hexInput = $state<string>('');
  let rgbR = $state<string>('');
  let rgbG = $state<string>('');
  let rgbB = $state<string>('');
  let validationError = $state<string | null>(null);

  const activeBaseId = $derived(appState.activeBaseThemeId);
  const activePaletteInfo = $derived(PALETTES.find((p) => p.id === activeBaseId) ?? PALETTES[0]);
  const customization = $derived(appState.currentThemeCustomization);
  const currentMode = $derived<CustomColorMode>(customization?.mode ?? 'simple');
  const isCustomized = $derived(appState.isCurrentThemeCustomized);
  const hasSavedOverride = $derived(appState.hasSavedCustomColorsForCurrentTheme);
  const effectiveTokens = $derived(appState.effectiveColorTokens);
  const contrastSummary = $derived(appState.customPaletteContrast);

  const activeEditingKey = $derived<CustomColorTokenKey>(
    currentMode === 'simple' ? 'accent' : selectedTokenKey,
  );
  const activeEditingMeta = $derived(
    CUSTOM_COLOR_TOKEN_METADATA.find((m) => m.key === activeEditingKey) ?? CUSTOM_COLOR_TOKEN_METADATA[0],
  );
  const activeEditingHex = $derived(effectiveTokens[activeEditingKey]);

  const activePresets = $derived.by(() => {
    if (activeEditingKey === 'accent') return ACCENT_PRESET_COLORS;
    const isDark = isDarkBaseTheme(activeBaseId);
    if (activeEditingKey === 'bgPrimary' || activeEditingKey === 'bgSecondary' || activeEditingKey === 'surface') {
      return isDark ? SURFACE_PRESET_COLORS.dark : SURFACE_PRESET_COLORS.light;
    }
    if (activeEditingKey === 'textPrimary' || activeEditingKey === 'textSecondary') {
      return isDark
        ? ['#F8FAFC', '#F1F5F9', '#CBD5E1', '#94A3B8', '#ECFDF5', '#FDF2F4']
        : ['#1E1233', '#0C2338', '#2C221E', '#334155', '#5A4B70', '#5C4C44'];
    }
    return isDark
      ? ['#334155', '#475569', '#273647', '#1D3652', '#254233', '#4D2737']
      : ['#DDD3EE', '#C6D4E1', '#E6DCF5', '#EEE6FB', '#CBE1F2', '#FAEED9'];
  });

  // Sync text inputs whenever active base theme, mode, selected token, or applied hex changes
  $effect(() => {
    const hex = activeEditingHex;
    hexInput = hex;
    const rgb = hexToRgb(hex);
    if (rgb) {
      rgbR = String(rgb.r);
      rgbG = String(rgb.g);
      rgbB = String(rgb.b);
    }
    validationError = null;
  });

  function isTokenOverridden(key: CustomColorTokenKey): boolean {
    if (!isCustomized || !customization) return false;
    if (customization.mode === 'simple') {
      return key === 'accent' && Boolean(customization.simpleAccent);
    }
    return Boolean(customization.tokens[key]);
  }

  function applyValidHex(normalizedHex: string) {
    validationError = null;
    if (currentMode === 'simple') {
      appState.setSimpleCustomAccent(normalizedHex);
    } else {
      appState.setCustomColorToken(activeEditingKey, normalizedHex);
    }
  }

  function handleNativeColorInput(e: Event) {
    const val = (e.currentTarget as HTMLInputElement).value;
    const parsed = parseHexColor(val);
    if (parsed) {
      applyValidHex(parsed);
    }
  }

  function handleHexCommit() {
    const parsed = parseHexColor(hexInput);
    if (!parsed) {
      validationError = 'Enter a valid 3- or 6-digit HEX color (e.g. #8B5CF6).';
      return;
    }
    applyValidHex(parsed);
  }

  function handleHexInputChange(e: Event) {
    hexInput = (e.currentTarget as HTMLInputElement).value;
    const parsed = parseHexColor(hexInput);
    if (parsed) {
      validationError = null;
    }
  }

  function handleRgbCommit() {
    const parsed = parseRgbColor(rgbR, rgbG, rgbB);
    if (!parsed) {
      validationError = 'RGB values must be whole numbers between 0 and 255.';
      return;
    }
    applyValidHex(parsed);
  }

  function handleModeSwitch(mode: CustomColorMode) {
    appState.setCustomColorMode(mode);
    if (mode === 'simple') {
      selectedTokenKey = 'accent';
    }
  }
</script>

<div
  class="pt-4 border-t space-y-3.5"
  style="border-color: var(--border-subtle);"
  data-testid="custom-ui-colors-panel"
>
  <!-- Panel Header & Palette Status -->
  <div class="flex flex-wrap items-start justify-between gap-2">
    <div>
      <div class="flex items-center gap-2">
        <Palette size={14} style="color: var(--accent);" />
        <span class="font-semibold text-xs" style="color: var(--text-primary);">Custom UI Colors</span>
        <span
          class="text-[10px] px-1.5 py-0.5 rounded-full font-semibold"
          data-testid="custom-colors-status-badge"
          style={isCustomized
            ? 'background-color: var(--accent-light); color: var(--accent-text);'
            : 'background-color: var(--border-subtle); color: var(--text-secondary);'}
        >
          {activePaletteInfo.name} · {isCustomized ? 'Customized' : 'Default'}
        </span>
      </div>
      <p class="text-[11px] mt-0.5" style="color: var(--text-secondary);">
        Tailor accent highlights or individual UI colors while keeping {activePaletteInfo.name} as your base theme.
      </p>
    </div>

    <div class="flex items-center gap-1.5 shrink-0">
      {#if !isCustomized && hasSavedOverride}
        <button
          type="button"
          onclick={() => appState.applySavedCustomColorsForCurrentTheme()}
          data-testid="apply-saved-custom-colors-btn"
          class="px-2.5 py-1 rounded-lg text-[11px] font-medium border cursor-pointer transition-colors"
          style="background-color: var(--bg-sidebar-active); border-color: var(--accent); color: var(--accent-text);"
        >
          Apply saved colors
        </button>
      {/if}
      {#if isCustomized}
        <button
          type="button"
          onclick={() => appState.restoreThemeDefaults()}
          data-testid="restore-theme-defaults-btn"
          class="px-2.5 py-1 rounded-lg text-[11px] font-medium border cursor-pointer transition-colors hover:opacity-90"
          style="background-color: var(--bg-input); border-color: var(--border-subtle); color: var(--text-primary);"
          title="Temporarily restore base theme defaults while keeping saved palette"
        >
          Restore Defaults
        </button>
      {/if}
      {#if isCustomized || hasSavedOverride}
        <button
          type="button"
          onclick={() => appState.resetCustomPaletteForCurrentTheme()}
          data-testid="reset-custom-palette-btn"
          class="px-2.5 py-1 rounded-lg text-[11px] font-medium border cursor-pointer transition-colors flex items-center gap-1 hover:opacity-90"
          style="background-color: var(--bg-input); border-color: var(--border-subtle); color: var(--text-secondary);"
          title="Clear all custom colors for this theme"
        >
          <RotateCcw size={11} />
          Reset Palette
        </button>
      {/if}
    </div>
  </div>

  <!-- Mode Selector (Simple vs Advanced) -->
  <div
    class="p-3.5 rounded-xl border space-y-3.5"
    style="background-color: var(--bg-input); border-color: var(--border-subtle);"
  >
    <div class="flex items-center justify-between gap-3">
      <div>
        <span class="font-semibold text-xs block" style="color: var(--text-primary);">Customization Mode</span>
        <span class="text-[11px]" style="color: var(--text-tertiary);">
          {currentMode === 'simple'
            ? 'Pick one accent color; complementary states & contrast text adapt automatically.'
            : 'Adjust individual background, surface, text, border, hover, and selection tokens.'}
        </span>
      </div>
      <div
        class="inline-flex rounded-lg p-0.5 border shrink-0"
        style="background-color: var(--bg-modal); border-color: var(--border-subtle);"
        role="group"
        aria-label="Custom UI Colors Mode"
      >
        <button
          type="button"
          onclick={() => handleModeSwitch('simple')}
          aria-pressed={currentMode === 'simple'}
          data-testid="custom-mode-simple-btn"
          class="px-2.5 py-1 rounded-md text-[11px] font-medium cursor-pointer transition-colors"
          style={currentMode === 'simple'
            ? 'background-color: var(--bg-sidebar-active); color: var(--accent-text); font-weight: 600;'
            : 'color: var(--text-secondary);'}
        >
          Simple
        </button>
        <button
          type="button"
          onclick={() => handleModeSwitch('advanced')}
          aria-pressed={currentMode === 'advanced'}
          data-testid="custom-mode-advanced-btn"
          class="px-2.5 py-1 rounded-md text-[11px] font-medium cursor-pointer transition-colors"
          style={currentMode === 'advanced'
            ? 'background-color: var(--bg-sidebar-active); color: var(--accent-text); font-weight: 600;'
            : 'color: var(--text-secondary);'}
        >
          Advanced
        </button>
      </div>
    </div>

    <!-- Advanced Mode Token Grid Selector -->
    {#if currentMode === 'advanced'}
      <div class="grid grid-cols-1 sm:grid-cols-3 gap-2" data-testid="advanced-color-token-list">
        {#each CUSTOM_COLOR_TOKEN_METADATA as tokenMeta}
          {@const selected = selectedTokenKey === tokenMeta.key}
          {@const overridden = isTokenOverridden(tokenMeta.key)}
          {@const tokenHex = effectiveTokens[tokenMeta.key]}
          <div
            role="button"
            tabindex="0"
            data-testid={`token-item-${tokenMeta.key}`}
            onclick={() => { selectedTokenKey = tokenMeta.key; }}
            onkeydown={(e) => {
              if (e.key === 'Enter' || e.key === ' ') {
                e.preventDefault();
                selectedTokenKey = tokenMeta.key;
              }
            }}
            class="p-2 rounded-lg border text-left cursor-pointer transition-all flex items-center justify-between gap-2 {selected ? 'ring-1 ring-[var(--accent)]' : 'hover:border-[var(--border)]'}"
            style={selected
              ? 'background-color: var(--bg-sidebar-active); border-color: var(--accent);'
              : 'background-color: var(--bg-modal); border-color: var(--border-subtle);'}
          >
            <div class="flex items-center gap-2 min-w-0">
              <span
                class="w-4 h-4 rounded-md border shrink-0 shadow-2xs"
                style="background-color: {tokenHex}; border-color: var(--border);"
              ></span>
              <div class="min-w-0">
                <div class="text-[11px] font-medium truncate" style="color: var(--text-primary);">
                  {tokenMeta.label}
                </div>
                <div class="text-[10px] font-mono truncate" style="color: var(--text-tertiary);">
                  {tokenHex}{overridden ? ' · Custom' : ''}
                </div>
              </div>
            </div>
            {#if overridden}
              <button
                type="button"
                onclick={(e) => {
                  e.stopPropagation();
                  appState.resetCustomColorToken(tokenMeta.key);
                }}
                data-testid={`reset-token-${tokenMeta.key}`}
                class="p-1 rounded-md cursor-pointer shrink-0 hover:bg-black/10 dark:hover:bg-white/10"
                style="color: var(--text-secondary);"
                title={`Reset ${tokenMeta.label} to ${activePaletteInfo.name} default (${BASE_THEME_TOKEN_DEFAULTS[activeBaseId][tokenMeta.key]})`}
                aria-label={`Reset ${tokenMeta.label}`}
              >
                <RotateCcw size={11} />
              </button>
            {/if}
          </div>
        {/each}
      </div>
    {/if}

    <!-- Active Color Editor Controls (Native Picker + HEX + RGB + Presets + Reset) -->
    <div
      class="p-3 rounded-xl border space-y-3"
      style="background-color: var(--bg-modal); border-color: var(--border-subtle);"
      data-testid="custom-color-editor"
    >
      <div class="flex items-center justify-between gap-2">
        <div>
          <span class="text-xs font-semibold block" style="color: var(--text-primary);">
            {currentMode === 'simple' ? 'Primary Accent Color' : activeEditingMeta.label}
          </span>
          <span class="text-[11px]" style="color: var(--text-tertiary);">
            {activeEditingMeta.purpose}
          </span>
        </div>
        {#if isTokenOverridden(activeEditingKey)}
          <button
            type="button"
            onclick={() => appState.resetCustomColorToken(activeEditingKey)}
            data-testid="reset-active-color-btn"
            class="px-2 py-1 rounded-md text-[11px] font-medium border cursor-pointer flex items-center gap-1 shrink-0"
            style="background-color: var(--bg-input); border-color: var(--border-subtle); color: var(--text-secondary);"
          >
            <RotateCcw size={11} />
            Reset Color
          </button>
        {/if}
      </div>

      <div class="flex flex-wrap items-end gap-3">
        <!-- Native Picker -->
        <label class="flex flex-col gap-1 cursor-pointer">
          <span class="text-[10px] font-medium uppercase tracking-wider" style="color: var(--text-tertiary);">Picker</span>
          <input
            type="color"
            value={activeEditingHex}
            oninput={handleNativeColorInput}
            data-testid="custom-color-native-picker"
            aria-label={`${activeEditingMeta.label} color picker`}
            class="w-9 h-8 p-0.5 rounded-lg border cursor-pointer bg-transparent"
            style="border-color: var(--border);"
          />
        </label>

        <!-- HEX Input -->
        <div class="flex flex-col gap-1">
          <label for="custom-color-hex" class="text-[10px] font-medium uppercase tracking-wider" style="color: var(--text-tertiary);">
            HEX
          </label>
          <div class="flex items-center gap-1.5">
            <input
              id="custom-color-hex"
              type="text"
              value={hexInput}
              oninput={handleHexInputChange}
              onblur={handleHexCommit}
              onkeydown={(e) => { if (e.key === 'Enter') handleHexCommit(); }}
              placeholder="#8B5CF6"
              maxlength={7}
              data-testid="custom-color-hex-input"
              class="w-24 h-8 px-2 rounded-lg border text-xs font-mono focus:outline-none focus:ring-1 focus:ring-[var(--border-focus)]"
              style="background-color: var(--bg-input); border-color: var(--border); color: var(--text-primary);"
            />
            <button
              type="button"
              onclick={handleHexCommit}
              data-testid="custom-color-hex-apply"
              class="h-8 px-2.5 rounded-lg text-[11px] font-medium border cursor-pointer transition-colors"
              style="background-color: var(--bg-input); border-color: var(--border-subtle); color: var(--text-primary);"
            >
              Apply
            </button>
          </div>
        </div>

        <!-- RGB Inputs -->
        <div class="flex flex-col gap-1">
          <span class="text-[10px] font-medium uppercase tracking-wider" style="color: var(--text-tertiary);">
            RGB (0–255)
          </span>
          <div class="flex items-center gap-1">
            <input
              type="number"
              min="0"
              max="255"
              step="1"
              bind:value={rgbR}
              onblur={handleRgbCommit}
              onkeydown={(e) => { if (e.key === 'Enter') handleRgbCommit(); }}
              aria-label="Red channel"
              data-testid="custom-color-rgb-r"
              class="w-14 h-8 px-1.5 rounded-lg border text-xs font-mono text-center focus:outline-none focus:ring-1 focus:ring-[var(--border-focus)]"
              style="background-color: var(--bg-input); border-color: var(--border); color: var(--text-primary);"
            />
            <input
              type="number"
              min="0"
              max="255"
              step="1"
              bind:value={rgbG}
              onblur={handleRgbCommit}
              onkeydown={(e) => { if (e.key === 'Enter') handleRgbCommit(); }}
              aria-label="Green channel"
              data-testid="custom-color-rgb-g"
              class="w-14 h-8 px-1.5 rounded-lg border text-xs font-mono text-center focus:outline-none focus:ring-1 focus:ring-[var(--border-focus)]"
              style="background-color: var(--bg-input); border-color: var(--border); color: var(--text-primary);"
            />
            <input
              type="number"
              min="0"
              max="255"
              step="1"
              bind:value={rgbB}
              onblur={handleRgbCommit}
              onkeydown={(e) => { if (e.key === 'Enter') handleRgbCommit(); }}
              aria-label="Blue channel"
              data-testid="custom-color-rgb-b"
              class="w-14 h-8 px-1.5 rounded-lg border text-xs font-mono text-center focus:outline-none focus:ring-1 focus:ring-[var(--border-focus)]"
              style="background-color: var(--bg-input); border-color: var(--border); color: var(--text-primary);"
            />
          </div>
        </div>
      </div>

      {#if validationError}
        <p class="text-[11px] font-medium text-red-500" role="alert" data-testid="custom-color-validation-error">
          {validationError}
        </p>
      {/if}

      <!-- Preset Suggestions -->
      <div class="flex flex-wrap items-center gap-1.5 pt-1">
        <span class="text-[10px] font-medium mr-1" style="color: var(--text-tertiary);">Presets:</span>
        {#each activePresets as presetHex}
          {@const selectedPreset = activeEditingHex.toUpperCase() === presetHex.toUpperCase()}
          <button
            type="button"
            onclick={() => applyValidHex(presetHex)}
            title={presetHex}
            aria-label={`Apply preset ${presetHex}`}
            data-testid={`preset-swatch-${presetHex.replace('#', '')}`}
            class="w-5 h-5 rounded-full border cursor-pointer transition-transform hover:scale-110 flex items-center justify-center {selectedPreset ? 'ring-2 ring-[var(--accent)] ring-offset-1 ring-offset-[var(--bg-modal)]' : ''}"
            style="background-color: {presetHex}; border-color: var(--border);"
          >
            {#if selectedPreset}
              <Check size={10} style="color: {activeEditingKey === 'accent' ? 'var(--accent-contrast)' : 'var(--accent)'};" />
            {/if}
          </button>
        {/each}
      </div>
    </div>

    <!-- Accessibility & Contrast Check -->
    <div
      class="flex flex-wrap items-center justify-between gap-2 px-3 py-2 rounded-lg border text-[11px]"
      style="background-color: var(--bg-modal); border-color: var(--border-subtle);"
      data-testid="custom-color-contrast-summary"
    >
      <div class="flex flex-wrap items-center gap-2">
        {#if contrastSummary.warnings.length > 0}
          <AlertTriangle size={13} class="text-amber-500 shrink-0" />
          <span style="color: var(--text-primary);">{contrastSummary.warnings[0]}</span>
        {:else}
          <span style="color: var(--text-secondary);">
            Readability contrast: Text/BG <strong style="color: var(--text-primary);">{contrastSummary.textOnBgRatio}:1</strong> · Text/Surface <strong style="color: var(--text-primary);">{contrastSummary.textOnSurfaceRatio}:1</strong>
          </span>
        {/if}
      </div>
      {#if contrastSummary.warnings.length > 0}
        <button
          type="button"
          onclick={() => appState.fixCustomPaletteContrast()}
          data-testid="fix-palette-contrast-btn"
          class="px-2 py-0.5 rounded-md font-medium border cursor-pointer"
          style="background-color: var(--bg-sidebar-active); border-color: var(--accent); color: var(--accent-text);"
        >
          Auto-fix text contrast
        </button>
      {/if}
    </div>
  </div>
</div>
