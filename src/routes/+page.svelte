<script lang="ts">
  import { onMount, tick } from 'svelte';
  import { appState } from '$lib/stores/appState.svelte';
  import { isTauri, windowLifecycleService } from '$lib/services/ipc';
  import TitleBar from '$lib/components/layout/TitleBar.svelte';
  import Sidebar from '$lib/components/layout/Sidebar.svelte';
  import NoteList from '$lib/components/layout/NoteList.svelte';
  import TabBar from '$lib/components/layout/TabBar.svelte';
  import Toolbar from '$lib/components/layout/Toolbar.svelte';
  import FindReplace from '$lib/components/layout/FindReplace.svelte';
  import Editor from '$lib/components/layout/Editor.svelte';
  import StatusBar from '$lib/components/layout/StatusBar.svelte';
  import ToastHost from '$lib/components/layout/ToastHost.svelte';
  import SettingsModal from '$lib/components/modals/SettingsModal.svelte';
  import PasswordModal from '$lib/components/modals/PasswordModal.svelte';
  import ExportModal from '$lib/components/modals/ExportModal.svelte';
  import ConfirmModal from '$lib/components/modals/ConfirmModal.svelte';
  import { handleZoomKey } from '$lib/utils/zoom';

  let editorComponent = $state<any>(null);
  let findReplaceComponent = $state<any>(null);

  function openExportModal() {
    if (!appState.activeTab) {
      appState.pushToast({
        type: 'info',
        message: 'Open a note before exporting.',
      });
      return;
    }
    if (appState.isTabLockedAndUnauthenticated(appState.activeTab)) {
      appState.pushToast({
        type: 'warning',
        message: 'Unlock this note before exporting.',
      });
      return;
    }
    appState.setExportModalOpen(true);
  }

  // Splitter dragging
  let isDraggingSidebar = $state(false);
  let isDraggingNoteList = $state(false);

  function onMouseDownSidebarSplitter(e: MouseEvent) {
    e.preventDefault();
    isDraggingSidebar = true;
    document.body.style.userSelect = 'none';
    document.body.style.cursor = 'col-resize';
    window.addEventListener('mousemove', onMouseMoveSplitter);
    window.addEventListener('mouseup', onMouseUpSplitter);
  }

  function onMouseDownNoteListSplitter(e: MouseEvent) {
    e.preventDefault();
    isDraggingNoteList = true;
    document.body.style.userSelect = 'none';
    document.body.style.cursor = 'col-resize';
    window.addEventListener('mousemove', onMouseMoveSplitter);
    window.addEventListener('mouseup', onMouseUpSplitter);
  }

  function getSplitterMetrics() {
    const workspace = document.querySelector<HTMLElement>('.workspace-container');
    const wsRect = workspace?.getBoundingClientRect();
    const wsStyle = workspace ? getComputedStyle(workspace) : null;
    const workspaceLeft = wsRect?.left ?? 0;
    const workspaceWidth = wsRect?.width ?? (typeof window !== 'undefined' ? window.innerWidth : 1200);
    const padLeft = wsStyle ? (parseFloat(wsStyle.paddingLeft) || 10) : 10;
    const padRight = wsStyle ? (parseFloat(wsStyle.paddingRight) || 10) : 10;
    const wsGap = wsStyle ? (parseFloat(wsStyle.gap) || 0) : 0;

    const splitterHandles = workspace ? Array.from(workspace.querySelectorAll<HTMLElement>('.splitter-handle')) : [];
    const splitterWidth = splitterHandles[0]
      ? (splitterHandles[0].getBoundingClientRect().width || parseFloat(getComputedStyle(splitterHandles[0]).width) || padLeft)
      : padLeft;
    const totalSplitterWidth = splitterHandles.reduce(
      (sum, el) => sum + (el.getBoundingClientRect().width || parseFloat(getComputedStyle(el).width) || splitterWidth),
      0,
    );
    const childCount = workspace ? workspace.children.length : 0;
    const totalGaps = wsGap * Math.max(0, childCount - 1);

    const rootStyle = typeof document !== 'undefined' ? getComputedStyle(document.documentElement) : null;
    const sidebarMin = rootStyle ? (parseFloat(rootStyle.getPropertyValue('--sidebar-min-width')) || 200) : 200;
    const noteListMin = rootStyle ? (parseFloat(rootStyle.getPropertyValue('--notelist-min-width')) || 240) : 240;
    const editorMin = rootStyle ? (parseFloat(rootStyle.getPropertyValue('--editor-min-width')) || 320) : 320;

    const sidebarEl = workspace?.querySelector<HTMLElement>('.sidebar-panel');
    const renderedSidebarWidth = appState.sidebarCollapsed
      ? 0
      : (sidebarEl?.getBoundingClientRect().width || appState.sidebarWidth);

    const siblingMinForSidebar = appState.noteListCollapsed ? 0 : noteListMin;
    const maxSidebarWidth = Math.max(
      sidebarMin,
      Math.min(380, Math.floor(workspaceWidth - padLeft - padRight - editorMin - siblingMinForSidebar - totalSplitterWidth - totalGaps)),
    );
    const maxNoteListWidth = Math.max(
      noteListMin,
      Math.min(480, Math.floor(workspaceWidth - padLeft - padRight - renderedSidebarWidth - editorMin - totalSplitterWidth - totalGaps)),
    );

    return {
      workspaceLeft,
      padLeft,
      wsGap,
      splitterWidth,
      renderedSidebarWidth,
      sidebarMin,
      maxSidebarWidth,
      noteListMin,
      maxNoteListWidth,
    };
  }

  function onMouseMoveSplitter(e: MouseEvent) {
    const metrics = getSplitterMetrics();

    if (isDraggingSidebar) {
      const rawWidth = e.clientX - metrics.workspaceLeft - metrics.padLeft;
      const newWidth = Math.max(metrics.sidebarMin, Math.min(metrics.maxSidebarWidth, Math.round(rawWidth)));
      appState.sidebarWidth = newWidth;
    } else if (isDraggingNoteList) {
      const sidebarGutter = appState.sidebarCollapsed ? 0 : (metrics.splitterWidth + metrics.wsGap);
      const rawWidth = e.clientX - metrics.workspaceLeft - metrics.padLeft - metrics.renderedSidebarWidth - sidebarGutter;
      const newWidth = Math.max(metrics.noteListMin, Math.min(metrics.maxNoteListWidth, Math.round(rawWidth)));
      appState.noteListWidth = newWidth;
    }
  }

  function cleanupSplitterDrag() {
    isDraggingSidebar = false;
    isDraggingNoteList = false;
    document.body.style.userSelect = '';
    document.body.style.cursor = '';
    window.removeEventListener('mousemove', onMouseMoveSplitter);
    window.removeEventListener('mouseup', onMouseUpSplitter);
  }

  function onMouseUpSplitter() {
    cleanupSplitterDrag();
    appState.scheduleSessionSave();
  }

  function handleSplitterKeydown(e: KeyboardEvent, target: 'sidebar' | 'notelist') {
    if (e.key !== 'ArrowLeft' && e.key !== 'ArrowRight' && e.key !== 'Home') return;
    e.preventDefault();
    const metrics = getSplitterMetrics();
    const step = 16;

    if (target === 'sidebar') {
      let next = appState.sidebarWidth;
      if (e.key === 'ArrowLeft') next -= step;
      else if (e.key === 'ArrowRight') next += step;
      else if (e.key === 'Home') next = 240;
      appState.sidebarWidth = Math.max(metrics.sidebarMin, Math.min(metrics.maxSidebarWidth, Math.round(next)));
    } else {
      let next = appState.noteListWidth;
      if (e.key === 'ArrowLeft') next -= step;
      else if (e.key === 'ArrowRight') next += step;
      else if (e.key === 'Home') next = 300;
      appState.noteListWidth = Math.max(metrics.noteListMin, Math.min(metrics.maxNoteListWidth, Math.round(next)));
    }
    appState.scheduleSessionSave();
  }

  function handleKeydown(e: KeyboardEvent) {
    if (appState.hasOpenModal) return;

    // Check for Ctrl (or Cmd on Mac)
    const ctrl = e.ctrlKey || e.metaKey;

    if (ctrl && !e.shiftKey && !e.altKey && e.key.toLowerCase() === 'c') {
      const activeEl = document.activeElement;
      let text = '';
      if (activeEl instanceof HTMLInputElement || activeEl instanceof HTMLTextAreaElement) {
        const start = activeEl.selectionStart ?? 0;
        const end = activeEl.selectionEnd ?? 0;
        if (start !== end) {
          text = activeEl.value.substring(start, end);
        }
      }
      if (!text) {
        text = window.getSelection()?.toString() || '';
      }
      if (text && text.length > 0) {
        navigator.clipboard.writeText(text).catch((err) => {
          console.warn('Failed to copy text:', err);
          appState.pushToast({
            type: 'error',
            message: 'Failed to copy text to clipboard.',
          });
        });
      }
    } else if (ctrl && !e.shiftKey && !e.altKey && e.key === ',') {
      e.preventDefault();
      appState.settingsOpen = true;
    } else if (ctrl && !e.shiftKey && e.key.toLowerCase() === 'n') {
      e.preventDefault();
      appState.createNewNote();
    } else if (ctrl && !e.shiftKey && e.key.toLowerCase() === 't') {
      e.preventDefault();
      appState.createScratchTab();
    } else if (ctrl && !e.shiftKey && e.key.toLowerCase() === 'w') {
      e.preventDefault();
      if (appState.activeTabId) {
        appState.closeTab(appState.activeTabId);
      }
    } else if (ctrl && !e.shiftKey && e.key.toLowerCase() === 's') {
      e.preventDefault();
      appState.saveActiveNote();
    } else if (ctrl && e.shiftKey && e.key.toLowerCase() === 's') {
      e.preventDefault();
      openExportModal();
    } else if (ctrl && !e.shiftKey && e.key.toLowerCase() === 'f') {
      e.preventDefault();
      appState.findReplaceOpen = true;
      void tick().then(() => {
        findReplaceComponent?.focusFindInput?.();
      });
    } else if (ctrl && !e.shiftKey && e.key.toLowerCase() === 'h') {
      e.preventDefault();
      appState.findReplaceOpen = !appState.findReplaceOpen;
      if (appState.findReplaceOpen) {
        void tick().then(() => {
          findReplaceComponent?.focusFindInput?.();
        });
      }
    } else if (ctrl && e.shiftKey && e.key.toLowerCase() === 'd') {
      e.preventDefault();
      appState.toggleTheme();
    } else if (ctrl && !e.shiftKey && e.key === '\\') {
      e.preventDefault();
      appState.toggleSidebar();
    } else if (ctrl && e.shiftKey && e.key.toLowerCase() === 'p') {
      e.preventDefault();
      if (appState.activeTab?.note_id) {
        const n = appState.activeNoteRecord ?? appState.getNoteRecord(appState.activeTab.note_id);
        if (n) appState.togglePinNote(n.id, n.pinned);
      }
    } else if (ctrl && !e.shiftKey && e.key.toLowerCase() === 'p') {
      e.preventDefault();
      openExportModal();
    } else if (ctrl && !e.shiftKey && (e.key === '1' || e.key === '2' || e.key === '3')) {
      e.preventDefault();
      editorComponent?.executeCommand('heading', parseInt(e.key, 10));
    } else if (ctrl && e.shiftKey && e.key.toLowerCase() === 'c') {
      e.preventDefault();
      editorComponent?.executeCommand('taskList');
    } else if (ctrl && !e.shiftKey && e.key.toLowerCase() === 'k') {
      e.preventDefault();
      if (appState.sidebarCollapsed) {
        appState.toggleSidebar();
      }
      setTimeout(() => {
        const searchEl = document.getElementById('sidebar-search-input') as HTMLInputElement | null;
        if (searchEl) {
          searchEl.focus();
          searchEl.select();
        }
      }, 50);
    } else if (ctrl && e.shiftKey && e.key.toLowerCase() === 'k') {
      e.preventDefault();
      editorComponent?.executeCommand('codeBlock');
    } else if (ctrl && e.shiftKey && e.key.toLowerCase() === 't') {
      e.preventDefault();
      editorComponent?.executeCommand('insertTable');
    } else if (ctrl && e.shiftKey && e.key.toLowerCase() === 'i') {
      e.preventDefault();
      editorComponent?.triggerImageUpload();
    } else if (ctrl && e.key === 'Tab') {
      e.preventDefault();
      if (e.shiftKey) appState.prevTab();
      else appState.nextTab();
    } else {
      const zoomResult = handleZoomKey(e, appState.zoomLevel);
      if (zoomResult.handled) {
        appState.setZoomLevel(zoomResult.newZoom);
        return;
      }
    }
  }

  function handleWindowWheel(e: WheelEvent) {
    if (e.ctrlKey || e.metaKey) {
      e.preventDefault();
    }
  }

  function handleBeforeUnload() {
    void appState.flushOnClose();
  }

  onMount(() => {
    let disposed = false;
    const revealMainWindow = () => {
      if (!isTauri || disposed) return;
      const invokeShow = () => {
        if (disposed) return;
        void windowLifecycleService.showMainWindow().catch((err) => {
          console.warn('Failed to show main window:', err);
        });
      };
      void tick().then(() => {
        if (disposed) return;
        if (typeof requestAnimationFrame !== 'undefined') {
          requestAnimationFrame(() => {
            if (disposed) return;
            requestAnimationFrame(() => invokeShow());
          });
        } else {
          invokeShow();
        }
      });
    };

    void appState.init().finally(revealMainWindow);
    window.addEventListener('keydown', handleKeydown);
    window.addEventListener('wheel', handleWindowWheel, { passive: false });
    window.addEventListener('beforeunload', handleBeforeUnload);

    let unlistenCloseRequested: (() => void) | null = null;
    let unlistenCloseTimeout: (() => void) | null = null;

    if (isTauri) {
      void import('@tauri-apps/api/event')
        .then(async ({ listen }) => {
          const offReq = await listen<{ epoch?: number }>('app://close-requested', (event) => {
            void appState.requestAppClose(
              'native',
              () => appState.flushOnClose(),
              typeof event.payload?.epoch === 'number' ? event.payload.epoch : null,
            );
          });
          const offTimeout = await listen('app://close-timeout', () => {
            appState.pushToast({
              type: 'error',
              message: 'Close interrupted: saving pending changes timed out.',
              detail: 'Press Ctrl+S to save your note before closing.',
            });
          });
          if (disposed) {
            offReq();
            offTimeout();
          } else {
            unlistenCloseRequested = offReq;
            unlistenCloseTimeout = offTimeout;
          }
        })
        .catch((err) => {
          console.warn('Failed to register native close listeners:', err);
        });
    }

    return () => {
      disposed = true;
      unlistenCloseRequested?.();
      unlistenCloseTimeout?.();
      cleanupSplitterDrag();
      window.removeEventListener('keydown', handleKeydown);
      window.removeEventListener('wheel', handleWindowWheel);
      window.removeEventListener('beforeunload', handleBeforeUnload);
    };
  });
</script>

<svelte:head>
  <title>Notebox — {appState.activeTab?.title || 'Notes'}</title>
</svelte:head>

<div class="w-screen h-screen flex flex-col overflow-hidden" style="background-color: var(--bg-titlebar);">
  <!-- Custom macOS Window Titlebar with 3 Interactive Dots -->
  <TitleBar />

  {#if appState.vaultDiagnostic}
    {@const diag = appState.vaultDiagnostic}
    <main
      data-testid="vault-recovery-view"
      role="alert"
      class="flex-1 flex items-center justify-center p-6 overflow-y-auto"
      style="background-color: var(--bg-window); color: var(--text-primary);"
    >
      <div
        class="w-full max-w-xl rounded-2xl border p-6 shadow-xl space-y-5"
        style="background-color: var(--bg-modal); border-color: var(--border-subtle);"
      >
        <div class="flex items-start justify-between gap-3">
          <div class="space-y-1">
            <span
              data-testid="vault-diagnostic-kind"
              class="inline-block px-2.5 py-0.5 rounded-full text-[11px] font-mono font-semibold bg-amber-500/15 text-amber-600 dark:text-amber-400"
            >
              {diag.kind}
            </span>
            <h1 class="text-lg font-bold tracking-tight" style="color: var(--text-primary);">
              {diag.title}
            </h1>
          </div>
        </div>

        <p class="text-sm leading-relaxed" style="color: var(--text-secondary);">
          {diag.message}
        </p>

        <div
          class="p-3.5 rounded-xl border text-xs space-y-1.5 font-mono break-all"
          style="background-color: var(--bg-input); border-color: var(--border-subtle); color: var(--text-secondary);"
        >
          {#if diag.path}
            <div><strong style="color: var(--text-primary);">Vault path:</strong> {diag.path}</div>
          {/if}
          {#if diag.config_path}
            <div><strong style="color: var(--text-primary);">Config file:</strong> {diag.config_path}</div>
          {/if}
          <div><strong style="color: var(--text-primary);">Detail:</strong> {diag.detail}</div>
        </div>

        <p class="text-xs leading-relaxed" style="color: var(--text-tertiary);">
          Your existing files were not deleted, renamed, or overwritten with an empty replacement vault.
        </p>

        <div class="flex items-center justify-end gap-2.5 pt-1">
          {#if diag.path || diag.config_path}
            <button
              type="button"
              onclick={() => {
                const target = diag.path || diag.config_path || '';
                if (target && typeof navigator !== 'undefined' && navigator.clipboard) {
                  void navigator.clipboard.writeText(target);
                }
              }}
              class="px-3.5 py-2 rounded-xl border text-xs font-medium cursor-pointer transition hover:bg-black/5 dark:hover:bg-white/10"
              style="background-color: var(--bg-input); border-color: var(--border-subtle); color: var(--text-primary);"
            >
              Copy Path
            </button>
          {/if}
          {#if diag.can_retry}
            <button
              type="button"
              data-testid="vault-recovery-retry"
              disabled={appState.isRetryingVault}
              onclick={() => void appState.retryVaultConnection()}
              class="px-4 py-2 rounded-xl text-xs font-semibold cursor-pointer transition disabled:opacity-50"
              style="background-color: var(--accent); color: var(--accent-contrast, #ffffff);"
            >
              {appState.isRetryingVault ? 'Retrying...' : 'Retry Connection'}
            </button>
          {/if}
        </div>
      </div>
    </main>
  {:else}
  <!-- Three-panel workspace with consistent island gutters -->
  <main class="flex-1 flex flex-row overflow-hidden min-h-0 workspace-container">
    <!-- Column 1: Sidebar (Folders, Smart Folders, Tags) -->
    {#if !appState.sidebarCollapsed}
      <aside
        class="sidebar-panel transition-[width] duration-200 ease-in-out"
        class:transition-none={isDraggingSidebar || isDraggingNoteList}
        style="width: {appState.sidebarWidth}px;"
      >
        <Sidebar />
      </aside>

      <!-- Sidebar resize gutter -->
      <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
      <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
      <div
        class="splitter-handle transition-colors {isDraggingSidebar ? 'is-dragging' : ''}"
        onmousedown={onMouseDownSidebarSplitter}
        onkeydown={(e) => handleSplitterKeydown(e, 'sidebar')}
        role="separator"
        tabindex="0"
        aria-label="Resize sidebar"
        aria-orientation="vertical"
        aria-valuemin={200}
        aria-valuemax={380}
        aria-valuenow={appState.sidebarWidth}
      ></div>
    {/if}

    <!-- Column 2: Note Cards List -->
    {#if !appState.noteListCollapsed}
      <section
        class="notelist-panel transition-[width] duration-200 ease-in-out"
        class:transition-none={isDraggingSidebar || isDraggingNoteList}
        style="width: {appState.noteListWidth}px;"
      >
        <NoteList />
      </section>

      <!-- Notes-list resize gutter -->
      <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
      <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
      <div
        class="splitter-handle transition-colors {isDraggingNoteList ? 'is-dragging' : ''}"
        onmousedown={onMouseDownNoteListSplitter}
        onkeydown={(e) => handleSplitterKeydown(e, 'notelist')}
        role="separator"
        tabindex="0"
        aria-label="Resize note list"
        aria-orientation="vertical"
        aria-valuemin={240}
        aria-valuemax={480}
        aria-valuenow={appState.noteListWidth}
      ></div>
    {/if}

    <!-- Column 3: Main Editor Area (Tabs, Toolbar, Editor, Status Bar) -->
    <section class="editor-panel">
      <!-- Tab Bar (Horizontal mouse-wheel scrolling, conditional chevrons, pinned + button) -->
      <TabBar />

      <!-- Formatting Toolbar -->
      <Toolbar
        onCommand={(cmd, arg) => editorComponent?.executeCommand(cmd, arg)}
        onImageUpload={() => editorComponent?.triggerImageUpload()}
        onExport={openExportModal}
      />

      <!-- In-Note Find & Replace Bar (Ctrl+H) -->
      <FindReplace
        bind:this={findReplaceComponent}
        onFind={(q, f, p) => editorComponent?.findText(q, f, p)}
        onReplace={(s, r) => editorComponent?.replaceText(s, r)}
        onReplaceAll={(s, r) => editorComponent?.replaceAllText(s, r)}
        onClose={() => editorComponent?.focusEditor?.()}
      />

      <!-- TipTap Markdown Editor with dedicated Title -->
      <Editor bind:this={editorComponent} />

      <!-- Status Bar -->
      <StatusBar />
    </section>
  </main>
  {/if}
</div>

<!-- Global Notifications -->
<ToastHost
  toasts={appState.toasts}
  onDismiss={(id) => appState.dismissToast(id)}
  onAction={(id) => appState.triggerToastAction(id)}
  onPause={(id) => appState.pauseToast(id)}
  onResume={(id) => appState.resumeToast(id)}
/>

<!-- Modals -->
<SettingsModal />
<PasswordModal />
<ExportModal open={appState.exportModalOpen} onClose={() => appState.setExportModalOpen(false)} />
<ConfirmModal />
