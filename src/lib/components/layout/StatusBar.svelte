<script lang="ts">
  import { appState } from '$lib/stores/appState.svelte';
  import { Check, Loader2, Minus, Plus } from '@lucide/svelte';
  import { MIN_ZOOM, MAX_ZOOM } from '$lib/utils/zoom';

  function zoomIn() {
    appState.zoomIn();
  }

  function zoomOut() {
    appState.zoomOut();
  }

  function resetZoom() {
    appState.resetZoom();
  }

  let displaySaveStatus = $derived(
    appState.saveStatus === 'saving'
      ? 'saving'
      : appState.activeTab
        ? appState.activeTab.is_dirty
          ? 'dirty'
          : 'saved'
        : appState.saveStatus
  );
</script>

<footer
  class="h-[30px] px-4 flex items-center justify-between gap-2 text-[11px] select-none shrink-0 whitespace-nowrap overflow-hidden"
  style="background-color: var(--bg-statusbar); border-color: var(--border-subtle); color: var(--text-tertiary);"
>
  <!-- Left Side: Status & Counts (Image 1 Style) -->
  <div class="flex items-center gap-3.5 min-w-0">
    <!-- Save Indicator -->
    <div class="flex items-center gap-1.5 font-medium whitespace-nowrap shrink-0">
      {#if displaySaveStatus === 'saving'}
        <Loader2 size={13} class="animate-spin text-amber-500 shrink-0" />
        <span class="text-amber-500">Saving...</span>
      {:else if displaySaveStatus === 'dirty'}
        <span class="w-2 h-2 rounded-full bg-amber-400 shrink-0"></span>
        <span>Unsaved</span>
      {:else}
        <Check size={13} class="text-emerald-500 shrink-0" />
        <span class="text-emerald-500 font-medium">Saved</span>
      {/if}
    </div>

    <div class="statusbar-word-separator w-px h-3.5 opacity-40 shrink-0" style="background-color: var(--border);"></div>

    <!-- Word Count -->
    <span class="statusbar-word-count font-medium whitespace-nowrap shrink-0">{appState.wordCount} {appState.wordCount === 1 ? 'word' : 'words'}</span>

    <!-- Optional Backlink Counter -->
    {#if appState.currentBacklinks.length > 0}
      <div class="statusbar-backlink-separator w-px h-3.5 opacity-40 shrink-0" style="background-color: var(--border);"></div>
      <div
        class="statusbar-backlinks flex items-center gap-1 font-medium whitespace-nowrap shrink-0"
        style="color: var(--accent);"
        title={appState.currentBacklinks.map((b) => b.title).join(', ')}
      >
        <span>🔗 {appState.currentBacklinks.length} {appState.currentBacklinks.length === 1 ? 'backlink' : 'backlinks'}</span>
      </div>
    {/if}
  </div>

  <!-- Right Side: Zoom and Layout Indicators -->
  <div class="flex items-center gap-3.5 font-medium whitespace-nowrap shrink-0">
    <!-- Line & Col -->
    <span class="statusbar-position whitespace-nowrap shrink-0">Ln {appState.cursorLine}, Col {appState.cursorCol}</span>

    <div class="statusbar-position-separator w-px h-3.5 opacity-40 shrink-0" style="background-color: var(--border);"></div>

    <!-- Zoom Control -->
    <div class="flex items-center gap-1.5 whitespace-nowrap shrink-0">
      <button
        onclick={zoomOut}
        disabled={appState.zoomLevel <= MIN_ZOOM}
        class="hover:text-[var(--text-primary)] transition-colors cursor-pointer p-0.5 rounded disabled:opacity-30 disabled:cursor-not-allowed whitespace-nowrap shrink-0"
        title="Zoom Out (Ctrl+-)"
        aria-label="Zoom Out"
      >
        <Minus size={11} />
      </button>
      <button
        onclick={resetZoom}
        class="hover:underline cursor-pointer font-medium whitespace-nowrap shrink-0"
        title="Reset Zoom (Ctrl+0)"
        aria-label="Reset Zoom"
      >
        {appState.zoomLevel}%
      </button>
      <button
        onclick={zoomIn}
        disabled={appState.zoomLevel >= MAX_ZOOM}
        class="hover:text-[var(--text-primary)] transition-colors cursor-pointer p-0.5 rounded disabled:opacity-30 disabled:cursor-not-allowed whitespace-nowrap shrink-0"
        title="Zoom In (Ctrl+=)"
        aria-label="Zoom In"
      >
        <Plus size={11} />
      </button>
    </div>

    <div class="statusbar-position-separator w-px h-3.5 opacity-40 shrink-0" style="background-color: var(--border);"></div>

    <!-- Word Wrap -->
    <button
      onclick={() => {
        appState.wordWrap = !appState.wordWrap;
        appState.scheduleSessionSave();
      }}
      class="hover:underline cursor-pointer whitespace-nowrap shrink-0"
      title="Toggle Word Wrap"
    >
      Wrap: {appState.wordWrap ? 'On' : 'Off'}
    </button>
  </div>
</footer>
