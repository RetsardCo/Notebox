<script lang="ts">
  import { onMount } from 'svelte';
  import { appState } from '$lib/stores/appState.svelte';
  import {
    computeAutoFollowScrollLeft,
    isTabFullyVisible,
  } from '$lib/utils/tabAutoFollow';
  import {
    createTabScrollAnimator,
    normalizeWheelDelta,
  } from '$lib/utils/tabSmoothScroll';
  import { Plus, X, FileText, Lock, ChevronLeft, ChevronRight } from '@lucide/svelte';

  let scrollContainer = $state<HTMLDivElement | null>(null);
  let hasOverflow = $state(false);
  let canScrollLeft = $state(false);
  let canScrollRight = $state(false);

  function checkOverflow() {
    if (!scrollContainer) return;
    const { scrollLeft, scrollWidth, clientWidth } = scrollContainer;
    hasOverflow = scrollWidth > clientWidth + 2;
    canScrollLeft = scrollLeft > 2;
    canScrollRight = scrollLeft + clientWidth < scrollWidth - 2;
  }

  function handleTabClick(tabId: string) {
    appState.setActiveTab(tabId, 'tab-click');
  }

  function handleTabClose(tabId: string, e: MouseEvent) {
    e.preventDefault();
    e.stopPropagation();
    appState.closeTab(tabId);
    setTimeout(checkOverflow, 50);
  }

  function handleAuxClick(tabId: string, e: MouseEvent) {
    if (e.button === 1) {
      e.preventDefault();
      e.stopPropagation();
      appState.closeTab(tabId);
      setTimeout(checkOverflow, 50);
    }
  }

  const USER_SCROLL_RESTORE_DEBOUNCE_MS = 180;
  const PROGRAMMATIC_SCROLL_TIMEOUT_MS = 550;

  let settleFollowTimer: ReturnType<typeof setTimeout> | null = null;
  let userScrollRestoreTimer: ReturnType<typeof setTimeout> | null = null;
  let programmaticClearTimer: ReturnType<typeof setTimeout> | null = null;
  let isProgrammaticScroll = false;
  let programmaticTargetLeft: number | null = null;
  let isPointerDraggingScroll = false;

  const scrollAnimator = createTabScrollAnimator({
    getContainer: () => scrollContainer,
    onFrame: checkOverflow,
  });

  function getTabElement(tabId: string): HTMLElement | undefined {
    if (!scrollContainer) return undefined;
    return Array.from(scrollContainer.querySelectorAll<HTMLElement>('[data-tab-id]'))
      .find((el) => el.dataset.tabId === tabId);
  }

  function cancelSettleFollow() {
    if (settleFollowTimer) {
      clearTimeout(settleFollowTimer);
      settleFollowTimer = null;
    }
  }

  function cancelUserScrollRestore() {
    if (userScrollRestoreTimer) {
      clearTimeout(userScrollRestoreTimer);
      userScrollRestoreTimer = null;
    }
  }

  function clearProgrammaticFlag() {
    if (programmaticClearTimer) {
      clearTimeout(programmaticClearTimer);
      programmaticClearTimer = null;
    }
    isProgrammaticScroll = false;
    programmaticTargetLeft = null;
  }

  function cancelAllScrollTimers() {
    cancelSettleFollow();
    cancelUserScrollRestore();
  }

  function performControlledScroll(
    targetLeft: number,
    behavior: ScrollBehavior,
    targetEl?: HTMLElement,
    onSettled?: () => void,
  ) {
    if (!scrollContainer) return;
    cancelUserScrollRestore();
    clearProgrammaticFlag();
    isProgrammaticScroll = true;
    programmaticTargetLeft = targetLeft;

    if (scrollContainer.clientWidth === 0 && targetEl) {
      targetEl.scrollIntoView({ behavior, block: 'nearest', inline: 'nearest' });
      programmaticClearTimer = setTimeout(
        () => {
          clearProgrammaticFlag();
          checkOverflow();
          onSettled?.();
        },
        behavior === 'instant' ? 50 : PROGRAMMATIC_SCROLL_TIMEOUT_MS,
      );
      return;
    }

    const safetyTimeoutMs = behavior === 'instant' ? 50 : PROGRAMMATIC_SCROLL_TIMEOUT_MS;
    programmaticClearTimer = setTimeout(() => {
      clearProgrammaticFlag();
      checkOverflow();
      onSettled?.();
    }, safetyTimeoutMs);

    scrollAnimator.scrollTo(targetLeft, {
      instant: behavior === 'instant',
      tauMs: 55,
      onComplete: () => {
        clearProgrammaticFlag();
        checkOverflow();
        onSettled?.();
      },
    });
  }

  function scheduleUserScrollRestore(delayMs = USER_SCROLL_RESTORE_DEBOUNCE_MS) {
    cancelUserScrollRestore();
    if (
      !appState.autoFollowActiveTab ||
      !scrollContainer ||
      !appState.activeTabId ||
      isPointerDraggingScroll
    ) {
      return;
    }
    userScrollRestoreTimer = setTimeout(() => {
      userScrollRestoreTimer = null;
      if (
        !scrollContainer ||
        !appState.autoFollowActiveTab ||
        isPointerDraggingScroll ||
        isProgrammaticScroll
      ) {
        return;
      }
      scrollActiveTabIntoView('smooth', true);
    }, delayMs);
  }

  function handleWheel(e: WheelEvent) {
    if (!scrollContainer) return;
    cancelAllScrollTimers();
    clearProgrammaticFlag();
    const { delta, isPrecisionTrackpad } = normalizeWheelDelta(e, scrollContainer.clientWidth);
    if (delta !== 0) {
      e.preventDefault();
      scrollAnimator.scrollBy(delta, {
        tauMs: isPrecisionTrackpad
          ? scrollAnimator.TRACKPAD_TAU_MS
          : scrollAnimator.DEFAULT_WHEEL_TAU_MS,
      });
      checkOverflow();
      if (appState.autoFollowActiveTab) {
        scheduleUserScrollRestore(USER_SCROLL_RESTORE_DEBOUNCE_MS);
      }
    }
  }

  function scrollTabs(direction: 'left' | 'right') {
    if (!scrollContainer) return;
    cancelAllScrollTimers();
    clearProgrammaticFlag();
    const offset = direction === 'left' ? -220 : 220;
    scrollAnimator.scrollBy(offset, {
      tauMs: scrollAnimator.DEFAULT_BUTTON_TAU_MS,
    });
    checkOverflow();
    if (appState.autoFollowActiveTab) {
      scheduleUserScrollRestore(320);
    }
  }

  function scrollActiveTabIntoView(
    behavior: ScrollBehavior = 'instant',
    allowSettleRetry = true,
  ) {
    if (!scrollContainer || !appState.activeTabId) return;
    const activeId = appState.activeTabId;
    const activeEl = getTabElement(activeId);
    if (!activeEl) {
      checkOverflow();
      return;
    }

    const isFirstTab = activeEl === scrollContainer.firstElementChild;
    const targetLeft = computeAutoFollowScrollLeft({
      scrollLeft: scrollContainer.scrollLeft,
      scrollWidth: scrollContainer.scrollWidth,
      clientWidth: scrollContainer.clientWidth,
      containerRect: scrollContainer.getBoundingClientRect(),
      tabRect: activeEl.getBoundingClientRect(),
      isFirstTab,
      canScrollLeft,
    });

    if (targetLeft === null) {
      checkOverflow();
      return;
    }

    const useNativeScrollIntoView = !isFirstTab && canScrollLeft;
    cancelSettleFollow();
    performControlledScroll(
      targetLeft,
      behavior,
      useNativeScrollIntoView ? activeEl : undefined,
      behavior === 'smooth' && allowSettleRetry && appState.autoFollowActiveTab
        ? () => {
            requestAnimationFrame(() => {
              if (
                !scrollContainer ||
                !appState.autoFollowActiveTab ||
                appState.activeTabId !== activeId ||
                isPointerDraggingScroll
              ) {
                return;
              }
              const el = getTabElement(activeId);
              if (!el) return;
              const retryLeft = computeAutoFollowScrollLeft({
                scrollLeft: scrollContainer.scrollLeft,
                scrollWidth: scrollContainer.scrollWidth,
                clientWidth: scrollContainer.clientWidth,
                containerRect: scrollContainer.getBoundingClientRect(),
                tabRect: el.getBoundingClientRect(),
                isFirstTab: el === scrollContainer.firstElementChild,
                canScrollLeft,
              });
              if (retryLeft !== null) {
                scrollActiveTabIntoView('smooth', false);
              }
              checkOverflow();
            });
          }
        : undefined,
    );
    checkOverflow();
  }

  function handleScroll() {
    if (!scrollContainer) return;
    checkOverflow();

    if (isProgrammaticScroll) {
      if (
        programmaticTargetLeft !== null &&
        Math.abs(scrollContainer.scrollLeft - programmaticTargetLeft) <= 8
      ) {
        if (programmaticClearTimer) clearTimeout(programmaticClearTimer);
        programmaticClearTimer = setTimeout(() => {
          clearProgrammaticFlag();
          checkOverflow();
        }, 80);
      }
      return;
    }

    if (!appState.autoFollowActiveTab) {
      return;
    }

    if (isPointerDraggingScroll) {
      cancelUserScrollRestore();
      return;
    }

    const activeId = appState.activeTabId;
    if (!activeId) return;
    const activeEl = getTabElement(activeId);
    if (!activeEl) return;

    if (!isTabFullyVisible(scrollContainer.getBoundingClientRect(), activeEl.getBoundingClientRect())) {
      scheduleUserScrollRestore(USER_SCROLL_RESTORE_DEBOUNCE_MS);
    } else {
      cancelUserScrollRestore();
    }
  }

  function handleScrollEnd() {
    if (!scrollContainer) return;
    if (isProgrammaticScroll) {
      clearProgrammaticFlag();
      checkOverflow();
      return;
    }
    if (!appState.autoFollowActiveTab || isPointerDraggingScroll) {
      return;
    }
    const activeId = appState.activeTabId;
    if (!activeId) return;
    const activeEl = getTabElement(activeId);
    if (
      activeEl &&
      !isTabFullyVisible(scrollContainer.getBoundingClientRect(), activeEl.getBoundingClientRect())
    ) {
      scheduleUserScrollRestore(80);
    }
  }

  function handlePointerDown(e: PointerEvent) {
    if (!scrollContainer || e.target !== scrollContainer) return;
    isPointerDraggingScroll = true;
    scrollAnimator.cancel();
    cancelAllScrollTimers();
    clearProgrammaticFlag();
  }

  function handleTabKeydown(tabId: string, index: number, e: KeyboardEvent) {
    if (e.target !== e.currentTarget) return;
    if (e.key === 'Enter' || e.key === ' ') {
      e.preventDefault();
      handleTabClick(tabId);
      return;
    }
    if (e.key === 'ArrowRight' || e.key === 'ArrowLeft' || e.key === 'Home' || e.key === 'End') {
      const tabs = appState.tabs;
      if (tabs.length === 0) return;
      e.preventDefault();
      let nextIndex = index;
      if (e.key === 'ArrowRight') {
        nextIndex = (index + 1) % tabs.length;
      } else if (e.key === 'ArrowLeft') {
        nextIndex = (index - 1 + tabs.length) % tabs.length;
      } else if (e.key === 'Home') {
        nextIndex = 0;
      } else if (e.key === 'End') {
        nextIndex = tabs.length - 1;
      }
      const targetTab = tabs[nextIndex];
      if (!targetTab) return;
      appState.setActiveTab(targetTab.id, 'keyboard-arrow');
      requestAnimationFrame(() => {
        if (!scrollContainer || appState.passwordModalOpen) return;
        const targetEl = Array.from(scrollContainer.querySelectorAll<HTMLElement>('[role="tab"]'))
          .find((el) => el.dataset.tabId === targetTab.id);
        targetEl?.focus({ preventScroll: true });
      });
    }
  }

  let completedFollowSeq = -1;

  // Keep overflow chevrons accurate whenever tab count changes without touching auto-follow timers
  $effect(() => {
    const _tabCount = appState.tabs.length;
    if (!scrollContainer) return;
    const overflowTimer = setTimeout(checkOverflow, 30);
    return () => clearTimeout(overflowTimer);
  });

  // Scroll active tab into view when auto-follow is enabled and a tab is activated/opened
  $effect(() => {
    const activeId = appState.activeTabId;
    const seq = appState.tabActivationSeq;
    const _trigger = appState.tabActivationSource;
    const autoFollow = appState.autoFollowActiveTab;
    if (!scrollContainer) return;

    if (!autoFollow) {
      completedFollowSeq = -1;
      scrollAnimator.cancel();
      cancelAllScrollTimers();
      clearProgrammaticFlag();
      return;
    }

    if (activeId && seq !== completedFollowSeq) {
      const scrollTimer = setTimeout(() => {
        if (!appState.autoFollowActiveTab || appState.activeTabId !== activeId) return;
        completedFollowSeq = seq;
        scrollActiveTabIntoView('smooth', true);
      }, 30);
      return () => clearTimeout(scrollTimer);
    }
  });

  onMount(() => {
    checkOverflow();

    const handleWindowPointerEnd = () => {
      if (!isPointerDraggingScroll) return;
      isPointerDraggingScroll = false;
      if (appState.autoFollowActiveTab) {
        scheduleUserScrollRestore(120);
      }
    };
    window.addEventListener('pointerup', handleWindowPointerEnd);
    window.addEventListener('pointercancel', handleWindowPointerEnd);

    if (typeof ResizeObserver === 'undefined' || !scrollContainer) {
      return () => {
        scrollAnimator.cancel();
        cancelAllScrollTimers();
        clearProgrammaticFlag();
        window.removeEventListener('pointerup', handleWindowPointerEnd);
        window.removeEventListener('pointercancel', handleWindowPointerEnd);
      };
    }

    let lastWidth = scrollContainer.clientWidth;
    const ro = new ResizeObserver(() => {
      if (!scrollContainer) return;
      const nextWidth = scrollContainer.clientWidth;
      const widthChanged = nextWidth !== lastWidth;
      lastWidth = nextWidth;
      checkOverflow();
      if (
        widthChanged &&
        appState.autoFollowActiveTab &&
        !isProgrammaticScroll &&
        !isPointerDraggingScroll &&
        !scrollAnimator.isAnimating() &&
        userScrollRestoreTimer === null
      ) {
        scrollActiveTabIntoView('instant', false);
      }
    });
    ro.observe(scrollContainer);
    return () => {
      scrollAnimator.cancel();
      cancelAllScrollTimers();
      clearProgrammaticFlag();
      window.removeEventListener('pointerup', handleWindowPointerEnd);
      window.removeEventListener('pointercancel', handleWindowPointerEnd);
      ro.disconnect();
    };
  });
</script>

<div
  class="panel-header-bar flex items-center border-b px-2.5 gap-1.5 select-none shrink-0"
  style="background-color: var(--bg-tabbar); border-color: var(--border-subtle);"
>

  <!-- Conditional Left Scroll Chevron (Only rendered when tabs overflow and can scroll left) -->
  {#if hasOverflow && canScrollLeft}
    <button
      onclick={() => scrollTabs('left')}
      class="w-6 h-7 flex items-center justify-center rounded-md transition-all shrink-0 cursor-pointer text-[var(--text-secondary)] hover:text-[var(--text-primary)] hover:bg-black/5 dark:hover:bg-white/10 active:scale-95"
      title="Scroll tabs left"
      aria-label="Scroll tabs left"
    >
      <ChevronLeft size={14} />
    </button>
  {/if}

  <!-- Scrollable Middle: Tabs List -->
  <div
    bind:this={scrollContainer}
    role="tablist"
    tabindex="-1"
    aria-label="Open notes"
    onwheel={handleWheel}
    onscroll={handleScroll}
    onscrollend={handleScrollEnd}
    onpointerdown={handlePointerDown}
    class="flex-1 flex items-center gap-1.5 overflow-x-auto min-w-0 px-1 py-1 no-scrollbar"
  >
    {#each appState.tabs as tab, index (tab.id)}
      {@const isActive = appState.activeTabId === tab.id}
      {@const isLocked = appState.isTabLocked(tab)}
      <div
        role="tab"
        tabindex="0"
        data-tab-id={tab.id}
        data-locked={isLocked ? 'true' : 'false'}
        aria-selected={isActive}
        onclick={() => handleTabClick(tab.id)}
        onauxclick={(e) => handleAuxClick(tab.id, e)}
        onkeydown={(e) => handleTabKeydown(tab.id, index, e)}
        class="group relative h-7 px-2.5 rounded-lg flex items-center gap-2 text-xs transition-all cursor-pointer shrink-0 max-w-[200px] min-w-[120px] select-none border {isActive ? 'shadow-xs font-semibold' : 'hover:bg-black/5 dark:hover:bg-white/5 font-normal'}"
        style={isActive
          ? 'background-color: var(--bg-tab-active); border-color: var(--border-tab-active, var(--border)); color: var(--text-primary);'
          : 'background-color: transparent; border-color: transparent; color: var(--text-secondary);'}
        title={tab.title || 'Untitled'}
      >
        {#if isLocked}
          <Lock
            size={12}
            style="color: {isActive ? 'var(--accent)' : 'var(--text-tertiary)'};"
            class="shrink-0"
            aria-label="Locked note"
          />
        {:else}
          <FileText
            size={13}
            style="color: {isActive ? 'var(--accent)' : 'var(--text-tertiary)'};"
            class="shrink-0"
          />
        {/if}
        
        <span class="truncate text-[11.5px] flex-1 text-left">{tab.title || 'Untitled'}</span>

        <!-- Trailing slot for dirty indicator / close button -->
        <div class="flex items-center gap-1 shrink-0">
          {#if tab.is_dirty}
            <span
              class="w-1.5 h-1.5 rounded-full pointer-events-none shrink-0"
              style="background-color: var(--accent);"
              title="Unsaved changes"
            ></span>
          {/if}

          <button
            onclick={(e) => handleTabClose(tab.id, e)}
            class="w-5 h-5 flex items-center justify-center p-0.5 rounded-md transition-opacity duration-150 {isActive ? 'opacity-70 hover:opacity-100' : 'opacity-0 group-hover:opacity-70 group-focus-within:opacity-70 focus-visible:opacity-100 hover:!opacity-100'} hover:bg-black/10 dark:hover:bg-white/15 cursor-pointer text-[var(--text-tertiary)] hover:text-[var(--text-primary)] shrink-0"
            title="Close Tab (Ctrl+W)"
            aria-label="Close Tab"
          >
            <X size={11} />
          </button>
        </div>
      </div>
    {/each}
  </div>

  <!-- Conditional Right Scroll Chevron (Only rendered when tabs overflow and can scroll right) -->
  {#if hasOverflow && canScrollRight}
    <button
      onclick={() => scrollTabs('right')}
      class="w-6 h-7 flex items-center justify-center rounded-md transition-all shrink-0 cursor-pointer text-[var(--text-secondary)] hover:text-[var(--text-primary)] hover:bg-black/5 dark:hover:bg-white/10 active:scale-95"
      title="Scroll tabs right"
      aria-label="Scroll tabs right"
    >
      <ChevronRight size={14} />
    </button>
  {/if}

  <div class="w-px h-3.5 mx-0.5 opacity-30 shrink-0" style="background-color: var(--border);"></div>

  <!-- Pinned Trailing: Add Tab Button -->
  <button
    onclick={() => {
      appState.createScratchTab();
      setTimeout(checkOverflow, 50);
    }}
    class="w-7 h-7 flex items-center justify-center rounded-lg transition-colors cursor-pointer shrink-0 text-[var(--text-secondary)] hover:text-[var(--text-primary)] hover:bg-black/5 dark:hover:bg-white/10"
    title="New Tab (Ctrl+T)"
    aria-label="New Tab"
  >
    <Plus size={15} />
  </button>
</div>
