<script lang="ts">
  import { appState } from '$lib/stores/appState.svelte';
  import { Search, Replace, ChevronUp, ChevronDown, X } from '@lucide/svelte';

  export interface FindResult {
    total: number;
    current: number;
  }

  let findQuery = $state('');
  let replaceQuery = $state('');
  let matchCount = $state(0);
  let currentMatchIndex = $state(0);
  let findInputEl = $state<HTMLInputElement | null>(null);

  interface Props {
    onFind?: (query: string, forward: boolean, preserveIndex?: boolean) => FindResult | void;
    onReplace?: (search: string, replace: string) => FindResult | void;
    onReplaceAll?: (search: string, replace: string) => FindResult | void;
    onClose?: () => void;
  }

  let {
    onFind = () => {},
    onReplace = () => {},
    onReplaceAll = () => {},
    onClose,
  }: Props = $props();

  function applyResult(res: FindResult | void) {
    if (res && typeof res.total === 'number') {
      matchCount = res.total;
      currentMatchIndex = res.current ?? 0;
    } else {
      matchCount = 0;
      currentMatchIndex = 0;
    }
  }

  export function focusFindInput() {
    setTimeout(() => {
      findInputEl?.focus();
      findInputEl?.select();
    }, 10);
  }

  function closeBar() {
    appState.findReplaceOpen = false;
    onClose?.();
  }

  function handleFindInput() {
    if (!findQuery) {
      matchCount = 0;
      currentMatchIndex = 0;
      onFind('', true, true);
      return;
    }
    applyResult(onFind(findQuery, true, true));
  }

  function handleFindNext() {
    if (findQuery) {
      applyResult(onFind(findQuery, true, false));
    }
  }

  function handleFindPrev() {
    if (findQuery) {
      applyResult(onFind(findQuery, false, false));
    }
  }

  function handleReplace() {
    if (findQuery) {
      applyResult(onReplace(findQuery, replaceQuery));
    }
  }

  function handleReplaceAll() {
    if (findQuery) {
      applyResult(onReplaceAll(findQuery, replaceQuery));
    }
  }

  function autoFocus(el: HTMLElement) {
    setTimeout(() => el?.focus(), 10);
  }

  function handleBarKeydown(e: KeyboardEvent) {
    if (e.key === 'Escape') {
      e.preventDefault();
      e.stopPropagation();
      closeBar();
    }
  }

  $effect(() => {
    const isOpen = appState.findReplaceOpen;
    const _tabId = appState.activeTabId;
    const _tabContent = appState.activeTab?.content;
    if (!isOpen) return;
    if (!appState.activeTab || !findQuery) {
      matchCount = 0;
      currentMatchIndex = 0;
      return;
    }
    const timer = setTimeout(() => {
      if (appState.findReplaceOpen && findQuery) {
        applyResult(onFind(findQuery, true, true));
      }
    }, 0);
    return () => clearTimeout(timer);
  });
</script>

{#if appState.findReplaceOpen}
  <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
  <div
    role="search"
    aria-label="Find and Replace"
    onkeydown={handleBarKeydown}
    class="px-4 py-1 border-b flex flex-wrap items-center gap-1.5 text-xs select-none shadow-xs"
    style="background-color: var(--bg-toolbar); border-color: var(--border);"
  >
    <!-- Find Group -->
    <div
      class="flex-1 min-w-[140px] flex items-center gap-1.5 px-2.5 py-1 rounded-lg border shadow-xs"
      style="background-color: var(--bg-input); border-color: var(--border);"
    >
      <Search size={14} class="shrink-0" style="color: var(--text-tertiary);" />
      <input
        bind:this={findInputEl}
        type="text"
        bind:value={findQuery}
        oninput={handleFindInput}
        placeholder="Find in note..."
        aria-label="Find in note"
        onkeydown={(e) => {
          if (e.key === 'Enter') {
            e.preventDefault();
            if (e.shiftKey) handleFindPrev();
            else handleFindNext();
          }
        }}
        class="bg-transparent outline-none flex-1 min-w-[90px] text-xs"
        style="color: var(--text-primary);"
        use:autoFocus
      />
      {#if findQuery.length > 0}
        <span
          class="text-[11px] font-medium whitespace-nowrap shrink-0 px-1"
          style="color: var(--text-tertiary);"
          aria-live="polite"
        >
          {matchCount > 0 ? `${currentMatchIndex} of ${matchCount}` : 'No matches'}
        </span>
      {/if}
      <button
        type="button"
        onclick={handleFindPrev}
        disabled={!findQuery || matchCount === 0}
        class="p-0.5 rounded hover:bg-black/10 dark:hover:bg-white/10 cursor-pointer shrink-0 disabled:opacity-40 disabled:cursor-not-allowed"
        title="Previous match (Shift+Enter)"
        aria-label="Previous match"
      >
        <ChevronUp size={14} />
      </button>
      <button
        type="button"
        onclick={handleFindNext}
        disabled={!findQuery || matchCount === 0}
        class="p-0.5 rounded hover:bg-black/10 dark:hover:bg-white/10 cursor-pointer shrink-0 disabled:opacity-40 disabled:cursor-not-allowed"
        title="Next match (Enter)"
        aria-label="Next match"
      >
        <ChevronDown size={14} />
      </button>
    </div>

    <!-- Replace Group -->
    <div
      class="flex-1 min-w-[140px] flex items-center gap-1.5 px-2.5 py-1 rounded-lg border shadow-xs"
      style="background-color: var(--bg-input); border-color: var(--border);"
    >
      <Replace size={14} class="shrink-0" style="color: var(--text-tertiary);" />
      <input
        type="text"
        bind:value={replaceQuery}
        placeholder="Replace with..."
        aria-label="Replace with"
        onkeydown={(e) => {
          if (e.key === 'Enter') {
            e.preventDefault();
            handleReplace();
          }
        }}
        class="bg-transparent outline-none flex-1 min-w-[90px] text-xs"
        style="color: var(--text-primary);"
      />
    </div>

    <!-- Action Buttons -->
    <div class="flex items-center gap-1.5 shrink-0">
      <button
        type="button"
        onclick={handleReplace}
        disabled={!findQuery}
        class="px-2.5 py-1 rounded-lg border text-xs font-medium hover:bg-black/5 dark:hover:bg-white/10 active:scale-95 transition-all cursor-pointer disabled:opacity-40 disabled:cursor-not-allowed"
        style="background-color: var(--bg-sidebar); border-color: var(--border); color: var(--text-primary);"
      >
        Replace
      </button>
      <button
        type="button"
        onclick={handleReplaceAll}
        disabled={!findQuery}
        class="px-2.5 py-1 rounded-lg border text-xs font-medium hover:bg-black/5 dark:hover:bg-white/10 active:scale-95 transition-all cursor-pointer disabled:opacity-40 disabled:cursor-not-allowed"
        style="background-color: var(--bg-sidebar); border-color: var(--border); color: var(--text-primary);"
      >
        Replace All
      </button>
      <button
        type="button"
        onclick={closeBar}
        class="p-1 rounded-lg hover:bg-black/10 dark:hover:bg-white/10 cursor-pointer text-[var(--text-tertiary)] hover:text-[var(--text-primary)] transition-colors"
        title="Close (Esc)"
        aria-label="Close Find and Replace"
      >
        <X size={15} />
      </button>
    </div>
  </div>
{/if}
