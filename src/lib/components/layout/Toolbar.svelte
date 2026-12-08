<script lang="ts">
  import { onMount } from 'svelte';
  import { appState } from '$lib/stores/appState.svelte';
  import {
    Bold,
    Italic,
    Underline as UnderlineIcon,
    Strikethrough,
    Highlighter,
    List,
    ListOrdered,
    CheckSquare,
    Table as TableIcon,
    Image as ImageIcon,
    Quote,
    Code,
    Minus,
    Search,
    Share2,
    Pin,
    Lock,
    ChevronLeft,
    ChevronRight,
  } from '@lucide/svelte';

  interface Props {
    onCommand?: (cmd: string, arg?: any) => void;
    onImageUpload?: () => void;
    onExport?: () => void;
  }

  let {
    onCommand = () => {},
    onImageUpload = () => {},
    onExport = () => {},
  }: Props = $props();

  let leftScrollEl = $state<HTMLDivElement | null>(null);
  let hasOverflow = $state(false);
  let canScrollLeft = $state(false);
  let canScrollRight = $state(false);

  function checkOverflow() {
    if (!leftScrollEl) return;
    const { scrollLeft, scrollWidth, clientWidth } = leftScrollEl;
    hasOverflow = scrollWidth > clientWidth + 2;
    canScrollLeft = scrollLeft > 2;
    canScrollRight = scrollLeft + clientWidth < scrollWidth - 2;
  }

  function handleToolbarWheel(e: WheelEvent) {
    if (!leftScrollEl) return;
    const delta = e.deltaX !== 0 ? e.deltaX : e.deltaY;
    if (delta !== 0 && leftScrollEl.scrollWidth > leftScrollEl.clientWidth + 2) {
      e.preventDefault();
      leftScrollEl.scrollLeft += delta;
      checkOverflow();
    }
  }

  function scrollTools(direction: 'left' | 'right') {
    if (!leftScrollEl) return;
    const offset = direction === 'left' ? -160 : 160;
    leftScrollEl.scrollBy({ left: offset, behavior: 'smooth' });
    setTimeout(checkOverflow, 250);
  }

  function handleToolbarFocusIn(e: FocusEvent) {
    const target = e.target as HTMLElement | null;
    if (target && leftScrollEl?.contains(target)) {
      target.scrollIntoView({ behavior: 'instant', block: 'nearest', inline: 'nearest' });
      checkOverflow();
    }
  }

  onMount(() => {
    checkOverflow();
    const ro = new ResizeObserver(() => checkOverflow());
    if (leftScrollEl) ro.observe(leftScrollEl);
    return () => ro.disconnect();
  });

  let activeNote = $derived(
    appState.activeTab?.note_id
      ? (appState.activeNoteRecord ?? appState.getNoteRecord(appState.activeTab.note_id))
      : null,
  );
</script>

<div
  class="h-[36px] px-3 flex items-center justify-between gap-1 border-b select-none shrink-0 {appState.activeTab ? '' : 'opacity-40 pointer-events-none'}"
  style="background-color: var(--bg-toolbar); border-color: var(--border-subtle);"
>
  <!-- Left Formatting Tools (Scrollable with explicit overflow affordance) -->
  <div class="flex-1 min-w-0 flex items-center gap-0.5">
    {#if hasOverflow && canScrollLeft}
      <button
        onclick={() => scrollTools('left')}
        class="w-6 h-7 flex items-center justify-center rounded-md transition-all shrink-0 cursor-pointer text-[var(--text-secondary)] hover:text-[var(--text-primary)] hover:bg-black/5 dark:hover:bg-white/10 active:scale-95"
        title="Scroll formatting tools left"
        aria-label="Scroll formatting tools left"
      >
        <ChevronLeft size={14} />
      </button>
    {/if}

    <div class="relative flex-1 min-w-0 flex items-center">
      {#if hasOverflow && canScrollLeft}
        <div
          aria-hidden="true"
          class="pointer-events-none absolute left-0 top-0 bottom-0 w-4 z-10"
          style="background: linear-gradient(to right, var(--bg-toolbar), transparent);"
        ></div>
      {/if}

      <div
        bind:this={leftScrollEl}
        onwheel={handleToolbarWheel}
        onscroll={checkOverflow}
        onfocusin={handleToolbarFocusIn}
        class="flex-1 min-w-0 flex items-center gap-1 overflow-x-auto no-scrollbar scroll-smooth"
      >
      <!-- Heading / Style Dropdown -->
      <select
        value={appState.activeFormatting.heading}
        onchange={(e) => onCommand('heading', (e.target as HTMLSelectElement).value)}
        class="h-7 text-[11px] font-semibold rounded-lg px-2 mr-1 max-w-[92px] @[540px]:max-w-none truncate outline-none cursor-pointer border shadow-xs transition-colors shrink-0"
        style="background-color: var(--bg-input); border-color: var(--border); color: var(--text-primary);"
        title="Text Style"
        aria-label="Text Style"
      >
      <option value="p">Paragraph</option>
      <option value="1">Heading 1</option>
      <option value="2">Heading 2</option>
      <option value="3">Heading 3</option>
    </select>

    <div class="w-px h-3.5 mx-1 opacity-40 shrink-0" style="background-color: var(--border);"></div>

    <!-- Text Styles: Bold, Italic, Underline, Strike, Highlight -->
    <button
      onclick={() => onCommand('bold')}
      class="w-7 h-7 flex items-center justify-center rounded-lg shrink-0 active:scale-95 transition-all cursor-pointer {appState.activeFormatting.bold ? 'font-semibold shadow-2xs ring-1 ring-[var(--accent)]/30' : 'hover:bg-black/5 dark:hover:bg-white/10'}"
      style={appState.activeFormatting.bold
        ? 'background-color: var(--accent-light); color: var(--accent);'
        : 'color: var(--text-secondary);'}
      title="Bold (Ctrl+B)"
      aria-label="Bold"
      aria-pressed={appState.activeFormatting.bold}
    >
      <Bold size={14} />
    </button>

    <button
      onclick={() => onCommand('italic')}
      class="w-7 h-7 flex items-center justify-center rounded-lg shrink-0 active:scale-95 transition-all cursor-pointer {appState.activeFormatting.italic ? 'font-semibold shadow-2xs ring-1 ring-[var(--accent)]/30' : 'hover:bg-black/5 dark:hover:bg-white/10'}"
      style={appState.activeFormatting.italic
        ? 'background-color: var(--accent-light); color: var(--accent);'
        : 'color: var(--text-secondary);'}
      title="Italic (Ctrl+I)"
      aria-label="Italic"
      aria-pressed={appState.activeFormatting.italic}
    >
      <Italic size={14} />
    </button>

    <button
      onclick={() => onCommand('underline')}
      class="w-7 h-7 flex items-center justify-center rounded-lg shrink-0 active:scale-95 transition-all cursor-pointer {appState.activeFormatting.underline ? 'font-semibold shadow-2xs ring-1 ring-[var(--accent)]/30' : 'hover:bg-black/5 dark:hover:bg-white/10'}"
      style={appState.activeFormatting.underline
        ? 'background-color: var(--accent-light); color: var(--accent);'
        : 'color: var(--text-secondary);'}
      title="Underline (Ctrl+U)"
      aria-label="Underline"
      aria-pressed={appState.activeFormatting.underline}
    >
      <UnderlineIcon size={14} />
    </button>

    <button
      onclick={() => onCommand('strike')}
      class="w-7 h-7 flex items-center justify-center rounded-lg shrink-0 active:scale-95 transition-all cursor-pointer {appState.activeFormatting.strike ? 'font-semibold shadow-2xs ring-1 ring-[var(--accent)]/30' : 'hover:bg-black/5 dark:hover:bg-white/10'}"
      style={appState.activeFormatting.strike
        ? 'background-color: var(--accent-light); color: var(--accent);'
        : 'color: var(--text-secondary);'}
      title="Strikethrough"
      aria-label="Strikethrough"
      aria-pressed={appState.activeFormatting.strike}
    >
      <Strikethrough size={14} />
    </button>

    <button
      onclick={() => onCommand('highlight')}
      class="w-7 h-7 flex items-center justify-center rounded-lg shrink-0 active:scale-95 transition-all cursor-pointer {appState.activeFormatting.highlight ? 'font-semibold shadow-2xs ring-1 ring-[var(--accent)]/30' : 'hover:bg-black/5 dark:hover:bg-white/10'}"
      style={appState.activeFormatting.highlight
        ? 'background-color: var(--accent-light); color: var(--accent);'
        : 'color: var(--text-secondary);'}
      title="Highlight"
      aria-label="Highlight"
      aria-pressed={appState.activeFormatting.highlight}
    >
      <Highlighter size={14} />
    </button>

    <div class="w-px h-3.5 mx-1 opacity-40 shrink-0" style="background-color: var(--border);"></div>

    <!-- Lists & Checklists -->
    <button
      onclick={() => onCommand('taskList')}
      class="w-7 h-7 flex items-center justify-center rounded-lg shrink-0 active:scale-95 transition-all cursor-pointer {appState.activeFormatting.taskList ? 'font-semibold shadow-2xs ring-1 ring-[var(--accent)]/30' : 'hover:bg-black/5 dark:hover:bg-white/10'}"
      style={appState.activeFormatting.taskList
        ? 'background-color: var(--accent-light); color: var(--accent);'
        : 'color: var(--text-secondary);'}
      title="Checklist"
      aria-label="Checklist"
      aria-pressed={appState.activeFormatting.taskList}
    >
      <CheckSquare size={14} />
    </button>

    <button
      onclick={() => onCommand('bulletList')}
      class="w-7 h-7 flex items-center justify-center rounded-lg shrink-0 active:scale-95 transition-all cursor-pointer {appState.activeFormatting.bulletList ? 'font-semibold shadow-2xs ring-1 ring-[var(--accent)]/30' : 'hover:bg-black/5 dark:hover:bg-white/10'}"
      style={appState.activeFormatting.bulletList
        ? 'background-color: var(--accent-light); color: var(--accent);'
        : 'color: var(--text-secondary);'}
      title="Bullet List"
      aria-label="Bullet List"
      aria-pressed={appState.activeFormatting.bulletList}
    >
      <List size={14} />
    </button>

    <button
      onclick={() => onCommand('orderedList')}
      class="w-7 h-7 flex items-center justify-center rounded-lg shrink-0 active:scale-95 transition-all cursor-pointer {appState.activeFormatting.orderedList ? 'font-semibold shadow-2xs ring-1 ring-[var(--accent)]/30' : 'hover:bg-black/5 dark:hover:bg-white/10'}"
      style={appState.activeFormatting.orderedList
        ? 'background-color: var(--accent-light); color: var(--accent);'
        : 'color: var(--text-secondary);'}
      title="Numbered List"
      aria-label="Numbered List"
      aria-pressed={appState.activeFormatting.orderedList}
    >
      <ListOrdered size={14} />
    </button>

    <div class="w-px h-3.5 mx-1 opacity-40 shrink-0" style="background-color: var(--border);"></div>

    <!-- Insert Blocks: Table, Image, Quote, Code, Horizontal Rule -->
    <button
      onclick={() => onCommand('insertTable')}
      class="w-7 h-7 flex items-center justify-center rounded-lg shrink-0 hover:bg-black/5 dark:hover:bg-white/10 active:scale-95 transition-all cursor-pointer text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
      title="Insert Table"
      aria-label="Insert Table"
    >
      <TableIcon size={14} />
    </button>

    <button
      onclick={onImageUpload}
      class="w-7 h-7 flex items-center justify-center rounded-lg shrink-0 hover:bg-black/5 dark:hover:bg-white/10 active:scale-95 transition-all cursor-pointer text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
      title="Insert Image"
      aria-label="Insert Image"
    >
      <ImageIcon size={14} />
    </button>

    <button
      onclick={() => onCommand('blockquote')}
      class="w-7 h-7 flex items-center justify-center rounded-lg shrink-0 active:scale-95 transition-all cursor-pointer {appState.activeFormatting.blockquote ? 'font-semibold shadow-2xs ring-1 ring-[var(--accent)]/30' : 'hover:bg-black/5 dark:hover:bg-white/10'}"
      style={appState.activeFormatting.blockquote
        ? 'background-color: var(--accent-light); color: var(--accent);'
        : 'color: var(--text-secondary);'}
      title="Blockquote"
      aria-label="Blockquote"
      aria-pressed={appState.activeFormatting.blockquote}
    >
      <Quote size={14} />
    </button>

    <button
      onclick={() => onCommand('codeBlock')}
      class="w-7 h-7 flex items-center justify-center rounded-lg shrink-0 active:scale-95 transition-all cursor-pointer {appState.activeFormatting.codeBlock ? 'font-semibold shadow-2xs ring-1 ring-[var(--accent)]/30' : 'hover:bg-black/5 dark:hover:bg-white/10'}"
      style={appState.activeFormatting.codeBlock
        ? 'background-color: var(--accent-light); color: var(--accent);'
        : 'color: var(--text-secondary);'}
      title="Code Block"
      aria-label="Code Block"
      aria-pressed={appState.activeFormatting.codeBlock}
    >
      <Code size={14} />
    </button>

    <button
      onclick={() => onCommand('horizontalRule')}
      class="w-7 h-7 flex items-center justify-center rounded-lg shrink-0 hover:bg-black/5 dark:hover:bg-white/10 active:scale-95 transition-all cursor-pointer text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
      title="Horizontal Divider"
      aria-label="Horizontal Divider"
    >
      <Minus size={14} />
    </button>
      </div>

      {#if hasOverflow && canScrollRight}
        <div
          aria-hidden="true"
          class="pointer-events-none absolute right-0 top-0 bottom-0 w-4 z-10"
          style="background: linear-gradient(to left, var(--bg-toolbar), transparent);"
        ></div>
      {/if}
    </div>

    {#if hasOverflow && canScrollRight}
      <button
        onclick={() => scrollTools('right')}
        class="w-6 h-7 flex items-center justify-center rounded-md transition-all shrink-0 cursor-pointer text-[var(--text-secondary)] hover:text-[var(--text-primary)] hover:bg-black/5 dark:hover:bg-white/10 active:scale-95"
        title="Scroll formatting tools right"
        aria-label="Scroll formatting tools right"
      >
        <ChevronRight size={14} />
      </button>
    {/if}
  </div>

  <!-- Right Utility Tools -->
  <div class="flex items-center gap-1 shrink-0 pl-1 border-l" style="border-color: var(--border-subtle);">
    <!-- Find & Replace -->
    <button
      onclick={() => (appState.findReplaceOpen = !appState.findReplaceOpen)}
      class="w-7 h-7 flex items-center justify-center rounded-lg hover:bg-black/5 dark:hover:bg-white/10 active:scale-95 transition-all cursor-pointer {appState.findReplaceOpen ? 'text-[var(--accent)] font-medium' : 'text-[var(--text-secondary)] hover:text-[var(--text-primary)]'}"
      title="Find & Replace (Ctrl+H)"
      aria-label="Find and Replace"
      aria-pressed={appState.findReplaceOpen}
    >
      <Search size={14} />
    </button>

    <!-- Pin note -->
    {#if activeNote}
      <button
        onclick={() => appState.togglePinNote(activeNote.id, activeNote.pinned)}
        class="w-7 h-7 flex items-center justify-center rounded-lg hover:bg-black/5 dark:hover:bg-white/10 active:scale-95 transition-all cursor-pointer {activeNote.pinned ? 'text-[var(--accent)]' : 'text-[var(--text-tertiary)] hover:text-[var(--text-primary)]'}"
        title={activeNote.pinned ? 'Unpin Note' : 'Pin Note'}
        aria-label={activeNote.pinned ? 'Unpin Note' : 'Pin Note'}
        aria-pressed={activeNote.pinned}
      >
        <Pin size={14} class={activeNote.pinned ? 'fill-current' : ''} />
      </button>

      <!-- Lock note -->
      <button
        onclick={() => {
          appState.targetNoteForPassword = 'preview' in activeNote ? activeNote : { ...activeNote, preview: '' };
          appState.passwordModalMode = activeNote.locked ? 'remove_lock' : 'lock';
          appState.passwordModalOpen = true;
        }}
        class="w-7 h-7 flex items-center justify-center rounded-lg hover:bg-black/5 dark:hover:bg-white/10 active:scale-95 transition-all cursor-pointer {activeNote.locked ? 'text-[var(--accent)]' : 'text-[var(--text-tertiary)] hover:text-[var(--text-primary)]'}"
        title={activeNote.locked ? 'Remove Password Lock' : 'Lock Note'}
        aria-label={activeNote.locked ? 'Remove Password Lock' : 'Lock Note'}
        aria-pressed={activeNote.locked}
      >
        <Lock size={14} />
      </button>
    {/if}

    <!-- Export Note -->
    <button
      onclick={onExport}
      class="w-7 h-7 flex items-center justify-center rounded-lg hover:bg-black/5 dark:hover:bg-white/10 active:scale-95 transition-all cursor-pointer text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
      title="Share & Export Note"
      aria-label="Share and Export Note"
    >
      <Share2 size={14} />
    </button>
  </div>
</div>
