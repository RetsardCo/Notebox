<script lang="ts">
  import { onMount, onDestroy, untrack } from 'svelte';
  import { appState } from '$lib/stores/appState.svelte';
  import { imageService, isTauri } from '$lib/services/ipc';
  import { markdownToHtml, htmlToMarkdown } from '$lib/utils/markdown';
  import { Editor, Extension, wrappingInputRule } from '@tiptap/core';
  import { EditorState, Plugin, PluginKey } from '@tiptap/pm/state';
  import { Decoration, DecorationSet } from '@tiptap/pm/view';
  import { StarterKit } from '@tiptap/starter-kit';
  import { Table, TableRow, TableCell, TableHeader } from '@tiptap/extension-table';
  import { TaskList } from '@tiptap/extension-task-list';
  import { TaskItem } from '@tiptap/extension-task-item';
  import { Image } from '@tiptap/extension-image';
  import { Highlight } from '@tiptap/extension-highlight';
  import { Placeholder } from '@tiptap/extension-placeholder';
  import { Underline } from '@tiptap/extension-underline';
  import { FileText } from '@lucide/svelte';
  import { handleZoomWheel, createWheelAccumulator } from '$lib/utils/zoom';
  import {
    inspectEditorPointerHit,
    shouldPreventEditorMouseDown,
    isScrollbarPointerEvent,
  } from '$lib/utils/editorSelection';

  const CustomImage = Image.extend({
    addAttributes() {
      return {
        ...this.parent?.(),
        'data-src': {
          default: null,
          parseHTML: (element) => element.getAttribute('data-src'),
          renderHTML: (attributes) => {
            if (!attributes['data-src']) return {};
            return { 'data-src': attributes['data-src'] };
          },
        },
      };
    },
  });

  const CustomTaskItem = TaskItem.extend({
    addInputRules() {
      return [
        ...this.parent?.() || [],
        wrappingInputRule({
          find: /^\s*(?:[-*+]\s+)?\[([ xX]?)\]\s$/,
          type: this.type,
          getAttributes: (match) => ({
            checked: match[1]?.toLowerCase() === 'x',
          }),
        }),
      ];
    },
  });

  let editorElement = $state<HTMLDivElement | null>(null);
  let outerContainer = $state<HTMLDivElement | null>(null);
  let editor: Editor | null = null;
  let fileInput = $state<HTMLInputElement | null>(null);
  let lastLoadedTabId: string | null = null;
  let lastLoadedContent = '';
  let isInternalUpdate = false;
  let isRestoringViewport = false;
  let loadGeneration = 0;
  let isHydratingTab = $state(false);
  let viewportSaveTimer: ReturnType<typeof setTimeout> | null = null;
  let currentFindQuery = '';
  let currentFindIndex = -1;

  const findPluginKey = new PluginKey<{ query: string; activeIndex: number }>('noteboxFindHighlight');

  function findDocMatches(doc: any, query: string): Array<{ from: number; to: number }> {
    if (!doc || !query) return [];
    const matches: Array<{ from: number; to: number }> = [];
    const lowerQuery = query.toLowerCase();
    doc.descendants((node: any, pos: number) => {
      if (node.isText && node.text) {
        const lowerText = node.text.toLowerCase();
        let index = 0;
        while ((index = lowerText.indexOf(lowerQuery, index)) !== -1) {
          matches.push({
            from: pos + index,
            to: pos + index + query.length,
          });
          index += query.length;
        }
      }
    });
    return matches;
  }

  function buildFindDecorations(doc: any, query: string, activeIndex: number): DecorationSet {
    if (!query) return DecorationSet.empty;
    const matches = findDocMatches(doc, query);
    if (matches.length === 0) return DecorationSet.empty;
    const decos = matches.map((m, i) =>
      Decoration.inline(m.from, m.to, {
        class: i === activeIndex ? 'editor-find-highlight editor-find-highlight-active' : 'editor-find-highlight',
      }),
    );
    return DecorationSet.create(doc, decos);
  }

  const FindHighlightExtension = Extension.create({
    name: 'findHighlight',
    addProseMirrorPlugins() {
      return [
        new Plugin({
          key: findPluginKey,
          state: {
            init() {
              return { query: '', activeIndex: -1, decos: DecorationSet.empty };
            },
            apply(tr, prev) {
              const meta = tr.getMeta(findPluginKey);
              if (meta) {
                return {
                  query: meta.query,
                  activeIndex: meta.activeIndex,
                  decos: buildFindDecorations(tr.doc, meta.query, meta.activeIndex),
                };
              }
              if (tr.docChanged && prev.query) {
                return {
                  query: prev.query,
                  activeIndex: prev.activeIndex,
                  decos: buildFindDecorations(tr.doc, prev.query, prev.activeIndex),
                };
              }
              return prev;
            },
          },
          props: {
            decorations(state) {
              return this.getState(state)?.decos ?? DecorationSet.empty;
            },
          },
        }),
      ];
    },
  });

  export function executeCommand(command: string, arg?: any) {
    if (!editor || appState.isTabLockedAndUnauthenticated(appState.activeTab)) return;

    switch (command) {
      case 'bold':
        editor.chain().focus().toggleBold().run();
        break;
      case 'italic':
        editor.chain().focus().toggleItalic().run();
        break;
      case 'strike':
        editor.chain().focus().toggleStrike().run();
        break;
      case 'underline':
        editor.chain().focus().toggleUnderline().run();
        break;
      case 'highlight':
        editor.chain().focus().toggleHighlight().run();
        break;
      case 'heading': {
        const level = parseInt(arg, 10);
        if (level === 1 || level === 2 || level === 3) {
          editor.chain().focus().toggleHeading({ level: level as 1 | 2 | 3 }).run();
        } else {
          editor.chain().focus().setParagraph().run();
        }
        break;
      }
      case 'bulletList':
        editor.chain().focus().toggleBulletList().run();
        break;
      case 'orderedList':
        editor.chain().focus().toggleOrderedList().run();
        break;
      case 'taskList':
        editor.chain().focus().toggleTaskList().run();
        break;
      case 'blockquote':
        editor.chain().focus().toggleBlockquote().run();
        break;
      case 'codeBlock':
        editor.chain().focus().toggleCodeBlock().run();
        break;
      case 'horizontalRule':
        editor.chain().focus().setHorizontalRule().run();
        break;
      case 'insertTable':
        editor.chain().focus().insertTable({ rows: 3, cols: 3, withHeaderRow: true }).run();
        break;
      case 'undo':
        editor.chain().focus().undo().run();
        break;
      case 'redo':
        editor.chain().focus().redo().run();
        break;
    }
  }

  export function triggerImageUpload() {
    if (fileInput) {
      fileInput.click();
    }
  }

  function getMatches(query: string): Array<{ from: number; to: number }> {
    if (!editor || !query) return [];
    return findDocMatches(editor.state.doc, query);
  }

  export function focusEditor() {
    editor?.commands.focus();
  }

  export function clearFindDecorations() {
    currentFindQuery = '';
    currentFindIndex = -1;
    if (!editor) return;
    const tr = editor.state.tr.setMeta(findPluginKey, { query: '', activeIndex: -1 });
    editor.view.dispatch(tr);
  }

  export function findText(
    query: string,
    forward: boolean = true,
    preserveIndex: boolean = false,
  ): { total: number; current: number } {
    if (!editor || !query) {
      clearFindDecorations();
      return { total: 0, current: 0 };
    }
    const matches = getMatches(query);
    if (matches.length === 0) {
      currentFindQuery = query;
      currentFindIndex = -1;
      const tr = editor.state.tr.setMeta(findPluginKey, { query, activeIndex: -1 });
      editor.view.dispatch(tr);
      return { total: 0, current: 0 };
    }

    let nextIndex = 0;
    const isNewQuery = query.toLowerCase() !== currentFindQuery.toLowerCase();
    if (isNewQuery) {
      const curFrom = editor.state.selection.from;
      const idx = matches.findIndex((m) => m.from >= curFrom);
      nextIndex = idx >= 0 ? idx : 0;
    } else if (preserveIndex) {
      nextIndex = currentFindIndex >= 0 && currentFindIndex < matches.length ? currentFindIndex : 0;
    } else if (forward) {
      nextIndex = (currentFindIndex + 1) % matches.length;
    } else {
      nextIndex = (currentFindIndex - 1 + matches.length) % matches.length;
    }

    currentFindQuery = query;
    currentFindIndex = nextIndex;

    const target = matches[nextIndex];
    const tr = editor.state.tr
      .setMeta(findPluginKey, { query, activeIndex: nextIndex })
      .scrollIntoView();
    editor.view.dispatch(tr);

    try {
      const dom = editor.view.domAtPos(target.from).node;
      const el = dom instanceof HTMLElement ? dom : dom.parentElement;
      el?.scrollIntoView({ block: 'nearest', inline: 'nearest' });
    } catch {}

    return { total: matches.length, current: nextIndex + 1 };
  }

  export function replaceText(search: string, replaceWith: string): { total: number; current: number } {
    if (!editor || !search || appState.isTabLockedAndUnauthenticated(appState.activeTab)) {
      return { total: 0, current: 0 };
    }
    const matches = getMatches(search);
    if (matches.length === 0) {
      return findText(search, true, true);
    }

    const idx = currentFindIndex >= 0 && currentFindIndex < matches.length ? currentFindIndex : 0;
    const target = matches[idx];
    const tr = editor.state.tr.insertText(replaceWith, target.from, target.to);
    editor.view.dispatch(tr);

    return findText(search, true, true);
  }

  export function replaceAllText(search: string, replaceWith: string): { total: number; current: number } {
    if (!editor || !search || appState.isTabLockedAndUnauthenticated(appState.activeTab)) {
      return { total: 0, current: 0 };
    }
    const matches = getMatches(search);
    if (matches.length === 0) return { total: 0, current: 0 };

    const { tr } = editor.state;
    // Replace backwards so document positions remain valid
    for (let i = matches.length - 1; i >= 0; i--) {
      const m = matches[i];
      tr.insertText(replaceWith, m.from, m.to);
    }
    editor.view.dispatch(tr);
    clearFindDecorations();
    return { total: 0, current: 0 };
  }

  async function handleImageFile(file: File) {
    if (!file || !file.type.startsWith('image/')) return;
    if (appState.isTabLockedAndUnauthenticated(appState.activeTab)) return;
    const reader = new FileReader();
    reader.onerror = () => {
      appState.pushToast({
        type: 'error',
        message: 'Failed to read image file.',
      });
    };
    reader.onload = async () => {
      const base64 = reader.result as string;
      try {
        const noteId = appState.activeTab?.note_id || 'scratch';
        const relPath = await imageService.pasteImage(noteId, base64);
        const dataUrl = await imageService.getImageData(relPath);
        if (editor) {
          editor.chain().focus().setImage({ src: dataUrl, alt: file.name, 'data-src': relPath } as any).run();
        }
      } catch (e) {
        console.error('Failed to embed image:', e);
        appState.pushToast({
          type: 'error',
          message: 'Failed to embed image.',
          detail: typeof e === 'string' ? e : (e as Error)?.message || String(e),
        });
      }
    };
    reader.readAsDataURL(file);
  }

  function handleFileInputChange(e: Event) {
    const input = e.target as HTMLInputElement;
    if (input.files && input.files[0]) {
      handleImageFile(input.files[0]);
    }
    input.value = '';
  }

  function handlePaste(e: ClipboardEvent) {
    if (e.clipboardData && e.clipboardData.items) {
      for (let i = 0; i < e.clipboardData.items.length; i++) {
        const item = e.clipboardData.items[i];
        if (item.type.indexOf('image') !== -1) {
          e.preventDefault();
          const file = item.getAsFile();
          if (file) {
            handleImageFile(file);
          }
          return;
        }
      }
    }
  }

  function handleDrop(e: DragEvent) {
    if (e.dataTransfer && e.dataTransfer.files && e.dataTransfer.files.length > 0) {
      const file = e.dataTransfer.files[0];
      if (file.type.startsWith('image/')) {
        e.preventDefault();
        handleImageFile(file);
      }
    }
  }

  function getLineColAtPos(doc: any, pos: number): { line: number; col: number } {
    const safePos = Math.max(0, Math.min(pos, doc.content.size));
    const textUpTo = doc.textBetween(0, safePos, '\n');
    const lines = textUpTo.split('\n');
    return {
      line: lines.length,
      col: lines[lines.length - 1].length + 1,
    };
  }

  function resolveDocPosFromLineCol(doc: any, targetLine: number, targetCol: number): number {
    const maxPos = doc.content.size;
    if (maxPos <= 0 || (targetLine <= 1 && targetCol <= 1)) return 0;

    let low = 0;
    let high = maxPos;
    let best = maxPos;

    while (low <= high) {
      const mid = (low + high) >> 1;
      const { line, col } = getLineColAtPos(doc, mid);
      if (line > targetLine || (line === targetLine && col >= targetCol)) {
        best = mid;
        high = mid - 1;
      } else {
        low = mid + 1;
      }
    }

    return Math.max(0, Math.min(best, maxPos));
  }

  function captureViewportForTab(tabId: string | null) {
    if (!tabId || !editor) return;
    const { line, col } = getLineColAtPos(editor.state.doc, editor.state.selection.from);
    const scrollTop = outerContainer ? outerContainer.scrollTop : undefined;
    appState.updateTabViewport(tabId, {
      scroll_top: scrollTop,
      cursor_line: line,
      cursor_ch: col,
    });
  }

  function handleOuterScroll() {
    if (isRestoringViewport || !outerContainer) return;
    const tabId = appState.activeTabId;
    if (!tabId || tabId !== lastLoadedTabId) return;
    const scrollTop = outerContainer.scrollTop;
    if (viewportSaveTimer) clearTimeout(viewportSaveTimer);
    viewportSaveTimer = setTimeout(() => {
      viewportSaveTimer = null;
      appState.updateTabViewport(tabId, { scroll_top: scrollTop });
    }, 120);
  }

  function updateMetricsFromEditor(syncCursorToTab: boolean = false) {
    if (!editor) return;
    const { selection, doc } = editor.state;
    const { line: lineNum, col: colNum } = getLineColAtPos(doc, selection.from);
    const fullText = editor.getText();
    appState.updateMetrics(lineNum, colNum, fullText);

    if (syncCursorToTab && !isInternalUpdate && !isRestoringViewport && appState.activeTabId && appState.activeTabId === lastLoadedTabId) {
      appState.updateTabViewport(appState.activeTabId, {
        cursor_line: lineNum,
        cursor_ch: colNum,
      });
    }
  }

  function updateFormattingFromEditor() {
    if (!editor) {
      appState.resetFormatting();
      return;
    }
    const heading = editor.isActive('heading', { level: 1 })
      ? '1'
      : editor.isActive('heading', { level: 2 })
      ? '2'
      : editor.isActive('heading', { level: 3 })
      ? '3'
      : 'p';

    appState.updateFormatting({
      bold: editor.isActive('bold'),
      italic: editor.isActive('italic'),
      underline: editor.isActive('underline'),
      strike: editor.isActive('strike'),
      highlight: editor.isActive('highlight'),
      heading,
      bulletList: editor.isActive('bulletList'),
      orderedList: editor.isActive('orderedList'),
      taskList: editor.isActive('taskList'),
      blockquote: editor.isActive('blockquote'),
      codeBlock: editor.isActive('codeBlock'),
    });
  }

  function initEditor() {
    if (!editorElement || editor) return;

    editor = new Editor({
      element: editorElement,
      extensions: [
        StarterKit.configure({
          heading: { levels: [1, 2, 3] },
        }),
        CustomImage.configure({
          inline: false,
          allowBase64: true,
        }),
        Table.configure({
          resizable: true,
        }),
        TableRow,
        TableHeader,
        TableCell,
        TaskList,
        CustomTaskItem.configure({
          nested: true,
        }),
        Highlight,
        Underline,
        Placeholder.configure({
          placeholder: 'Write your thoughts, checklists, notes...',
        }),
        FindHighlightExtension,
      ],
      editorProps: {
        attributes: {
          class: 'focus:outline-none min-h-full select-text cursor-text',
        },
      },
      onUpdate: ({ editor: ed, transaction }) => {
        if (isInternalUpdate || !transaction.docChanged) return;
        if (appState.isTabLockedAndUnauthenticated(appState.activeTab)) return;
        const html = ed.getHTML();
        const md = htmlToMarkdown(html);
        if (md === lastLoadedContent) return;
        lastLoadedContent = md;
        appState.updateTabContent(md);
        updateMetricsFromEditor();
        updateFormattingFromEditor();
      },
      onSelectionUpdate: () => {
        updateMetricsFromEditor(true);
        updateFormattingFromEditor();
      },
      onTransaction: () => {
        updateFormattingFromEditor();
      },
    });

    if (appState.activeTab) {
      loadTabContent(appState.activeTab.id, appState.activeTab.content);
    }
  }

  onMount(() => {
    initEditor();
  });

  onDestroy(() => {
    if (viewportSaveTimer) {
      clearTimeout(viewportSaveTimer);
      viewportSaveTimer = null;
    }
    captureViewportForTab(lastLoadedTabId);
    if (editor) {
      editor.destroy();
    }
  });

  function resetEditorDocWithoutHistory(html: string) {
    if (!editor) return;
    const prevInternal = isInternalUpdate;
    isInternalUpdate = true;
    try {
      editor.commands.setContent(html, { emitUpdate: false });
      // Recreate EditorState so prosemirror-history undo/redo stacks from any prior
      // (potentially locked) note are completely wiped and cannot leak via Ctrl+Z.
      const freshState = EditorState.create({
        doc: editor.state.doc,
        plugins: editor.state.plugins,
      });
      editor.view.updateState(freshState);
    } finally {
      isInternalUpdate = prevInternal;
    }
  }

  function clearEditorForLockedOrEmptyState() {
    ++loadGeneration;
    isHydratingTab = false;
    if (viewportSaveTimer) {
      clearTimeout(viewportSaveTimer);
      viewportSaveTimer = null;
    }
    lastLoadedTabId = null;
    lastLoadedContent = '';
    if (editor) {
      if (editor.isEditable) {
        editor.setEditable(false, false);
      }
      resetEditorDocWithoutHistory('');
    }
    appState.resetFormatting();
  }

  async function loadTabContent(tabId: string, content: string) {
    if (!editor) {
      initEditor();
      if (!editor) return;
    }

    const gen = ++loadGeneration;
    const isSwitchingTab = lastLoadedTabId !== tabId;
    if (viewportSaveTimer) {
      clearTimeout(viewportSaveTimer);
      viewportSaveTimer = null;
    }
    if (lastLoadedTabId && lastLoadedTabId !== tabId) {
      captureViewportForTab(lastLoadedTabId);
    }

    const targetTab = appState.tabs.find((t) => t.id === tabId) ?? appState.activeTab;
    const record = targetTab?.note_id ? appState.getNoteRecord(targetTab.note_id) : null;
    const isLockedUnauthenticated = Boolean(
      targetTab && appState.isTabLockedAndUnauthenticated(targetTab),
    );
    const isLockedPlaceholder =
      isLockedUnauthenticated ||
      (!!record?.locked && content.startsWith('[LOCKED NOTE]')) ||
      content.startsWith('[LOCKED NOTE] Please enter password');
    const isTrashed = !!record?.is_trash;

    if (isLockedUnauthenticated) {
      clearEditorForLockedOrEmptyState();
      return;
    }

    const shouldBeEditable = !isLockedPlaceholder && !isTrashed;

    // Clean leading duplicate H1 heading matching note title (so title is not rendered twice)
    let cleanedContent = content;
    const tabTitle = targetTab?.title;
    if (tabTitle && tabTitle.trim().length > 0) {
      const escaped = tabTitle.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
      const leadingH1Regex = new RegExp(`^#\\s+${escaped}\\s*\\r?\\n+`, 'i');
      if (leadingH1Regex.test(cleanedContent)) {
        cleanedContent = cleanedContent.replace(leadingH1Regex, '');
      }
    }
    const genericH1Regex = /^#\s+(?:Untitled Note|Untitled)\s*\r?\n+/i;
    if (genericH1Regex.test(cleanedContent)) {
      cleanedContent = cleanedContent.replace(genericH1Regex, '');
    }

    // Keep tab.content synchronized with cleanedContent without marking dirty
    if (targetTab && targetTab.id === tabId && targetTab.content !== cleanedContent) {
      targetTab.content = cleanedContent;
    }

    let html = markdownToHtml(cleanedContent);

    // Resolve any relative image paths (e.g. .assets/images/...) asynchronously
    const pendingImages: Array<{ fullTag: string; relPath: string }> = [];
    if (isTauri && html.includes('.assets/images/')) {
      const imgTagRegex = /<img\b[^>]*>/gi;
      for (const m of html.matchAll(imgTagRegex)) {
        const fullTag = m[0];
        const dataSrcMatch = fullTag.match(/\bdata-src=["'](\.assets\/images\/[^"']+)["']/i);
        const srcMatch = fullTag.match(/\bsrc=["'](\.assets\/images\/[^"']+)["']/i);
        const relPath = dataSrcMatch?.[1] ?? srcMatch?.[1] ?? null;
        if (relPath) {
          pendingImages.push({ fullTag, relPath });
        }
      }
    }

    if (pendingImages.length > 0) {
      // Security hardening: scrub outgoing document, history, and editability BEFORE awaiting image hydration
      isHydratingTab = true;
      lastLoadedTabId = tabId;
      lastLoadedContent = cleanedContent;
      if (editor.isEditable) {
        editor.setEditable(false, false);
      }
      if (isSwitchingTab) {
        resetEditorDocWithoutHistory('');
      }
      try {
        for (const { fullTag, relPath } of pendingImages) {
          if (gen !== loadGeneration || appState.activeTabId !== tabId) return;
          try {
            const dataUrl = await imageService.getImageData(relPath);
            if (gen !== loadGeneration || appState.activeTabId !== tabId) return;
            let updatedTag = /\bsrc=["'][^"']*["']/i.test(fullTag)
              ? fullTag.replace(/\bsrc=["'][^"']*["']/i, `src="${dataUrl}"`)
              : fullTag.replace(/<img\b/i, `<img src="${dataUrl}"`);
            if (!/\bdata-src=/i.test(updatedTag)) {
              updatedTag = updatedTag.replace(/<img\b/i, `<img data-src="${relPath}"`);
            }
            html = html.replace(fullTag, updatedTag);
          } catch (e) {
            console.warn('Failed to load image data for:', relPath, e);
            appState.pushToast({
              type: 'warning',
              message: 'Could not load an embedded image.',
              detail: relPath,
            });
          }
        }
      } finally {
        if (gen === loadGeneration) {
          isHydratingTab = false;
        }
      }
    }

    if (gen !== loadGeneration || appState.activeTabId !== tabId || !editor) return;

    lastLoadedTabId = tabId;
    lastLoadedContent = cleanedContent;
    if (editor.isEditable !== shouldBeEditable) {
      editor.setEditable(shouldBeEditable, false);
    }

    const savedLine = targetTab?.cursor_line ?? 1;
    const savedCol = targetTab?.cursor_ch ?? 1;
    const savedScrollTop = targetTab?.scroll_top ?? 0;

    isRestoringViewport = true;
    isInternalUpdate = true;
    try {
      resetEditorDocWithoutHistory(html);
      if (savedLine > 1 || savedCol > 1) {
        try {
          const targetPos = resolveDocPosFromLineCol(editor.state.doc, savedLine, savedCol);
          editor.commands.setTextSelection(targetPos);
        } catch {}
      }
    } finally {
      isInternalUpdate = false;
    }

    if (outerContainer) {
      outerContainer.scrollTop = savedScrollTop;
      if (typeof requestAnimationFrame !== 'undefined') {
        requestAnimationFrame(() => {
          if (gen === loadGeneration && outerContainer && appState.activeTabId === tabId) {
            outerContainer.scrollTop = savedScrollTop;
          }
          isRestoringViewport = false;
        });
      } else {
        isRestoringViewport = false;
      }
    } else {
      isRestoringViewport = false;
    }

    updateMetricsFromEditor(false);
    updateFormattingFromEditor();
  }

  function handleEditorMouseDown(e: MouseEvent) {
    if (e.button !== 0 || !editor || !outerContainer) return;
    if (isScrollbarPointerEvent(outerContainer, e.clientX, e.clientY)) return;

    const target = e.target instanceof HTMLElement ? e.target : null;
    if (
      target?.closest(
        'input, textarea, button, a, select, label, .wiki-link, .column-resize-handle, .note-metadata-line, .note-header-area',
      )
    ) {
      return;
    }

    const pmEl = editor.view?.dom;
    if (!pmEl) return;

    // prosemirror-tables places `resize-cursor` on `.ProseMirror` while hovering/dragging a column edge
    // and dispatches mousedown on `<th>`/`<td>` (its `.column-resize-handle` has pointer-events: none).
    // Letting prosemirror-tables handle mousedown preserves active text selection via its own preventDefault().
    if (pmEl.classList.contains('resize-cursor')) {
      return;
    }

    const domSel = typeof window !== 'undefined' ? window.getSelection() : null;
    const hasDomSelection = Boolean(
      domSel &&
        !domSel.isCollapsed &&
        domSel.anchorNode &&
        pmEl.contains(domSel.anchorNode),
    );
    const hasSelection = hasDomSelection || (editor.isFocused && !editor.state.selection.empty);
    const hitKind = inspectEditorPointerHit(pmEl, target, e.clientX, e.clientY);

    if (shouldPreventEditorMouseDown(hitKind, hasSelection)) {
      e.preventDefault();
      e.stopPropagation();
    }
  }

  function handleEditorClick(e: MouseEvent) {
    const target = e.target as HTMLElement;

    const wikiTarget = target.closest('.wiki-link');
    if (wikiTarget) {
      e.preventDefault();
      const title =
        wikiTarget.getAttribute('data-note-title') ||
        wikiTarget.getAttribute('data-wiki-title') ||
        wikiTarget.textContent;
      if (title) {
        appState.openNoteByTitle(title);
      }
      return;
    }
  }

  const wheelAccumulator = createWheelAccumulator();

  function handleWheel(e: WheelEvent) {
    if (e.ctrlKey || e.metaKey) {
      e.preventDefault();
      const { handled, newZoom } = handleZoomWheel(e, appState.zoomLevel, wheelAccumulator);
      if (handled) {
        appState.setZoomLevel(newZoom);
      }
    }
  }

  // React to tab switch or note unlock/content sync
  $effect(() => {
    const el = editorElement;
    const tab = appState.activeTab;
    const tabId = tab?.id ?? null;
    const tabContent = tab?.content ?? '';
    const tabIsDirty = tab?.is_dirty ?? false;
    const isLockedUnauthenticated = Boolean(
      tab && appState.isTabLockedAndUnauthenticated(tab),
    );

    untrack(() => {
      if (el && !editor) {
        initEditor();
      }
      if (!tab || !tabId || isLockedUnauthenticated) {
        clearEditorForLockedOrEmptyState();
        return;
      }
      if (editor) {
        if (tabId !== lastLoadedTabId || (!tabIsDirty && tabContent !== lastLoadedContent)) {
          void loadTabContent(tabId, tabContent);
        }
      }
    });
  });

  // React to Trash / Lock / Hydration status changes (e.g., Restore clicked on banner)
  $effect(() => {
    const tab = appState.activeTab;
    if (!tab || !editor) return;
    const record = tab.note_id ? (appState.activeNoteRecord ?? appState.getNoteRecord(tab.note_id)) : null;
    const isLockedUnauthenticated = appState.isTabLockedAndUnauthenticated(tab);
    const isLockedPlaceholder =
      isLockedUnauthenticated ||
      (!!record?.locked && (tab.content || '').startsWith('[LOCKED NOTE]')) ||
      (tab.content || '').startsWith('[LOCKED NOTE] Please enter password');
    const isTrashed = !!record?.is_trash;
    const shouldBeEditable = !isLockedPlaceholder && !isTrashed && !isHydratingTab;
    if (editor.isEditable !== shouldBeEditable) {
      editor.setEditable(shouldBeEditable, false);
    }
  });

  // Clear Find decorations when FindReplace closes
  $effect(() => {
    if (!appState.findReplaceOpen && currentFindQuery) {
      clearFindDecorations();
    }
  });

  let currentNoteTitle = $state('');
  let titleInputElement = $state<HTMLInputElement | null>(null);
  let lastActiveTabId: string | null = null;

  // Synchronize title with active tab safely without resetting cursor when typing
  $effect(() => {
    const tab = appState.activeTab;
    const tabId = tab?.id ?? null;
    if (tabId !== lastActiveTabId) {
      lastActiveTabId = tabId;
      currentNoteTitle = tab?.title || '';
    } else if (tab && document.activeElement !== titleInputElement) {
      currentNoteTitle = tab.title || '';
    } else if (!tab) {
      currentNoteTitle = '';
    }
  });

  function handleTitleInput(e: Event) {
    const val = (e.target as HTMLInputElement).value;
    currentNoteTitle = val;
    appState.updateActiveNoteTitle(val);
  }

  function handleTitleKeyDown(e: KeyboardEvent) {
    if (e.key === 'Enter') {
      e.preventDefault();
      if (editor) {
        editor.chain().focus('start').run();
      }
    }
  }

  function handleEditorKeyDown(e: KeyboardEvent) {
    const ctrl = e.ctrlKey || e.metaKey;
    if (ctrl && !e.shiftKey && !e.altKey && e.key.toLowerCase() === 'c') {
      let text = '';
      if (document.activeElement === titleInputElement && titleInputElement) {
        const start = titleInputElement.selectionStart ?? 0;
        const end = titleInputElement.selectionEnd ?? 0;
        if (start !== end) {
          text = titleInputElement.value.substring(start, end);
        }
      }
      if (!text) {
        text = window.getSelection()?.toString() || '';
      }
      if (!text && editor && editor.state) {
        const { from, to } = editor.state.selection;
        if (from !== to) {
          text = editor.state.doc.textBetween(from, to, '\n');
        }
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
    }
  }

  function getNoteMetadata(tab: any): { date: string; folder: string | null; readTime: string } {
    const note = tab?.note_id
      ? (appState.activeNoteRecord ?? appState.getNoteRecord(tab.note_id))
      : null;

    let formattedDate = '';
    if (tab?.note_id) {
      if (note?.updated_at) {
        try {
          const d = new Date(note.updated_at);
          if (!Number.isNaN(d.getTime())) {
            formattedDate = d.toLocaleDateString([], { month: 'long', day: 'numeric' });
          }
        } catch {}
      }
    } else {
      formattedDate = new Date().toLocaleDateString([], { month: 'long', day: 'numeric' });
    }

    const folder = note?.folder_name?.trim() || null;
    const words = appState.wordCount || note?.word_count || 0;
    const readTime = `${Math.max(1, Math.ceil(words / 200))} min read`;
    return { date: formattedDate, folder, readTime };
  }
</script>

<input
  type="file"
  accept="image/*"
  bind:this={fileInput}
  onchange={handleFileInputChange}
  class="hidden"
/>

<!-- svelte-ignore a11y_click_events_have_key_events -->
<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<div
  bind:this={outerContainer}
  class="flex-1 h-full overflow-y-auto {!appState.wordWrap ? 'overflow-x-auto editor-no-wrap' : 'editor-wrap'} relative select-text editor-outer-container"
  style="background-color: var(--bg-editor);"
  onscroll={handleOuterScroll}
  onwheel={handleWheel}
  onpaste={handlePaste}
  ondrop={handleDrop}
  ondragover={(e) => e.preventDefault()}
  onmousedowncapture={handleEditorMouseDown}
  onclick={handleEditorClick}
  onkeydown={handleEditorKeyDown}
  role="region"
  aria-label="Note Editor"
>
  <!-- Editor Page Canvas: ALWAYS mounted to ensure TipTap binds cleanly on startup -->
  <div
    class="min-h-full w-full flex flex-col items-start editor-page-container {!appState.activeTab ? 'hidden' : ''}"
    style="zoom: {appState.zoomLevel}%; transform-origin: top left;"
  >
    <div
      class="w-full min-h-full flex flex-col editor-content-container"
      style="--editor-font-size: {appState.fontSize}px; --editor-line-height: {appState.lineHeight}; --editor-paragraph-spacing: {appState.paragraphSpacing}em;"
    >
      {#if appState.activeTab}
        {@const activeRecord = appState.activeTab.note_id ? (appState.activeNoteRecord ?? appState.getNoteRecord(appState.activeTab.note_id)) : null}
        {@const isTrashed = !!activeRecord?.is_trash}
        {@const isLockedBlocked = appState.isTabLockedAndUnauthenticated(appState.activeTab)}
        {@const meta = getNoteMetadata(appState.activeTab)}
        {#if isTrashed && activeRecord}
          <div
            class="mb-3 px-3 py-2 rounded-xl border flex items-center justify-between gap-2 text-xs shrink-0"
            style="background-color: var(--bg-sidebar); border-color: var(--border); color: var(--text-secondary);"
            role="status"
          >
            <span>Note is in Recently Deleted — restore to edit.</span>
            <button
              type="button"
              onclick={() => appState.restoreNote(activeRecord.id)}
              class="px-2.5 py-1 rounded-lg font-semibold text-[11px] shrink-0 cursor-pointer hover:brightness-105 active:scale-95 transition-all"
              style="background-color: var(--accent); color: var(--accent-contrast, #ffffff);"
            >
              Restore
            </button>
          </div>
        {/if}
        <!-- svelte-ignore a11y_no_static_element_interactions -->
        <div class="note-header-area shrink-0 select-text" onclick={(e) => e.stopPropagation()} onmousedown={(e) => e.stopPropagation()}>
          <!-- Dedicated Large Note Title Input (Fully editable unless in Trash) -->
          <input
            bind:this={titleInputElement}
            type="text"
            bind:value={currentNoteTitle}
            oninput={handleTitleInput}
            onkeydown={handleTitleKeyDown}
            onmousedown={(e) => e.stopPropagation()}
            onclick={(e) => e.stopPropagation()}
            readonly={isTrashed || isLockedBlocked}
            aria-readonly={isTrashed || isLockedBlocked}
            placeholder="Untitled Note"
            class="w-full text-[30px] font-bold tracking-tight bg-transparent border-none outline-none mb-1.5 select-text {isTrashed || isLockedBlocked ? 'cursor-default opacity-80' : 'cursor-text'}"
            style="color: var(--text-primary);"
          />

          <div class="note-metadata-line mb-3 flex items-center gap-2 select-none text-xs font-medium" style="color: var(--text-tertiary);">
            {#if meta.date}
              <span>{meta.date}</span>
              <span class="opacity-40">•</span>
            {/if}
            {#if meta.folder}
              <span class="capitalize">{meta.folder}</span>
              <span class="opacity-40">•</span>
            {/if}
            <span>{meta.readTime}</span>
          </div>

          <!-- Subtle horizontal divider line beneath metadata matching Reference A -->
          <div class="border-b mb-5" style="border-color: var(--border-subtle);"></div>
        </div>
      {/if}

      <div
        bind:this={editorElement}
        class="flex-1 min-h-0 flex flex-col cursor-text select-text"
      ></div>
    </div>
  </div>

  <!-- Empty state overlay when no tab is open -->
  {#if !appState.activeTab}
    <div
      class="absolute inset-0 flex flex-col items-center justify-center text-center p-8 select-none"
      style="background-color: var(--bg-editor); color: var(--text-tertiary);"
    >
      <div
        class="w-14 h-14 rounded-2xl flex items-center justify-center mb-4 shadow-sm"
        style="background-color: var(--border-subtle);"
      >
        <img src="/notebox-icon.png" class="w-9 h-9 object-contain drop-shadow-xs" alt="Notebox" />
      </div>
      <p class="text-base font-semibold mb-1.5" style="color: var(--text-primary);">No Note Open</p>
      <p class="text-xs max-w-xs mb-5 leading-relaxed">Select a note from the list, or create a new note to start writing.</p>
      <button
        onclick={() => appState.createNewNote()}
        class="px-4 py-2 rounded-xl text-xs font-semibold cursor-pointer shadow-sm hover:brightness-105 active:scale-95 transition-all"
        style="background-color: var(--accent); color: var(--accent-contrast, #ffffff);"
      >
        New Note
      </button>
    </div>
  {/if}
</div>
