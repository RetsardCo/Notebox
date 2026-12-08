<script lang="ts">
  import { appState } from '$lib/stores/appState.svelte';
  import { PALETTES, type MigrationPreflightReport } from '$lib/types';
  import CustomUiColorsPanel from './CustomUiColorsPanel.svelte';
  import {
    X,
    Folder,
    Keyboard,
    Info,
    Check,
    Palette,
    SlidersHorizontal,
    Type,
    HardDrive,
    Copy,
    Search,
    FileText,
  } from '@lucide/svelte';

  type SettingsCategory = 'general' | 'appearance' | 'editor' | 'storage' | 'shortcuts' | 'about';

  let activeCategory = $state<SettingsCategory>('general');
  let shortcutSearch = $state('');
  let copiedVault = $state(false);
  let copiedTimer: ReturnType<typeof setTimeout> | null = null;
  let preflightReport = $state<MigrationPreflightReport | null>(null);
  let isCheckingPreflight = $state(false);

  async function checkMigrationPreflight() {
    if (isCheckingPreflight) return;
    isCheckingPreflight = true;
    try {
      preflightReport = await appState.getMigrationPreflight();
    } catch (e) {
      appState.pushToast({
        type: 'error',
        message: 'Migration preflight check failed.',
        detail: e instanceof Error ? e.message : String(e),
      });
    } finally {
      isCheckingPreflight = false;
    }
  }

  async function confirmAndRunMigration() {
    const confirmed = await appState.confirm({
      title: 'Migrate Legacy Vault to Installed Storage',
      message: 'Copy and SHA-256 verify your notes into local installed application storage? Your original legacy vault folder will remain intact as a backup.',
      detail: preflightReport
        ? `${preflightReport.file_count} files (${Math.ceil(preflightReport.total_bytes / 1024)} KB) -> ${preflightReport.destination_path}`
        : undefined,
      confirmText: 'Migrate Vault',
      cancelText: 'Cancel',
    });
    if (!confirmed) return;
    const ok = await appState.migrateLegacyVault();
    if (ok) {
      preflightReport = null;
    }
  }

  async function confirmAndRollbackMigration() {
    const confirmed = await appState.confirm({
      title: 'Roll Back to Previous Vault',
      message: 'Switch configuration back to your preserved legacy vault folder? Your current installed vault folder will be archived rather than deleted.',
      detail: appState.previousVaultPath ?? undefined,
      confirmText: 'Roll Back',
      cancelText: 'Cancel',
      destructive: true,
    });
    if (!confirmed) return;
    await appState.rollbackVaultMigration();
  }

  const VAULT_MODE_LABELS: Record<string, { label: string; badgeClass: string }> = {
    portable: {
      label: 'Portable Mode',
      badgeClass: 'text-purple-600 dark:text-purple-400 bg-purple-500/10',
    },
    installed_config: {
      label: 'Installed Vault',
      badgeClass: 'text-emerald-600 dark:text-emerald-400 bg-emerald-500/10',
    },
    first_launch: {
      label: 'Installed Vault (First Launch)',
      badgeClass: 'text-emerald-600 dark:text-emerald-400 bg-emerald-500/10',
    },
    legacy_documents: {
      label: 'Legacy Documents Vault',
      badgeClass: 'text-blue-600 dark:text-blue-400 bg-blue-500/10',
    },
    env_override: {
      label: 'Environment Override',
      badgeClass: 'text-amber-600 dark:text-amber-400 bg-amber-500/10',
    },
  };

  let vaultModeInfo = $derived(
    VAULT_MODE_LABELS[appState.vaultMode] || VAULT_MODE_LABELS.first_launch,
  );

  const categories: { id: SettingsCategory; label: string; icon: any }[] = [
    { id: 'general', label: 'General', icon: SlidersHorizontal },
    { id: 'appearance', label: 'Appearance', icon: Palette },
    { id: 'editor', label: 'Editor', icon: Type },
    { id: 'storage', label: 'Storage', icon: HardDrive },
    { id: 'shortcuts', label: 'Shortcuts', icon: Keyboard },
    { id: 'about', label: 'About', icon: Info },
  ];

  interface ShortcutItem {
    group: string;
    key: string;
    desc: string;
  }

  const allShortcuts: ShortcutItem[] = [
    // Navigation
    { group: 'Navigation', key: 'Ctrl + N', desc: 'Create New Note' },
    { group: 'Navigation', key: 'Ctrl + T', desc: 'New Scratch Tab' },
    { group: 'Navigation', key: 'Ctrl + W', desc: 'Close Active Tab' },
    { group: 'Navigation', key: 'Ctrl + S', desc: 'Force Save Note' },
    { group: 'Navigation', key: 'Ctrl + Shift + S', desc: 'Export Note' },
    { group: 'Navigation', key: 'Ctrl + P', desc: 'Print / Export Note' },
    { group: 'Navigation', key: 'Ctrl + Shift + P', desc: 'Pin / Unpin Active Note' },
    { group: 'Navigation', key: 'Ctrl + \\', desc: 'Toggle Sidebar' },
    { group: 'Navigation', key: 'Ctrl + Tab', desc: 'Next Tab' },
    { group: 'Navigation', key: 'Ctrl + Shift + Tab', desc: 'Previous Tab' },
    // Search
    { group: 'Search', key: 'Ctrl + F', desc: 'Find in Note' },
    { group: 'Search', key: 'Ctrl + K', desc: 'Quick Focus Search' },
    { group: 'Search', key: 'Ctrl + H', desc: 'Find & Replace' },
    // Formatting
    { group: 'Formatting', key: 'Ctrl + B', desc: 'Bold' },
    { group: 'Formatting', key: 'Ctrl + I', desc: 'Italic' },
    { group: 'Formatting', key: 'Ctrl + U', desc: 'Underline' },
    { group: 'Formatting', key: 'Ctrl + 1 / 2 / 3', desc: 'Heading 1 / 2 / 3' },
    { group: 'Formatting', key: 'Ctrl + Shift + C', desc: 'Insert Checklist' },
    { group: 'Formatting', key: 'Ctrl + Shift + K', desc: 'Insert Code Block' },
    { group: 'Formatting', key: 'Ctrl + Shift + T', desc: 'Insert Table' },
    { group: 'Formatting', key: 'Ctrl + Shift + I', desc: 'Insert Image' },
    // View & App
    { group: 'View & App', key: 'Ctrl + ,', desc: 'Open Settings' },
    { group: 'View & App', key: 'Ctrl + Shift + D', desc: 'Next Theme Palette' },
    { group: 'View & App', key: 'Ctrl + + / -', desc: 'Zoom In / Out' },
    { group: 'View & App', key: 'Ctrl + 0', desc: 'Reset Zoom' },
  ];

  const filteredShortcuts = $derived(
    shortcutSearch.trim() === ''
      ? allShortcuts
      : allShortcuts.filter(
          (s) =>
            s.desc.toLowerCase().includes(shortcutSearch.toLowerCase()) ||
            s.key.toLowerCase().includes(shortcutSearch.toLowerCase()) ||
            s.group.toLowerCase().includes(shortcutSearch.toLowerCase()),
        ),
  );

  function parseShortcutKeys(keyStr: string): string[] {
    const parts = keyStr.split(' + ');
    const tokens: string[] = [];
    for (let i = 0; i < parts.length; i++) {
      if (i > 0) tokens.push('+');
      tokens.push(parts[i]);
    }
    return tokens;
  }

  let modalRef = $state<HTMLElement | null>(null);

  function copyVaultPath() {
    if (!appState.vaultPath) {
      appState.pushToast({ type: 'warning', message: 'Vault path is not available yet.' });
      return;
    }
    navigator.clipboard.writeText(appState.vaultPath).then(() => {
      copiedVault = true;
      if (copiedTimer) clearTimeout(copiedTimer);
      copiedTimer = setTimeout(() => {
        copiedVault = false;
        copiedTimer = null;
      }, 2000);
    }).catch((err) => {
      appState.pushToast({
        type: 'error',
        message: 'Failed to copy vault path to clipboard.',
        detail: err instanceof Error ? err.message : undefined,
      });
    });
  }

  function handleModalKeydown(e: KeyboardEvent) {
    if (e.key === 'Escape') {
      e.stopPropagation();
      appState.settingsOpen = false;
      return;
    }
    if (e.key === 'Tab' && modalRef) {
      const focusable = modalRef.querySelectorAll<HTMLElement>(
        'button, [href], input, select, textarea, [tabindex]:not([tabindex="-1"])'
      );
      if (focusable.length === 0) return;
      const first = focusable[0];
      const last = focusable[focusable.length - 1];

      if (e.shiftKey && document.activeElement === first) {
        e.preventDefault();
        last.focus();
      } else if (!e.shiftKey && document.activeElement === last) {
        e.preventDefault();
        first.focus();
      }
    }
  }

  $effect(() => {
    if (appState.settingsOpen) {
      const focusTimer = setTimeout(() => {
        if (modalRef) {
          const firstFocusable = modalRef.querySelector<HTMLElement>(
            'button:not([disabled]), input:not([disabled])'
          );
          firstFocusable?.focus();
        }
      }, 40);
      return () => clearTimeout(focusTimer);
    }
    return () => {
      if (copiedTimer) {
        clearTimeout(copiedTimer);
        copiedTimer = null;
      }
      copiedVault = false;
    };
  });
</script>

{#if appState.settingsOpen}
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <div
    class="fixed inset-0 z-50 flex items-center justify-center p-4 bg-black/45 backdrop-blur-sm select-none"
    onclick={() => (appState.settingsOpen = false)}
    onkeydown={handleModalKeydown}
    role="dialog"
    aria-modal="true"
    tabindex="-1"
    aria-labelledby="settings-modal-title"
  >
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div
      bind:this={modalRef}
      class="settings-dialog-surface settings-dialog-content w-full max-w-4xl rounded-[16px] border shadow-2xl overflow-hidden flex flex-col h-auto"
      style="background-color: var(--bg-modal); border-color: var(--border);"
      onclick={(e) => e.stopPropagation()}
    >
      <!-- Modal Header -->
      <div class="px-6 py-3.5 flex items-center justify-between border-b shrink-0" style="border-color: var(--border-subtle);">
        <div class="flex items-center gap-2.5">
          <img src="/notebox-icon.png" class="w-5 h-5 rounded-md object-contain shadow-xs" alt="Notebox" />
          <h2 id="settings-modal-title" class="font-semibold text-sm tracking-tight" style="color: var(--text-primary);">
            Notebox Settings & Preferences
          </h2>
        </div>
        <button
          onclick={() => (appState.settingsOpen = false)}
          class="p-1 rounded-lg hover:bg-black/5 dark:hover:bg-white/10 transition cursor-pointer"
          style="color: var(--text-tertiary);"
          title="Close Settings (Escape)"
          aria-label="Close Settings"
        >
          <X size={16} />
        </button>
      </div>

      <!-- Two-Column Modal Body (Left Navigation Rail + Right Content Pane) -->
      <div class="flex-1 flex min-h-0 overflow-hidden">
        <!-- Left Category Rail -->
        <aside
          class="w-48 shrink-0 border-r p-3 flex flex-col gap-1 overflow-y-auto select-none"
          style="border-color: var(--border-subtle); background-color: var(--bg-sidebar);"
          aria-label="Settings Categories"
        >
          {#each categories as cat}
            {@const isActive = activeCategory === cat.id}
            {@const IconComponent = cat.icon}
            <button
              onclick={() => (activeCategory = cat.id)}
              class="w-full h-9 px-3 rounded-xl flex items-center gap-2.5 text-xs font-medium transition-all cursor-pointer text-left {isActive ? 'shadow-xs font-semibold' : 'hover:bg-black/5 dark:hover:bg-white/5'}"
              style={isActive
                ? 'background-color: var(--bg-sidebar-active); color: var(--accent-text);'
                : 'color: var(--text-primary);'}
              aria-current={isActive ? 'page' : undefined}
            >
              <IconComponent size={15} style="color: {isActive ? 'var(--accent)' : 'var(--text-tertiary)'};" class="shrink-0" />
              <span>{cat.label}</span>
            </button>
          {/each}
        </aside>

        <!-- Right Content Pane -->
        <main class="flex-1 min-w-0 p-6 overflow-y-auto text-xs space-y-6 select-text">
          <!-- 1. GENERAL CATEGORY -->
          {#if activeCategory === 'general'}
            <div class="space-y-4">
              <div>
                <h3 class="text-base font-bold tracking-tight mb-1" style="color: var(--text-primary);">General Settings</h3>
                <p class="text-xs" style="color: var(--text-secondary);">Manage application behavior, default startup views, and workflow safety.</p>
              </div>

              <!-- Startup View Selection -->
              <div class="p-4 rounded-xl border space-y-3" style="border-color: var(--border-subtle); background-color: var(--bg-input);">
                <div>
                  <span class="font-semibold text-xs block" style="color: var(--text-primary);">Default Startup View</span>
                  <p class="text-[11px] mt-0.5" style="color: var(--text-tertiary);">Choose which notes view opens when starting Notebox or restoring a session.</p>
                </div>
                <div class="grid grid-cols-3 gap-2">
                  <button
                    type="button"
                    onclick={() => {
                      appState.startupView = 'all';
                      appState.scheduleSessionSave();
                    }}
                    class="py-2.5 px-3 rounded-lg border text-center transition cursor-pointer font-medium text-xs {appState.startupView === 'all' ? 'ring-1 ring-[var(--accent)] font-semibold' : 'opacity-80 hover:opacity-100'}"
                    style={appState.startupView === 'all' ? 'background-color: var(--bg-sidebar-active); border-color: var(--accent); color: var(--accent-text);' : 'background-color: var(--bg-modal); border-color: var(--border-subtle); color: var(--text-secondary);'}
                  >
                    All Notes
                  </button>
                  <button
                    type="button"
                    onclick={() => {
                      appState.startupView = 'pinned';
                      appState.scheduleSessionSave();
                    }}
                    class="py-2.5 px-3 rounded-lg border text-center transition cursor-pointer font-medium text-xs {appState.startupView === 'pinned' ? 'ring-1 ring-[var(--accent)] font-semibold' : 'opacity-80 hover:opacity-100'}"
                    style={appState.startupView === 'pinned' ? 'background-color: var(--bg-sidebar-active); border-color: var(--accent); color: var(--accent-text);' : 'background-color: var(--bg-modal); border-color: var(--border-subtle); color: var(--text-secondary);'}
                  >
                    Pinned Notes
                  </button>
                  <button
                    type="button"
                    onclick={() => {
                      appState.startupView = 'last_session';
                      appState.scheduleSessionSave();
                    }}
                    class="py-2.5 px-3 rounded-lg border text-center transition cursor-pointer font-medium text-xs {appState.startupView === 'last_session' ? 'ring-1 ring-[var(--accent)] font-semibold' : 'opacity-80 hover:opacity-100'}"
                    style={appState.startupView === 'last_session' ? 'background-color: var(--bg-sidebar-active); border-color: var(--accent); color: var(--accent-text);' : 'background-color: var(--bg-modal); border-color: var(--border-subtle); color: var(--text-secondary);'}
                  >
                    Last Session
                  </button>
                </div>
              </div>

              <!-- Safety Prompts -->
              <div class="p-4 rounded-xl border space-y-3" style="border-color: var(--border-subtle); background-color: var(--bg-input);">
                <div>
                  <span class="font-semibold text-xs block" style="color: var(--text-primary);">Safety & Confirmation Dialogs</span>
                  <p class="text-[11px] mt-0.5" style="color: var(--text-tertiary);">Safeguard your notes and taxonomy from unintended deletions.</p>
                </div>
                <div class="space-y-2 pt-0.5">
                  <label class="flex items-start gap-3 p-2.5 rounded-lg border cursor-pointer hover:bg-black/5 dark:hover:bg-white/5 transition" style="background-color: var(--bg-modal); border-color: var(--border-subtle);">
                    <input
                      type="checkbox"
                      bind:checked={appState.confirmTagDelete}
                      onchange={() => appState.scheduleSessionSave()}
                      class="mt-0.5 rounded accent-[var(--accent)] cursor-pointer"
                    />
                    <div>
                      <span class="font-medium text-xs block" style="color: var(--text-primary);">Confirm tag deletion</span>
                      <span class="text-[11px]" style="color: var(--text-secondary);">Prompts for confirmation before removing tags to safeguard note associations.</span>
                    </div>
                  </label>
                  <label class="flex items-start gap-3 p-2.5 rounded-lg border cursor-pointer hover:bg-black/5 dark:hover:bg-white/5 transition" style="background-color: var(--bg-modal); border-color: var(--border-subtle);">
                    <input
                      type="checkbox"
                      bind:checked={appState.confirmPermanentDelete}
                      onchange={() => appState.scheduleSessionSave()}
                      class="mt-0.5 rounded accent-[var(--accent)] cursor-pointer"
                    />
                    <div>
                      <span class="font-medium text-xs block" style="color: var(--text-primary);">Confirm permanent note purge</span>
                      <span class="text-[11px]" style="color: var(--text-secondary);">Prompts for confirmation before permanently deleting notes from Recently Deleted.</span>
                    </div>
                  </label>
                </div>
              </div>

              <!-- Auto-save Status Info -->
              <div class="p-4 rounded-xl border space-y-2.5" style="border-color: var(--border-subtle); background-color: var(--bg-input);">
                <div class="flex items-center justify-between">
                  <div>
                    <span class="font-semibold text-xs block" style="color: var(--text-primary);">Live Auto-Save & WAL Mode</span>
                    <p class="text-[11px] mt-0.5" style="color: var(--text-tertiary);">Changes are debounced and automatically persisted to disk without data loss.</p>
                  </div>
                  <span class="px-2.5 py-1 rounded-md text-[11px] font-semibold text-emerald-600 dark:text-emerald-400 bg-emerald-500/10 shrink-0">
                    Active (400–500ms)
                  </span>
                </div>
                <div class="flex items-center gap-4 text-[11px] pt-1" style="color: var(--text-secondary);">
                  <div class="flex items-center gap-1.5">
                    <span class="w-2 h-2 rounded-full bg-emerald-500"></span>
                    <span>SQLite WAL Journal: Active</span>
                  </div>
                  <div class="flex items-center gap-1.5">
                    <span class="w-2 h-2 rounded-full bg-emerald-500"></span>
                    <span>Disk Sync: WAL Normal</span>
                  </div>
                </div>
              </div>
            </div>

          <!-- 2. APPEARANCE CATEGORY (Matching target_settings_layout.png 3-column x 2-row grid) -->
          {:else if activeCategory === 'appearance'}
            <div class="space-y-5">
              <div>
                <h3 class="text-base font-bold tracking-tight mb-1" style="color: var(--text-primary);">Appearance</h3>
                <p class="text-xs" style="color: var(--text-secondary);">Customize the look and feel of Notebox.</p>
              </div>

              <!-- Color Theme Grid -->
              <div>
                <span class="font-semibold text-xs block mb-2.5" style="color: var(--text-primary);">Color theme</span>
                <div class="grid grid-cols-1 sm:grid-cols-3 gap-2.5">
                  {#each PALETTES as pal}
                    {@const isSelected = appState.theme === pal.id}
                    <button
                      onclick={() => appState.setTheme(pal.id)}
                      class="p-3 rounded-xl border text-left cursor-pointer transition-all flex flex-col justify-between {isSelected ? 'shadow-sm ring-1 ring-[var(--accent)] ring-offset-1 ring-offset-[var(--bg-modal)]' : 'hover:border-[var(--border)] hover:bg-black/5 dark:hover:bg-white/5'}"
                      style={isSelected
                        ? 'background-color: var(--bg-sidebar-active); border-color: var(--accent);'
                        : 'background-color: var(--bg-input); border-color: var(--border-subtle);'}
                    >
                      <div>
                        <div class="flex items-center justify-between gap-1.5 mb-1.5">
                          <div class="flex items-center gap-1.5 min-w-0">
                            <span
                              class="w-3.5 h-3.5 rounded-full border shadow-2xs shrink-0"
                              style="background-color: {pal.accent}; border-color: rgba(0,0,0,0.15);"
                            ></span>
                            <span class="font-semibold text-xs truncate" style="color: var(--text-primary);">
                              {pal.name}
                            </span>
                            <span class="text-[9.5px] px-1 py-0.5 rounded font-medium opacity-60 shrink-0" style="background-color: var(--border-subtle); color: var(--text-secondary);">
                              {pal.type}
                            </span>
                            {#if isSelected && appState.isCurrentThemeCustomized}
                              <span
                                class="text-[9px] px-1 py-0.5 rounded font-semibold shrink-0"
                                style="background-color: var(--accent-light); color: var(--accent-text);"
                              >
                                Custom
                              </span>
                            {/if}
                          </div>

                          {#if isSelected}
                            <Check size={14} style="color: var(--accent);" class="shrink-0" />
                          {/if}
                        </div>

                        <p class="text-[11px] leading-relaxed mb-3 line-clamp-2" style="color: var(--text-secondary);">
                          {pal.description}
                        </p>
                      </div>

                      <!-- 5 Dots Preview with safe bottom padding -->
                      <div class="flex items-center gap-1.5 pt-2 pb-0.5 border-t" style="border-color: var(--border-subtle);">
                        {#each pal.dots as dot}
                          <span
                            class="w-3 h-3 rounded-full border shadow-2xs"
                            style="background-color: {dot}; border-color: rgba(0,0,0,0.15);"
                            title={dot}
                          ></span>
                        {/each}
                      </div>
                    </button>
                  {/each}
                </div>
              </div>

              <!-- Interface Density (From Target Layout) -->
              <div>
                <span class="font-semibold text-xs block mb-2" style="color: var(--text-primary);">Interface density</span>
                <div class="grid grid-cols-3 gap-2">
                  <button
                    type="button"
                    onclick={() => appState.setDensity('comfortable')}
                    aria-pressed={appState.density === 'comfortable'}
                    class="py-2.5 px-3 rounded-xl border text-center transition cursor-pointer font-medium text-xs {appState.density === 'comfortable' ? 'ring-1 ring-[var(--accent)] font-semibold' : 'opacity-80 hover:opacity-100'}"
                    style={appState.density === 'comfortable' ? 'background-color: var(--bg-sidebar-active); border-color: var(--accent); color: var(--accent-text);' : 'background-color: var(--bg-input); border-color: var(--border-subtle); color: var(--text-secondary);'}
                  >
                    Comfortable
                  </button>
                  <button
                    type="button"
                    onclick={() => appState.setDensity('compact')}
                    aria-pressed={appState.density === 'compact'}
                    class="py-2.5 px-3 rounded-xl border text-center transition cursor-pointer font-medium text-xs {appState.density === 'compact' ? 'ring-1 ring-[var(--accent)] font-semibold' : 'opacity-80 hover:opacity-100'}"
                    style={appState.density === 'compact' ? 'background-color: var(--bg-sidebar-active); border-color: var(--accent); color: var(--accent-text);' : 'background-color: var(--bg-input); border-color: var(--border-subtle); color: var(--text-secondary);'}
                  >
                    Compact
                  </button>
                  <button
                    type="button"
                    onclick={() => appState.setDensity('spacious')}
                    aria-pressed={appState.density === 'spacious'}
                    class="py-2.5 px-3 rounded-xl border text-center transition cursor-pointer font-medium text-xs {appState.density === 'spacious' ? 'ring-1 ring-[var(--accent)] font-semibold' : 'opacity-80 hover:opacity-100'}"
                    style={appState.density === 'spacious' ? 'background-color: var(--bg-sidebar-active); border-color: var(--accent); color: var(--accent-text);' : 'background-color: var(--bg-input); border-color: var(--border-subtle); color: var(--text-secondary);'}
                  >
                    Spacious
                  </button>
                </div>
              </div>

              <!-- Custom UI Colors Panel (Additive) -->
              <CustomUiColorsPanel />
            </div>

          <!-- 3. EDITOR CATEGORY -->
          {:else if activeCategory === 'editor'}
            <div class="space-y-4">
              <div>
                <h3 class="text-base font-bold tracking-tight mb-1" style="color: var(--text-primary);">Editor Settings</h3>
                <p class="text-xs" style="color: var(--text-secondary);">Configure writing fonts, text scaling, line wrapping, typography, and tab behavior.</p>
              </div>

              <!-- Font Size -->
              <div class="p-4 rounded-xl border space-y-3" style="border-color: var(--border-subtle); background-color: var(--bg-input);">
                <div class="flex items-center justify-between">
                  <div>
                    <span class="font-semibold text-xs block" style="color: var(--text-primary);">Editor Font Size</span>
                    <span class="text-[11px]" style="color: var(--text-tertiary);">Adjust text scaling inside document content.</span>
                  </div>
                  <span class="font-mono text-xs font-semibold px-2.5 py-0.5 rounded-md border" style="background-color: var(--bg-modal); border-color: var(--border); color: var(--text-primary);">
                    {appState.fontSize}px
                  </span>
                </div>
                <input
                  type="range"
                  min="12"
                  max="24"
                  bind:value={appState.fontSize}
                  onchange={() => appState.scheduleSessionSave()}
                  class="w-full accent-[var(--accent)] cursor-pointer"
                />
                <div class="flex items-center gap-2 pt-1">
                  {#each [13, 15, 17, 19, 21] as sizePreset}
                    <button
                      type="button"
                      onclick={() => {
                        appState.fontSize = sizePreset;
                        appState.scheduleSessionSave();
                      }}
                      class="px-3 py-1 rounded-lg border text-[11px] font-medium transition cursor-pointer {appState.fontSize === sizePreset ? '' : 'hover:bg-black/5 dark:hover:bg-white/10'}"
                      style={appState.fontSize === sizePreset ? 'background-color: var(--accent); border-color: var(--accent); color: var(--accent-contrast, #ffffff);' : 'background-color: var(--bg-modal); border-color: var(--border-subtle); color: var(--text-secondary);'}
                    >
                      {sizePreset}px
                    </button>
                  {/each}
                </div>
              </div>

              <!-- Line Spacing -->
              <div class="p-4 rounded-xl border space-y-3" style="border-color: var(--border-subtle); background-color: var(--bg-input);">
                <div class="flex items-center justify-between">
                  <div>
                    <label for="settings-line-height" class="font-semibold text-xs block" style="color: var(--text-primary);">Line Spacing</label>
                    <span class="text-[11px]" style="color: var(--text-tertiary);">Control vertical pitch between wrapped lines inside paragraphs and lists.</span>
                  </div>
                  <span class="font-mono text-xs font-semibold px-2.5 py-0.5 rounded-md border" style="background-color: var(--bg-modal); border-color: var(--border); color: var(--text-primary);">
                    {appState.lineHeight.toFixed(2)}×
                  </span>
                </div>
                <input
                  id="settings-line-height"
                  type="range"
                  min="1.15"
                  max="2.0"
                  step="0.05"
                  value={appState.lineHeight}
                  oninput={(e) => appState.setLineHeight(parseFloat((e.currentTarget as HTMLInputElement).value))}
                  class="w-full accent-[var(--accent)] cursor-pointer"
                />
                <div class="flex flex-wrap items-center gap-2 pt-1">
                  {#each [
                    { label: 'Tight (1.20)', value: 1.2 },
                    { label: 'Compact (1.30)', value: 1.3 },
                    { label: 'Balanced (1.50)', value: 1.5 },
                    { label: 'Relaxed (1.75)', value: 1.75 },
                  ] as lhPreset}
                    {@const isActive = Math.abs(appState.lineHeight - lhPreset.value) < 0.005}
                    <button
                      type="button"
                      aria-pressed={isActive}
                      onclick={() => appState.setLineHeight(lhPreset.value)}
                      class="px-3 py-1 rounded-lg border text-[11px] font-medium transition cursor-pointer {isActive ? 'font-semibold' : 'hover:bg-black/5 dark:hover:bg-white/10'}"
                      style={isActive
                        ? 'background-color: var(--accent); border-color: var(--accent); color: var(--accent-contrast, #ffffff);'
                        : 'background-color: var(--bg-modal); border-color: var(--border-subtle); color: var(--text-secondary);'}
                    >
                      {lhPreset.label}
                    </button>
                  {/each}
                </div>
              </div>

              <!-- Paragraph Spacing -->
              <div class="p-4 rounded-xl border space-y-3" style="border-color: var(--border-subtle); background-color: var(--bg-input);">
                <div class="flex items-center justify-between">
                  <div>
                    <label for="settings-paragraph-spacing" class="font-semibold text-xs block" style="color: var(--text-primary);">Paragraph Spacing</label>
                    <span class="text-[11px]" style="color: var(--text-tertiary);">Adjust extra vertical gap after paragraphs without inflating lists or tables.</span>
                  </div>
                  <span class="font-mono text-xs font-semibold px-2.5 py-0.5 rounded-md border" style="background-color: var(--bg-modal); border-color: var(--border); color: var(--text-primary);">
                    {appState.paragraphSpacing === 0 ? '0 (None)' : `${appState.paragraphSpacing.toFixed(2)}em`}
                  </span>
                </div>
                <input
                  id="settings-paragraph-spacing"
                  type="range"
                  min="0"
                  max="1.25"
                  step="0.05"
                  value={appState.paragraphSpacing}
                  oninput={(e) => appState.setParagraphSpacing(parseFloat((e.currentTarget as HTMLInputElement).value))}
                  class="w-full accent-[var(--accent)] cursor-pointer"
                />
                <div class="flex flex-wrap items-center gap-2 pt-1">
                  {#each [
                    { label: 'None (0)', value: 0 },
                    { label: 'Compact (0.25)', value: 0.25 },
                    { label: 'Normal (0.60)', value: 0.6 },
                    { label: 'Wide (1.15)', value: 1.15 },
                  ] as paraPreset}
                    {@const isActive = Math.abs(appState.paragraphSpacing - paraPreset.value) < 0.005}
                    <button
                      type="button"
                      aria-pressed={isActive}
                      onclick={() => appState.setParagraphSpacing(paraPreset.value)}
                      class="px-3 py-1 rounded-lg border text-[11px] font-medium transition cursor-pointer {isActive ? 'font-semibold' : 'hover:bg-black/5 dark:hover:bg-white/10'}"
                      style={isActive
                        ? 'background-color: var(--accent); border-color: var(--accent); color: var(--accent-contrast, #ffffff);'
                        : 'background-color: var(--bg-modal); border-color: var(--border-subtle); color: var(--text-secondary);'}
                    >
                      {paraPreset.label}
                    </button>
                  {/each}
                </div>
              </div>

              <!-- Word Wrap -->
              <div class="p-4 rounded-xl border flex items-center justify-between" style="border-color: var(--border-subtle); background-color: var(--bg-input);">
                <div>
                  <span class="font-semibold text-xs block" style="color: var(--text-primary);">Word Wrap</span>
                  <span class="text-[11px]" style="color: var(--text-tertiary);">Soft-wrap lines to fit cleanly within editor panel width.</span>
                </div>
                <button
                  type="button"
                  onclick={() => {
                    appState.wordWrap = !appState.wordWrap;
                    appState.scheduleSessionSave();
                  }}
                  class="px-4 py-1.5 rounded-xl border text-xs font-semibold transition cursor-pointer {appState.wordWrap ? 'border-transparent' : 'border-[var(--border)] text-[var(--text-secondary)]'}"
                  style={appState.wordWrap ? 'background-color: var(--accent); color: var(--accent-contrast, #ffffff);' : ''}
                >
                  {appState.wordWrap ? 'Enabled' : 'Disabled'}
                </button>
              </div>

              <!-- Tab Behavior -->
              <div class="p-4 rounded-xl border space-y-3" style="border-color: var(--border-subtle); background-color: var(--bg-input);">
                <div>
                  <span class="font-semibold text-xs block" style="color: var(--text-primary);">Tab Behavior</span>
                </div>
                <div class="flex items-center justify-between gap-4">
                  <div class="min-w-0">
                    <span id="settings-auto-follow-tab-label" class="font-medium text-xs block" style="color: var(--text-primary);">
                      Automatically Keep Active Tab Visible
                    </span>
                    <span id="settings-auto-follow-tab-desc" class="text-[11px] block mt-0.5" style="color: var(--text-tertiary);">
                      Automatically scroll the tab strip to keep the active note visible.
                    </span>
                  </div>
                  <button
                    type="button"
                    role="switch"
                    data-testid="toggle-auto-follow-tab"
                    aria-checked={appState.autoFollowActiveTab}
                    aria-labelledby="settings-auto-follow-tab-label"
                    aria-describedby="settings-auto-follow-tab-desc"
                    onclick={() => appState.setAutoFollowActiveTab(!appState.autoFollowActiveTab)}
                    class="inline-flex items-center gap-2 shrink-0 px-2 py-1 rounded-full border transition cursor-pointer focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-[var(--accent)]"
                    style={appState.autoFollowActiveTab
                      ? 'background-color: var(--accent); border-color: var(--accent); color: var(--accent-contrast, #ffffff);'
                      : 'background-color: var(--bg-modal); border-color: var(--border); color: var(--text-primary);'}
                  >
                    <span class="text-[11px] font-semibold tracking-wide pl-1">
                      {appState.autoFollowActiveTab ? 'ON' : 'OFF'}
                    </span>
                    <span
                      class="w-7 h-4 rounded-full p-0.5 flex items-center transition-colors"
                      style={appState.autoFollowActiveTab
                        ? 'background-color: color-mix(in srgb, var(--accent-contrast, #ffffff) 28%, transparent); justify-content: flex-end;'
                        : 'background-color: var(--border); justify-content: flex-start;'}
                    >
                      <span
                        class="w-3 h-3 rounded-full shadow-xs"
                        style={appState.autoFollowActiveTab
                          ? 'background-color: var(--accent-contrast, #ffffff);'
                          : 'background-color: var(--text-secondary);'}
                      ></span>
                    </span>
                  </button>
                </div>
              </div>

              <!-- Live Editor Typography Preview -->
              <div class="p-4 rounded-xl border space-y-2.5" style="border-color: var(--border-subtle); background-color: var(--bg-modal);">
                <div class="flex items-center justify-between border-b pb-2" style="border-color: var(--border-subtle);">
                  <span class="text-[10px] font-semibold uppercase tracking-wider" style="color: var(--text-tertiary);">Live Typography Specimen</span>
                  <span class="text-[10px] font-mono opacity-70" style="color: var(--text-secondary);">{appState.fontSize}px / {appState.lineHeight.toFixed(2)}× line / {appState.paragraphSpacing === 0 ? '0' : `${appState.paragraphSpacing.toFixed(2)}em`} para</span>
                </div>
                <div class="pt-1" style="font-size: {appState.fontSize}px; line-height: {appState.lineHeight}; color: var(--text-primary);">
                  <p class="font-bold text-[1.15em] tracking-tight" style="margin-bottom: 0.35em;">The Art of Calm Writing</p>
                  <p style="color: var(--text-secondary); margin-bottom: {appState.paragraphSpacing}em;">
                    First short paragraph comparing single-Enter spacing directly against Windows Notepad.
                  </p>
                  <p style="color: var(--text-secondary); margin-bottom: {appState.paragraphSpacing}em;">
                    Second consecutive paragraph that wraps across lines so you can inspect both <strong>line height</strong> and <em>paragraph spacing</em> live.
                  </p>
                  <div class="flex items-center gap-2 text-[0.9em] pt-2" style="color: var(--text-secondary);">
                    <span class="w-3.5 h-3.5 rounded border border-emerald-500 bg-emerald-500/10 text-emerald-600 flex items-center justify-center text-[10px] font-bold">✓</span>
                    <span>Distraction-free floating three-island layout</span>
                  </div>
                </div>
              </div>
            </div>

          <!-- 4. STORAGE CATEGORY -->
          {:else if activeCategory === 'storage'}
            <div class="space-y-4">
              <div>
                <h3 class="text-base font-bold tracking-tight mb-1" style="color: var(--text-primary);">Storage & Vault</h3>
                <p class="text-xs" style="color: var(--text-secondary);">Local filesystem storage location, database index, and file architecture.</p>
              </div>

              <!-- Vault Location Card -->
              <div class="p-4 rounded-xl border space-y-2.5" style="border-color: var(--border-subtle); background-color: var(--bg-input);">
                <div class="flex items-center justify-between gap-2">
                  <div class="font-semibold flex items-center gap-2 text-xs min-w-0" style="color: var(--text-primary);">
                    <Folder size={14} style="color: var(--accent);" class="shrink-0" />
                    <span>Local Vault Directory</span>
                    <span
                      data-testid="vault-mode-badge"
                      class="px-2 py-0.5 rounded text-[10px] font-medium shrink-0 {vaultModeInfo.badgeClass}"
                    >
                      {vaultModeInfo.label}
                    </span>
                  </div>
                  <button
                    type="button"
                    onclick={copyVaultPath}
                    disabled={!appState.vaultPath}
                    class="flex items-center gap-1 text-[11px] px-2.5 py-1 rounded-lg border hover:bg-black/5 dark:hover:bg-white/10 transition cursor-pointer disabled:opacity-45 disabled:cursor-not-allowed shrink-0"
                    style="background-color: var(--bg-modal); border-color: var(--border-subtle); color: var(--text-secondary);"
                    title={appState.vaultPath ? 'Copy Vault Path' : 'Vault path unavailable'}
                  >
                    <Copy size={12} />
                    <span>{copiedVault ? 'Copied!' : 'Copy Path'}</span>
                  </button>
                </div>
                <div
                  class="px-3.5 py-2.5 rounded-xl border text-xs font-mono break-all select-all shadow-xs"
                  style="background-color: var(--bg-modal); border-color: var(--border); color: var(--text-primary);"
                >
                  {appState.vaultPath || 'Unavailable (local vault not connected)'}
                </div>
                {#if appState.vaultConfigPath}
                  <p class="text-[11px] font-mono break-all" style="color: var(--text-tertiary);">
                    Config pointer: {appState.vaultConfigPath}
                  </p>
                {/if}
                {#if appState.vaultRuntimeCachePath}
                  <p
                    data-testid="portable-runtime-cache-path"
                    class="text-[11px] font-mono break-all"
                    style="color: var(--text-tertiary);"
                  >
                    WebView2 cache: {appState.vaultRuntimeCachePath}
                  </p>
                {/if}
                <p class="text-[11px]" style="color: var(--text-tertiary);">
                  Your vault is stored on your local drive alongside a SQLite WAL index. For backups, copy a snapshot when Notebox is closed rather than syncing a live SQLite database directly.
                </p>
              </div>

              <!-- Storage Format Info Cards -->
              <div class="grid grid-cols-1 sm:grid-cols-2 gap-3">
                <div class="p-4 rounded-xl border space-y-2" style="border-color: var(--border-subtle); background-color: var(--bg-input);">
                  <div class="flex items-center gap-1.5 font-semibold text-xs" style="color: var(--text-primary);">
                    <FileText size={14} style="color: var(--accent);" />
                    <span>Plain Markdown (.md)</span>
                  </div>
                  <p class="text-[11px] leading-relaxed" style="color: var(--text-secondary);">
                    Notes are saved as human-readable standard Markdown files directly on your local filesystem without vendor lock-in.
                  </p>
                  <span class="inline-block px-2 py-0.5 rounded text-[10px] font-medium text-emerald-600 dark:text-emerald-400 bg-emerald-500/10">
                    Zero lock-in
                  </span>
                </div>

                <div class="p-4 rounded-xl border space-y-2" style="border-color: var(--border-subtle); background-color: var(--bg-input);">
                  <div class="flex items-center gap-1.5 font-semibold text-xs" style="color: var(--text-primary);">
                    <HardDrive size={14} style="color: var(--accent);" />
                    <span>SQLite 3 Index</span>
                  </div>
                  <p class="text-[11px] leading-relaxed" style="color: var(--text-secondary);">
                    Indexes, tag relations, and full-text search (FTS5) are backed by <code class="font-mono text-[10px]">.notebox/notebox.db</code> with WAL mode.
                  </p>
                  <span class="inline-block px-2 py-0.5 rounded text-[10px] font-medium text-blue-600 dark:text-blue-400 bg-blue-500/10">
                    FTS5 Search + WAL
                  </span>
                </div>
              </div>

              <!-- Vault Status & Health Summary -->
              <div class="p-4 rounded-xl border space-y-2" style="border-color: var(--border-subtle); background-color: var(--bg-input);">
                <div class="flex items-center justify-between">
                  <span class="font-semibold text-xs" style="color: var(--text-primary);">Database & Vault Status</span>
                  {#if appState.dbConnected}
                    <span class="px-2 py-0.5 rounded text-[10px] font-medium text-emerald-600 dark:text-emerald-400 bg-emerald-500/10">
                      Connected & Verified
                    </span>
                  {:else}
                    <span class="px-2 py-0.5 rounded text-[10px] font-medium text-amber-600 dark:text-amber-400 bg-amber-500/10">
                      Disconnected / Unavailable
                    </span>
                  {/if}
                </div>
                <div class="grid grid-cols-3 gap-2 pt-1 text-center">
                  <div class="p-2 rounded-lg border" style="background-color: var(--bg-modal); border-color: var(--border-subtle);">
                    <span class="text-[10px] block opacity-60" style="color: var(--text-tertiary);">Total Notes</span>
                    <span class="font-mono font-bold text-xs" style="color: var(--text-primary);">{appState.allCount}</span>
                  </div>
                  <div class="p-2 rounded-lg border" style="background-color: var(--bg-modal); border-color: var(--border-subtle);">
                    <span class="text-[10px] block opacity-60" style="color: var(--text-tertiary);">Tags Indexed</span>
                    <span class="font-mono font-bold text-xs" style="color: var(--text-primary);">{appState.tags.length}</span>
                  </div>
                  <div class="p-2 rounded-lg border" style="background-color: var(--bg-modal); border-color: var(--border-subtle);">
                    <span class="text-[10px] block opacity-60" style="color: var(--text-tertiary);">Folders</span>
                    <span class="font-mono font-bold text-xs" style="color: var(--text-primary);">{appState.folders.length}</span>
                  </div>
                </div>
              </div>

              {#if appState.vaultMode === 'legacy_documents'}
                <div
                  data-testid="legacy-migration-card"
                  class="p-4 rounded-xl border space-y-2.5"
                  style="border-color: var(--border-subtle); background-color: var(--bg-input);"
                >
                  <div class="flex items-center justify-between gap-2">
                    <span class="font-semibold text-xs" style="color: var(--text-primary);">Migrate Legacy Vault to Installed Storage</span>
                    <span class="px-2 py-0.5 rounded text-[10px] font-medium text-blue-600 dark:text-blue-400 bg-blue-500/10">
                      Non-Destructive Copy
                    </span>
                  </div>
                  <p class="text-[11px] leading-relaxed" style="color: var(--text-secondary);">
                    Your vault is currently running from a legacy folder. Notebox can verify and copy all notes, images, and SQLite indexes into installed storage while keeping your original folder untouched.
                  </p>
                  {#if preflightReport}
                    <div class="p-2.5 rounded-lg border text-[11px] font-mono space-y-1" style="background-color: var(--bg-modal); border-color: var(--border-subtle); color: var(--text-secondary);">
                      <div>Target: {preflightReport.destination_path}</div>
                      <div>Files: {preflightReport.file_count} | Locked notes: {preflightReport.locked_note_count}</div>
                      {#if preflightReport.blocking_error}
                        <div class="text-red-500 font-sans font-medium">{preflightReport.blocking_error.message}</div>
                      {/if}
                    </div>
                  {/if}
                  <div class="flex items-center justify-end gap-2 pt-1">
                    <button
                      type="button"
                      data-testid="migration-preflight-btn"
                      disabled={isCheckingPreflight || appState.isMigratingVault}
                      onclick={checkMigrationPreflight}
                      class="px-3 py-1.5 rounded-lg border text-[11px] font-medium cursor-pointer transition disabled:opacity-50"
                      style="background-color: var(--bg-modal); border-color: var(--border-subtle); color: var(--text-primary);"
                    >
                      {isCheckingPreflight ? 'Checking...' : 'Check Readiness'}
                    </button>
                    <button
                      type="button"
                      data-testid="migration-run-btn"
                      disabled={appState.isMigratingVault || preflightReport?.can_migrate === false}
                      onclick={confirmAndRunMigration}
                      class="px-3.5 py-1.5 rounded-lg text-[11px] font-semibold cursor-pointer transition disabled:opacity-50"
                      style="background-color: var(--accent); color: var(--accent-contrast, #ffffff);"
                    >
                      {appState.isMigratingVault ? 'Migrating...' : 'Migrate Vault'}
                    </button>
                  </div>
                </div>
              {:else if appState.vaultMode === 'installed_config' && appState.previousVaultPath}
                <div
                  data-testid="migration-rollback-card"
                  class="p-4 rounded-xl border space-y-2"
                  style="border-color: var(--border-subtle); background-color: var(--bg-input);"
                >
                  <div class="flex items-center justify-between gap-2">
                    <span class="font-semibold text-xs" style="color: var(--text-primary);">Preserved Legacy Vault Backup</span>
                    <button
                      type="button"
                      data-testid="migration-rollback-btn"
                      disabled={appState.isMigratingVault}
                      onclick={confirmAndRollbackMigration}
                      class="px-3 py-1 rounded-lg border text-[11px] font-medium cursor-pointer transition disabled:opacity-50"
                      style="background-color: var(--bg-modal); border-color: var(--border-subtle); color: var(--text-primary);"
                    >
                      {appState.isMigratingVault ? 'Rolling back...' : 'Roll Back to Previous'}
                    </button>
                  </div>
                  <p class="text-[11px] font-mono break-all" style="color: var(--text-tertiary);">
                    Source preserved at: {appState.previousVaultPath}
                  </p>
                </div>
              {/if}
            </div>

          <!-- 5. SHORTCUTS CATEGORY -->
          {:else if activeCategory === 'shortcuts'}
            <div class="space-y-4">
              <div class="flex flex-col gap-3 sm:flex-row sm:items-center sm:justify-between">
                <div>
                  <h3 class="text-base font-bold tracking-tight mb-1" style="color: var(--text-primary);">Keyboard Shortcuts</h3>
                  <p class="text-xs" style="color: var(--text-secondary);">Comprehensive catalog of keyboard navigation and editor commands.</p>
                </div>
                <!-- Search input -->
                <div class="flex items-center px-3 py-1.5 rounded-xl border w-full sm:w-48 shrink-0 shadow-2xs" style="background-color: var(--bg-input); border-color: var(--border-subtle);">
                  <Search size={13} style="color: var(--text-tertiary);" class="mr-2 shrink-0" />
                  <input
                    type="text"
                    bind:value={shortcutSearch}
                    placeholder="Search shortcuts..."
                    class="min-w-0 flex-1 text-xs bg-transparent border-none outline-none font-medium"
                    style="color: var(--text-primary);"
                  >
                </div>
              </div>

              <!-- Shortcut Grid Grouped by Category -->
              <div class="space-y-4">
                {#each ['Navigation', 'Search', 'Formatting', 'View & App'] as groupName}
                  {@const groupShortcuts = filteredShortcuts.filter((s) => s.group === groupName)}
                  {#if groupShortcuts.length > 0}
                    <div>
                      <span class="text-[10px] font-bold uppercase tracking-wider block mb-1.5 px-1" style="color: var(--text-tertiary);">
                        {groupName}
                      </span>
                      <div class="shortcut-list shadow-2xs">
                        {#each groupShortcuts as sc, i}
                          <div
                            class="shortcut-list-row text-[11px] hover:bg-black/5 dark:hover:bg-white/5 transition"
                          >
                            <span class="font-medium min-w-0 pr-3 truncate" style="color: var(--text-primary);">{sc.desc}</span>
                            <div class="flex items-center gap-1 leading-none shrink-0">
                              {#each parseShortcutKeys(sc.key) as token}
                                {#if token === '+'}
                                  <span class="text-[10px] font-semibold opacity-40 px-0.5" style="color: var(--text-tertiary);">+</span>
                                {:else}
                                  <kbd class="inline-flex items-center justify-center min-w-5 h-5 px-1 rounded-md font-mono text-[10px] font-semibold border shadow-2xs" style="background-color: var(--bg-modal); border-color: var(--border-subtle); color: var(--text-primary);">
                                    {token}
                                  </kbd>
                                {/if}
                              {/each}
                            </div>
                          </div>
                        {/each}
                      </div>
                    </div>
                  {/if}
                {/each}
                {#if filteredShortcuts.length === 0}
                  <div class="border rounded-xl p-6 text-center text-xs" style="border-color: var(--border-subtle); color: var(--text-tertiary);">
                    No shortcuts matching "{shortcutSearch}"
                  </div>
                {/if}
              </div>
            </div>

          <!-- 6. ABOUT CATEGORY -->
          {:else if activeCategory === 'about'}
            <div class="space-y-4">
              <!-- Banner Card -->
              <div class="p-5 rounded-2xl border text-center flex flex-col items-center justify-center space-y-2.5" style="border-color: var(--border-subtle); background-color: var(--bg-input);">
                <img src="/notebox-icon.png" class="w-12 h-12 rounded-2xl object-contain shadow-md" alt="Notebox" />
                <div>
                  <h3 class="text-base font-bold tracking-tight" style="color: var(--text-primary);">Notebox Desktop</h3>
                  <div class="flex items-center justify-center gap-2 mt-1">
                    <span class="text-[11px] font-mono font-medium px-2 py-0.5 rounded-full" style="background-color: var(--accent-light); color: var(--accent-text);">
                      v1.0.0
                    </span>
                    <span class="text-[11px] font-mono px-2 py-0.5 rounded-full border" style="background-color: var(--bg-modal); border-color: var(--border-subtle); color: var(--text-secondary);">
                      Tauri v2
                    </span>
                  </div>
                </div>
                <p class="text-xs max-w-md leading-relaxed" style="color: var(--text-secondary);">
                  A calm, precise, distraction-free desktop writing and note-taking environment crafted with Svelte 5 runes, TypeScript, Tailwind CSS v4, and Tauri v2.
                </p>
              </div>

              <!-- Tech Specs Grid -->
              <div class="grid grid-cols-2 gap-3 text-xs">
                <div class="p-3.5 rounded-xl border space-y-1.5" style="border-color: var(--border-subtle); background-color: var(--bg-input);">
                  <span class="font-semibold block text-[10px] uppercase tracking-wider opacity-60" style="color: var(--text-tertiary);">Frontend Architecture</span>
                  <p class="font-medium text-xs" style="color: var(--text-primary);">Svelte 5 Runes + TypeScript + Vite + Tailwind v4</p>
                  <p class="text-[11px]" style="color: var(--text-secondary);">Reactive state with top-left anchored canvas and Tiptap rich markdown.</p>
                </div>
                <div class="p-3.5 rounded-xl border space-y-1.5" style="border-color: var(--border-subtle); background-color: var(--bg-input);">
                  <span class="font-semibold block text-[10px] uppercase tracking-wider opacity-60" style="color: var(--text-tertiary);">Desktop Native Core</span>
                  <p class="font-medium text-xs" style="color: var(--text-primary);">Tauri v2 + Rust + SQLite 3 WAL</p>
                  <p class="text-[11px]" style="color: var(--text-secondary);">High-performance local IPC commands with zero-loss crash resilience.</p>
                </div>
              </div>

              <!-- Philosophy & Values -->
              <div class="p-3.5 rounded-xl border flex items-center justify-between text-xs" style="border-color: var(--border-subtle); background-color: var(--bg-input);">
                <div class="space-y-0.5">
                  <span class="font-semibold block text-xs" style="color: var(--text-primary);">Design Philosophy</span>
                  <p class="text-[11px]" style="color: var(--text-secondary);">Calm software, local-first storage, three-island geometry, zero cloud lock-in.</p>
                </div>
                <span class="px-2.5 py-1 rounded-md text-[10px] font-semibold text-[var(--accent-text)] bg-[var(--accent-light)] shrink-0">
                  Calm Software
                </span>
              </div>

              <!-- External Links (GitHub, License, Docs) -->
              <div class="p-3.5 rounded-xl border flex items-center justify-between text-xs" style="border-color: var(--border-subtle); background-color: var(--bg-input);">
                <span class="font-semibold" style="color: var(--text-primary);">Open Source & License</span>
                <div class="flex items-center gap-3">
                  <a
                    href="https://github.com/RetsardCo/Notebox"
                    target="_blank"
                    rel="noreferrer"
                    class="font-medium hover:underline flex items-center gap-1 cursor-pointer"
                    style="color: var(--accent);"
                  >
                    GitHub Repository
                  </a>
                  <span style="color: var(--border);">•</span>
                  <a
                    href="https://opensource.org/licenses/MIT"
                    target="_blank"
                    rel="noreferrer"
                    class="font-medium hover:underline flex items-center gap-1 cursor-pointer"
                    style="color: var(--accent);"
                  >
                    MIT License
                  </a>
                </div>
              </div>
            </div>
          {/if}
        </main>
      </div>
    </div>
  </div>
{/if}
