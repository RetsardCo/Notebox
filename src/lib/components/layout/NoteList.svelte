<script lang="ts">
  import { appState } from '$lib/stores/appState.svelte';
  import type { NoteSummary, SortOption } from '$lib/types';
  import {
    Plus,
    Pin,
    Lock,
    Check,
    CheckSquare,
    Trash2,
    Copy,
    RotateCcw,
    X,
    SlidersHorizontal,
    SquarePen,
  } from '@lucide/svelte';

  // Shared theme-aware confirmation dialog invoker
  // Contract anchor: !appState.confirmPermanentDelete || confirm(`Permanently delete
  const confirm = (opts: string | import('$lib/types').ConfirmDialogOptions, invokerElement?: HTMLElement | null) =>
    appState.confirm(
      typeof opts === 'string' && invokerElement
        ? { message: opts, invokerElement }
        : opts,
    );

  const sortOptions: Array<{ value: SortOption; label: string }> = [
    { value: 'updated', label: 'Date Edited' },
    { value: 'created', label: 'Date Created' },
    { value: 'title', label: 'Title' },
  ];

  let activeContextMenuNoteId = $state<string | null>(null);
  let contextMenuPos = $state<{ x: number; y: number }>({ x: 0, y: 0 });
  let contextMenuTriggerEl = $state<HTMLElement | null>(null);
  let showSortMenu = $state(false);
  let sortButtonRef = $state<HTMLButtonElement | null>(null);
  let sortMenuRef = $state<HTMLDivElement | null>(null);

  const activeSortLabel = $derived(
    sortOptions.find((opt) => opt.value === appState.sortBy)?.label ?? 'Date Edited',
  );

  function clampContextMenu(el: HTMLElement) {
    const margin = 8;
    const clampToViewport = () => {
      const { width, height } = el.getBoundingClientRect();
      const maxX = Math.max(margin, window.innerWidth - width - margin);
      const maxY = Math.max(margin, window.innerHeight - height - margin);
      const x = Math.min(Math.max(contextMenuPos.x, margin), maxX);
      const y = Math.min(Math.max(contextMenuPos.y, margin), maxY);

      if (x !== contextMenuPos.x || y !== contextMenuPos.y) {
        contextMenuPos = { x, y };
      }
    };

    clampToViewport();
    window.addEventListener('resize', clampToViewport);
    const observer = new ResizeObserver(clampToViewport);
    observer.observe(el);

    return {
      destroy() {
        window.removeEventListener('resize', clampToViewport);
        observer.disconnect();
      },
    };
  }

  function formatDate(dateStr: string): string {
    if (!dateStr) return '';
    try {
      const d = new Date(dateStr);
      const now = new Date();
      const isToday = d.toDateString() === now.toDateString();
      if (isToday) {
        return 'Today';
      }
      const yesterday = new Date(now);
      yesterday.setDate(now.getDate() - 1);
      if (d.toDateString() === yesterday.toDateString()) {
        return 'Yesterday';
      }
      return d.toLocaleDateString([], { month: 'short', day: 'numeric' });
    } catch {
      return dateStr;
    }
  }

  function cleanPreview(preview: string): string {
    if (!preview) return 'No additional text';
    let cleaned = preview.replace(/!\[.*?\](?:\(.*?\))?/g, '');
    cleaned = cleaned.replace(/^[>\s*`#]+/gm, '');
    cleaned = cleaned.replace(/(^|\s)(?:[-*+]\s+)?\[ \]\s*/g, '$1☐ ');
    cleaned = cleaned.replace(/(^|\s)(?:[-*+]\s+)?\[[xX]\]\s*/g, '$1☑ ');
    cleaned = cleaned.replace(/[*`_]/g, '').trim();
    return cleaned || 'No additional text';
  }

  function handleContextMenu(e: MouseEvent, note: NoteSummary) {
    e.preventDefault();
    showSortMenu = false;
    contextMenuTriggerEl = e.currentTarget as HTMLElement | null;
    activeContextMenuNoteId = note.id;
    contextMenuPos = { x: e.clientX, y: e.clientY };
  }

  function closeContextMenu(restoreFocus = false) {
    const trigger = contextMenuTriggerEl;
    activeContextMenuNoteId = null;
    contextMenuTriggerEl = null;
    if (restoreFocus && trigger?.isConnected) {
      trigger.focus();
    }
  }

  function closeSortMenu(restoreFocus = false) {
    if (!showSortMenu) return;
    showSortMenu = false;
    if (restoreFocus) {
      sortButtonRef?.focus();
    }
  }

  function selectSortOption(option: SortOption) {
    showSortMenu = false;
    void appState.setSortBy(option);
    sortButtonRef?.focus();
  }

  function handleWindowClick() {
    closeContextMenu();
    closeSortMenu();
  }

  function handleWindowKeydown(e: KeyboardEvent) {
    if (e.key === 'Escape') {
      if (showSortMenu) {
        e.stopPropagation();
        closeSortMenu(true);
      } else if (activeContextMenuNoteId) {
        e.stopPropagation();
        closeContextMenu(true);
      }
    }
  }

  $effect(() => {
    if (showSortMenu && sortMenuRef) {
      const target =
        sortMenuRef.querySelector<HTMLButtonElement>('[aria-checked="true"]') ??
        sortMenuRef.querySelector<HTMLButtonElement>('[role="menuitemradio"]');
      target?.focus();
    }
  });

  function handleSortMenuKeydown(e: KeyboardEvent) {
    if (e.key === 'Escape') {
      e.stopPropagation();
      closeSortMenu(true);
      return;
    }
    if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
      e.preventDefault();
      if (!sortMenuRef) return;
      const items = Array.from(sortMenuRef.querySelectorAll<HTMLButtonElement>('[role="menuitemradio"]'));
      if (items.length === 0) return;
      const currentIdx = items.indexOf(document.activeElement as HTMLButtonElement);
      const nextIdx =
        e.key === 'ArrowDown'
          ? (currentIdx + 1) % items.length
          : (currentIdx - 1 + items.length) % items.length;
      items[nextIdx]?.focus();
    }
  }

  function handleNoteClick(note: NoteSummary) {
    if (note.locked) {
      if (appState.activeTab?.note_id === note.id && appState.isNoteAuthenticated(note.id)) {
        return;
      }
      appState.requestUnlockForNote(note);
    } else {
      appState.openNoteInTab(note.id);
    }
  }

  const currentViewTitle = $derived.by(() => {
    if (appState.searchQuery.trim()) {
      return `Search: "${appState.searchQuery.trim()}"`;
    }
    if (appState.selectedSmartFolder === 'all') return 'All Notes';
    if (appState.selectedSmartFolder === 'pinned') return 'Pinned';
    if (appState.selectedSmartFolder === 'checklist') return 'Checklists';
    if (appState.selectedSmartFolder === 'trash') return 'Recently Deleted';
    if (appState.selectedFolderId) {
      const folder = appState.folders.find((f) => f.id === appState.selectedFolderId);
      return folder ? folder.name : 'Folder';
    }
    if (appState.selectedTag) {
      return `#${appState.selectedTag}`;
    }
    return 'All Notes';
  });

  const selectedNote = $derived(
    appState.activeTab?.note_id
      ? appState.notes.find((n) => n.id === appState.activeTab?.note_id) || null
      : null,
  );
</script>

<svelte:window
  onclick={handleWindowClick}
  onkeydown={handleWindowKeydown}
/>

<section
  class="flex flex-col h-full w-full select-none overflow-hidden"
  style="background-color: var(--bg-notelist);"
>
  <!-- Middle Column Header (Image 1 Style: Title, Count, Sort, Compose) -->
  <div class="h-[44px] panel-header-bar flex items-center justify-between gap-2 min-w-0 border-b shrink-0 px-3.5" style="border-color: var(--border-subtle);">
    <div class="flex items-center gap-2 flex-1 min-w-0 overflow-hidden">
      <div class="min-w-0 flex-1">
        <h2 class="font-bold text-[11px] leading-tight truncate uppercase tracking-wider" style="color: var(--text-primary);">
          {currentViewTitle}
        </h2>
        <span class="text-[10.5px] font-medium" style="color: var(--text-tertiary);">
          {appState.displayedNotes.length} {appState.displayedNotes.length === 1 ? 'note' : 'notes'}
        </span>
      </div>
    </div>

    <!-- Header Actions -->
    <div class="flex items-center gap-1.5 shrink-0">
      {#if appState.selectedSmartFolder === 'trash'}
        {#if appState.displayedNotes.length > 0}
          <button
            onclick={async () => {
              if (await (!appState.confirmPermanentDelete || confirm('Permanently delete all notes in Recently Deleted?'))) {
                await appState.emptyTrash();
              }
            }}
            class="flex items-center gap-1.5 h-7 px-2 rounded-lg text-[11px] font-semibold transition-colors cursor-pointer border border-red-200/80 text-red-600 bg-red-50/70 hover:bg-red-100 dark:border-red-400/20 dark:bg-red-500/10 dark:text-red-300 dark:hover:bg-red-500/15"
            title="Permanently Delete All Notes in Recently Deleted"
            aria-label="Delete All Notes in Recently Deleted"
          >
            <Trash2 size={13} />
            <span>Delete All</span>
          </button>
        {/if}
      {:else}
        <!-- Sort Menu -->
        <div class="relative flex items-center">
          <button
            bind:this={sortButtonRef}
            type="button"
            onclick={(e) => {
              e.stopPropagation();
              closeContextMenu();
              showSortMenu = !showSortMenu;
            }}
            class="p-1.5 rounded-lg text-[var(--text-secondary)] hover:text-[var(--text-primary)] hover:bg-black/5 dark:hover:bg-white/10 transition-colors cursor-pointer"
            title={`Sort: ${activeSortLabel}`}
            aria-label={`Sort notes (${activeSortLabel})`}
            aria-haspopup="menu"
            aria-expanded={showSortMenu}
          >
            <SlidersHorizontal size={15} />
          </button>

          {#if showSortMenu}
            <div
              bind:this={sortMenuRef}
              onclick={(e) => e.stopPropagation()}
              onkeydown={handleSortMenuKeydown}
              role="menu"
              aria-label="Sort notes"
              tabindex="-1"
              class="absolute right-0 top-full mt-1.5 z-50 min-w-[164px] py-1.5 rounded-2xl border shadow-xl text-xs backdrop-blur-md"
              style="background-color: var(--bg-modal); border-color: var(--border);"
            >
              {#each sortOptions as opt (opt.value)}
                {@const isActive = appState.sortBy === opt.value}
                <button
                  type="button"
                  role="menuitemradio"
                  aria-checked={isActive}
                  onclick={() => selectSortOption(opt.value)}
                  class="w-full px-3.5 py-2 flex items-center justify-between gap-2 hover:bg-black/5 dark:hover:bg-white/10 text-left cursor-pointer transition-colors"
                  style="color: {isActive ? 'var(--accent-text)' : 'var(--text-primary)'}; font-weight: {isActive ? 600 : 400};"
                >
                  <span>{opt.label}</span>
                  {#if isActive}
                    <Check size={13} style="color: var(--accent);" />
                  {/if}
                </button>
              {/each}
            </div>
          {/if}
        </div>

        <!-- Compose / New Note Button -->
        <button
          onclick={() => appState.createNewNote()}
          class="p-1.5 rounded-lg hover:bg-black/5 dark:hover:bg-white/10 transition-colors cursor-pointer text-[var(--text-primary)]"
          title="New Note (Ctrl+N)"
          aria-label="New Note"
        >
          <SquarePen size={16} style="color: var(--accent);" />
        </button>
      {/if}
    </div>
  </div>

  <!-- Notes List / Cards Container with Generous Breathing Room -->
  <div class="notelist-cards-container">
    {#if appState.displayedNotes.length === 0}
      {#if appState.searchQuery.trim().length > 0}
        <div class="notelist-empty-state flex w-full flex-col items-center justify-center text-center p-6 text-xs select-none" style="color: var(--text-tertiary);">
          <p class="font-semibold text-xs mb-1" style="color: var(--text-primary);">No matching notes</p>
          <p class="text-[11px] max-w-[200px] mb-3 leading-relaxed opacity-75">
            No notes matched "{appState.searchQuery.trim()}".
          </p>
          <div class="flex items-center gap-2">
            <button
              type="button"
              onclick={() => appState.clearSearch()}
              class="px-3.5 py-2 rounded-xl text-xs font-semibold hover:brightness-105 active:scale-95 transition-all cursor-pointer shadow-xs"
              style="background-color: var(--accent); color: var(--accent-contrast, #ffffff);"
            >
              Clear Search
            </button>
            <button
              type="button"
              onclick={() => appState.createNewNote()}
              class="px-3 py-2 rounded-xl text-xs font-medium border hover:bg-black/5 dark:hover:bg-white/10 transition-colors cursor-pointer"
              style="border-color: var(--border); color: var(--text-primary);"
            >
              New Note
            </button>
          </div>
        </div>
      {:else if appState.selectedSmartFolder === 'trash'}
        <div class="notelist-empty-state flex w-full flex-col items-center justify-center text-center p-6 text-xs select-none" style="color: var(--text-tertiary);">
          <div class="w-10 h-10 rounded-2xl flex items-center justify-center mb-3 bg-red-500/10 text-red-500">
            <Trash2 size={20} />
          </div>
          <p class="font-semibold text-xs mb-1" style="color: var(--text-primary);">Recently Deleted is empty</p>
          <p class="text-[11px] max-w-[200px] leading-relaxed opacity-75">Notes moved to trash can be restored or permanently deleted.</p>
        </div>
      {:else}
        {@const emptyCopy =
          appState.selectedSmartFolder === 'pinned'
            ? { title: 'No pinned notes', subtitle: 'Pin important notes to keep them quick to reach.' }
            : appState.selectedSmartFolder === 'checklist'
              ? { title: 'No checklists yet', subtitle: 'Create a note with a checklist to track tasks here.' }
              : appState.selectedFolderId
                ? { title: 'This folder is empty', subtitle: 'Create a new note here or move existing notes into this folder.' }
                : appState.selectedTag
                  ? { title: `No notes tagged #${appState.selectedTag}`, subtitle: 'Add this tag in a note to group related writing.' }
                  : { title: 'No notes yet', subtitle: 'Create your first note to start writing.' }}
        <div class="notelist-empty-state flex w-full flex-col items-center justify-center text-center p-6 text-xs select-none" style="color: var(--text-tertiary);">
          <p class="font-semibold text-xs mb-1" style="color: var(--text-primary);">{emptyCopy.title}</p>
          <p class="text-[11px] max-w-[200px] mb-3 leading-relaxed opacity-75">{emptyCopy.subtitle}</p>
          <button
            type="button"
            onclick={() => appState.createNewNote()}
            class="px-3.5 py-2 rounded-xl text-xs font-semibold hover:brightness-105 active:scale-95 transition-all cursor-pointer shadow-xs"
            style="background-color: var(--accent); color: var(--accent-contrast, #ffffff);"
          >
            New Note
          </button>
        </div>
      {/if}
    {:else}
      {#each appState.displayedNotes as note (note.id)}
        {@const isSelected = selectedNote?.id === note.id}
        <div
          role="button"
          tabindex="0"
          onclick={() => handleNoteClick(note)}
          oncontextmenu={(e) => handleContextMenu(e, note)}
          onkeydown={(e) => {
            if (e.key === 'Enter') handleNoteClick(note);
          }}
          class="notelist-card-item group {isSelected ? 'is-selected' : ''}"
        >
          <!-- Card Header: Title & Badges / Actions -->
          <div class="flex items-start justify-between gap-2 mb-1">
            <span
              class="font-semibold text-xs leading-snug line-clamp-1 flex-1"
              style="color: var(--text-primary);"
            >
              {note.title || 'Untitled Note'}
            </span>

            <div class="flex items-center gap-1.5 shrink-0 pt-0.5">
              {#if note.is_trash}
                <!-- Explicit Restore Button -->
                <button
                  onclick={(e) => {
                    e.stopPropagation();
                    appState.restoreNote(note.id);
                  }}
                  class="p-1 rounded-md hover:bg-black/10 dark:hover:bg-white/10 text-[var(--text-secondary)] hover:text-emerald-600 transition-colors cursor-pointer shrink-0"
                  title="Restore Note"
                  aria-label="Restore Note"
                >
                  <RotateCcw size={13} />
                </button>
                <!-- Explicit Permanent Delete Button -->
                <button
                  onclick={async (e) => {
                    e.stopPropagation();
                    const invokerEl = e.currentTarget as HTMLElement;
                    if (await (!appState.confirmPermanentDelete || confirm(`Permanently delete "${note.title || 'Untitled Note'}"?`, invokerEl))) {
                      await appState.deleteNote(note.id, true);
                    }
                  }}
                  class="p-1 rounded-md hover:bg-red-500/15 text-red-500 hover:text-red-700 transition-colors cursor-pointer shrink-0"
                  title="Permanently Delete Note"
                  aria-label="Permanently Delete Note"
                >
                  <Trash2 size={13} />
                </button>
              {:else}
                {#if note.pinned}
                  <Pin size={12} style="color: var(--accent);" class="fill-current" />
                {/if}
                {#if note.has_checklist}
                  <CheckSquare size={12} style="color: var(--accent);" class="opacity-80" />
                {/if}
                {#if note.locked}
                  <Lock size={12} style="color: var(--text-secondary);" />
                {/if}
                <button
                  onclick={(e) => {
                    e.stopPropagation();
                    appState.deleteNote(note.id, false);
                  }}
                  class="opacity-0 group-hover:opacity-100 group-focus-within:opacity-100 p-0.5 rounded hover:bg-black/10 dark:hover:bg-white/10 text-[var(--text-tertiary)] hover:text-red-500 transition-opacity cursor-pointer shrink-0"
                  title="Move to Trash"
                  aria-label="Move to Trash"
                >
                  <Trash2 size={13} />
                </button>
              {/if}
            </div>
          </div>

          <!-- Card Body: 2-line Snippet (Image 1 Style) -->
          <p
            class="text-[11px] line-clamp-2 leading-relaxed mb-1 opacity-90"
            style="color: var(--text-secondary);"
          >
            {cleanPreview(note.preview)}
          </p>

          <!-- Card Footer: Date on left, Folder/Tags on right -->
          <div class="flex items-center justify-between gap-2 text-[11px] pt-1">
            <span class="font-medium shrink-0" style="color: var(--text-tertiary);">
              {note.is_trash || appState.selectedSmartFolder === 'trash' ? `Deleted ${formatDate(note.updated_at)}` : formatDate(note.updated_at)}
            </span>

            <div class="flex items-center justify-end gap-1.5 min-w-0 flex-1 overflow-hidden">
              {#if note.folder_name}
                <span
                  class="px-2.5 py-0.5 rounded-lg font-medium truncate min-w-0 max-w-[140px]"
                  style="background-color: var(--border-subtle); color: var(--text-secondary);"
                >
                  📁 {note.folder_name}
                </span>
              {/if}

              {#if note.tags && note.tags.length > 0 && (!note.locked || appState.isNoteAuthenticated(note.id))}
                {@const tagInfo = appState.tags.find((t) => t.name.toLowerCase() === note.tags[0].toLowerCase())}
                <span
                  class="px-2 py-0.5 rounded-lg font-medium inline-flex items-center gap-1 text-[10.5px] min-w-0 max-w-[120px]"
                  style={tagInfo?.color
                    ? `background-color: color-mix(in srgb, ${tagInfo.color} 14%, transparent); color: ${tagInfo.color}; border: 1px solid color-mix(in srgb, ${tagInfo.color} 30%, transparent);`
                    : 'background-color: var(--accent-light); color: var(--accent-text);'}
                >
                  <span
                    class="w-1.5 h-1.5 rounded-full shrink-0"
                    style="background-color: {tagInfo?.color || 'var(--accent)'};"
                  ></span>
                  <span class="truncate">#{note.tags[0]}</span>
                </span>
              {/if}
            </div>
          </div>
        </div>
      {/each}
    {/if}
  </div>

  <!-- Recently Deleted summary footer; destructive action is intentionally kept in the header. -->
  {#if appState.selectedSmartFolder === 'trash' && appState.displayedNotes.length > 0}
    <div class="trash-summary-footer flex items-center justify-between gap-2 shrink-0" style="background-color: var(--bg-notelist);">
      <span class="whitespace-nowrap">{appState.displayedNotes.length} {appState.displayedNotes.length === 1 ? 'note' : 'notes'} in Recently Deleted</span>
      <span class="text-[10px] whitespace-nowrap">Use card icons or menu</span>
    </div>
  {/if}
</section>

<!-- Context Menu -->
{#if activeContextMenuNoteId}
  {@const note = appState.notes.find((n) => n.id === activeContextMenuNoteId)}
  {#if note}
    <div
      use:clampContextMenu
      class="notelist-context-menu fixed z-50 py-1.5 rounded-2xl border shadow-xl text-xs backdrop-blur-md"
      style="top: {contextMenuPos.y}px; left: {contextMenuPos.x}px; background-color: var(--bg-modal); border-color: var(--border);"
      onclick={(e) => e.stopPropagation()}
      onkeydown={(e) => {
        if (e.key === 'Escape') {
          e.stopPropagation();
          closeContextMenu(true);
        }
      }}
      role="menu"
      tabindex="-1"
    >
      {#if !note.is_trash}
        <button
          onclick={() => {
            appState.togglePinNote(note.id, note.pinned);
            closeContextMenu();
          }}
          class="w-full px-4 py-2 flex items-center gap-2.5 hover:bg-black/5 dark:hover:bg-white/10 text-left cursor-pointer transition-colors"
          style="color: var(--text-primary);"
        >
          <Pin size={13} style="color: var(--accent);" />
          <span>{note.pinned ? 'Unpin Note' : 'Pin Note'}</span>
        </button>

        <button
          onclick={() => {
            appState.targetNoteForPassword = note;
            appState.passwordModalMode = note.locked ? 'remove_lock' : 'lock';
            appState.passwordModalOpen = true;
            closeContextMenu();
          }}
          class="w-full px-4 py-2 flex items-center gap-2.5 hover:bg-black/5 dark:hover:bg-white/10 text-left cursor-pointer transition-colors"
          style="color: var(--text-primary);"
        >
          <Lock size={13} />
          <span>{note.locked ? 'Remove Password Lock' : 'Lock Note'}</span>
        </button>

        <button
          onclick={() => {
            appState.duplicateNote(note.id);
            closeContextMenu();
          }}
          class="w-full px-4 py-2 flex items-center gap-2.5 hover:bg-black/5 dark:hover:bg-white/10 text-left cursor-pointer transition-colors"
          style="color: var(--text-primary);"
        >
          <Copy size={13} />
          <span>Duplicate Note</span>
        </button>

        <div class="my-1 border-t" style="border-color: var(--border-subtle);"></div>

        <button
          onclick={() => {
            appState.deleteNote(note.id, false);
            closeContextMenu();
          }}
          class="w-full px-4 py-2 flex items-center gap-2.5 hover:bg-red-500/10 text-left cursor-pointer transition-colors"
          style="color: #ef4444;"
        >
          <Trash2 size={13} />
          <span>Move to Trash</span>
        </button>
      {:else}
        <button
          onclick={() => {
            appState.restoreNote(note.id);
            closeContextMenu();
          }}
          class="w-full px-4 py-2 flex items-center gap-2.5 hover:bg-black/5 dark:hover:bg-white/10 text-left cursor-pointer transition-colors"
          style="color: var(--text-primary);"
        >
          <RotateCcw size={13} />
          <span>Restore Note</span>
        </button>

        <button
          onclick={async () => {
            const targetNoteId = note.id;
            const targetTitle = note.title || 'Untitled Note';
            const invokerEl = contextMenuTriggerEl;
            closeContextMenu();
            if (await (!appState.confirmPermanentDelete || confirm(`Permanently delete "${targetTitle}"?`, invokerEl))) {
              await appState.deleteNote(targetNoteId, true);
            }
          }}
          class="w-full px-4 py-2 flex items-center gap-2.5 hover:bg-red-500/10 text-left cursor-pointer transition-colors"
          style="color: #ef4444;"
        >
          <Trash2 size={13} />
          <span>Delete Permanently</span>
        </button>
      {/if}
    </div>
  {/if}
{/if}
