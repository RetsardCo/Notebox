// @ts-nocheck
import { describe, it, expect, beforeEach, afterEach, vi } from 'vitest';
import * as fs from 'node:fs';
import * as path from 'node:path';
import { appState } from '../stores/appState.svelte';
import {
  noteService,
  folderService,
  tagService,
  sessionService,
} from '../services/ipc';
import type { NoteSummary, NoteDetail, SessionState } from '../types';

const PROJECT_ROOT = process.cwd();

function makeNoteSummary(overrides: Partial<NoteSummary> = {}): NoteSummary {
  const id = overrides.id ?? 'note-1';
  return {
    id,
    title: 'Sample Note',
    folder_id: null,
    folder_name: null,
    file_path: `${id}.md`,
    created_at: '2026-01-01T00:00:00.000Z',
    updated_at: '2026-01-02T00:00:00.000Z',
    pinned: false,
    locked: false,
    is_trash: false,
    has_checklist: false,
    preview: 'Sample preview',
    word_count: 2,
    char_count: 14,
    tags: [],
    ...overrides,
  };
}

function makeNoteDetail(overrides: Partial<NoteDetail> = {}): NoteDetail {
  const summary = makeNoteSummary(overrides);
  return {
    ...summary,
    content: overrides.content ?? 'Hello world',
  };
}

function resetAppState() {
  appState.tabs = [];
  appState.activeTabId = null;
  appState.notes = [];
  appState.allNotesSnapshot = [];
  appState.openNoteRecords = {};
  appState.folders = [];
  appState.tags = [];
  appState.smartFolders = [];
  appState.selectedFolderId = null;
  appState.selectedTag = null;
  appState.selectedSmartFolder = 'all';
  appState.searchQuery = '';
  appState.searchResults = [];
  appState.isSearching = false;
  appState.saveStatus = 'saved';
  appState.lastSoftDeletedNote = null;
  appState.passwordModalOpen = false;
  appState.targetNoteForPassword = null;
  appState.confirmModalOpen = false;
  appState.confirmOptions = null;
  appState.isConfirmSubmitting = false;
  appState.sidebarWidth = 240;
  appState.noteListWidth = 300;
}

describe('Phase 2 Stage A Runtime Store Integrity (P2-08, P2-11, P2-14..P2-22)', () => {
  beforeEach(() => {
    resetAppState();
    vi.spyOn(folderService, 'getFolders').mockResolvedValue([]);
    vi.spyOn(folderService, 'getSmartFolders').mockResolvedValue([]);
    vi.spyOn(tagService, 'getTags').mockResolvedValue([]);
    vi.spyOn(sessionService, 'saveSession').mockResolvedValue(undefined);
  });

  afterEach(() => {
    vi.useRealTimers();
    vi.restoreAllMocks();
    resetAppState();
  });

  it('P2-08: openNoteRecords & currentBacklinks remain decoupled from filtered appState.notes', async () => {
    const noteA = makeNoteDetail({
      id: 'note-a',
      title: 'Alpha Project',
      updated_at: '2026-01-15T12:00:00.000Z',
      pinned: false,
      content: 'Alpha body',
    });
    const noteB = makeNoteSummary({
      id: 'note-b',
      title: 'Backlink Source',
      preview: 'See [[Alpha Project]] for details',
      is_trash: false,
    });
    const trashedBacklink = makeNoteSummary({
      id: 'note-c',
      title: 'Trashed Linker',
      preview: 'Old link to [[Alpha Project]]',
      is_trash: true,
    });
    const trashOnlyNote = makeNoteSummary({
      id: 'note-trash',
      title: 'Deleted Note',
      is_trash: true,
    });

    let noteAPinned = false;
    vi.spyOn(noteService, 'readNote').mockResolvedValue(noteA);
    vi.spyOn(noteService, 'pinNote').mockImplementation(async (_id, pinned) => {
      noteAPinned = pinned;
    });
    vi.spyOn(noteService, 'getNotes').mockImplementation(async (_fid, _tag, filterType) => {
      if (filterType === 'all') return [{ ...noteA, pinned: noteAPinned }, noteB];
      if (filterType === 'trash') return [trashedBacklink, trashOnlyNote];
      return [];
    });

    await appState.openNoteInTab('note-a');
    await appState.selectSmartFolder('trash');

    // Filtered list only has trashed notes, yet activeNoteRecord preserves Note A metadata
    expect(appState.notes.some((n) => n.id === 'note-a')).toBe(false);
    expect(appState.activeNoteRecord?.id).toBe('note-a');
    expect(appState.activeNoteRecord?.updated_at).toBe('2026-01-15T12:00:00.000Z');

    // Pinning updates openNoteRecords even while Trash is selected
    await appState.togglePinNote('note-a', false);
    expect(appState.activeNoteRecord?.pinned).toBe(true);

    // Backlinks use non-trash snapshot and exclude trashed notes
    const backlinkIds = appState.currentBacklinks.map((n) => n.id);
    expect(backlinkIds).toEqual(['note-b']);
  });

  it('P2-22: openNoteByTitle queries non-trashed vault notes before creating duplicates', async () => {
    const existing = makeNoteDetail({
      id: 'existing-roadmap',
      title: 'Roadmap',
      is_trash: false,
      content: 'Existing roadmap content',
    });

    vi.spyOn(noteService, 'getNotes').mockImplementation(async (_fid, _tag, filterType) => {
      if (filterType === 'all') return [existing];
      return [];
    });
    const createSpy = vi.spyOn(noteService, 'createNote');
    const readSpy = vi.spyOn(noteService, 'readNote').mockResolvedValue(existing);

    // Current view is empty / filtered elsewhere
    appState.notes = [];
    await appState.openNoteByTitle('  roadmap ');

    expect(createSpy).not.toHaveBeenCalled();
    expect(readSpy).toHaveBeenCalledWith('existing-roadmap');
    expect(appState.activeTab?.note_id).toBe('existing-roadmap');
  });

  it('P2-11: setActiveTab & closeTab flush outgoing dirty tabs without corrupting the target tab', async () => {
    vi.useFakeTimers();

    const noteA = makeNoteDetail({ id: 'n1', title: 'Note 1', content: 'Initial 1' });
    const noteB = makeNoteDetail({ id: 'n2', title: 'Note 2', content: 'Initial 2' });
    vi.spyOn(noteService, 'getNotes').mockResolvedValue([noteA, noteB]);
    const saveSpy = vi.spyOn(noteService, 'saveNote').mockImplementation(async (id, content, title) =>
      makeNoteSummary({ id, title: title ?? 'Note 1', preview: content }),
    );

    appState.tabs = [
      { id: 'tab-a', note_id: 'n1', title: 'Note 1', content: 'Initial 1', is_dirty: false, cursor_line: 1, cursor_ch: 1, scroll_top: 0 },
      { id: 'tab-b', note_id: 'n2', title: 'Note 2', content: 'Initial 2', is_dirty: false, cursor_line: 1, cursor_ch: 1, scroll_top: 0 },
    ];
    appState.activeTabId = 'tab-a';

    // Dirty Tab A and switch to Tab B before 500ms debounce expires
    appState.updateTabContent('Edited A');
    expect(appState.saveStatus).toBe('dirty');

    appState.setActiveTab('tab-b');
    await vi.runAllTicks();
    await Promise.resolve();

    expect(saveSpy).toHaveBeenCalledWith('n1', 'Edited A', 'Note 1');
    expect(appState.tabs.find((t) => t.id === 'tab-b')?.is_dirty).toBe(false);
    expect(appState.saveStatus).toBe('saved');

    // Now dirty Tab B and close it immediately
    appState.updateTabContent('Closing B');
    await appState.closeTab('tab-b');

    expect(saveSpy).toHaveBeenCalledWith('n2', 'Closing B', 'Note 2');
    expect(appState.tabs.some((t) => t.id === 'tab-b')).toBe(false);
  });

  it('P2-15: openNoteInTab coalesces concurrent opens and routes locked notes to PasswordModal', async () => {
    let resolveSlow!: (val: NoteDetail) => void;
    const slowPromise = new Promise<NoteDetail>((res) => {
      resolveSlow = res;
    });
    const readSpy = vi.spyOn(noteService, 'readNote').mockReturnValueOnce(slowPromise);

    const p1 = appState.openNoteInTab('slow-note');
    const p2 = appState.openNoteInTab('slow-note');
    resolveSlow(makeNoteDetail({ id: 'slow-note', title: 'Slow Note', content: 'Body' }));
    await Promise.all([p1, p2]);

    expect(readSpy).toHaveBeenCalledTimes(1);
    expect(appState.tabs.filter((t) => t.note_id === 'slow-note')).toHaveLength(1);

    // Locked note placeholder routes to PasswordModal without opening tab
    const lockedNote = makeNoteDetail({
      id: 'locked-note',
      title: 'Secret',
      locked: true,
      content: '[LOCKED NOTE] Please enter password to view.',
    });
    readSpy.mockResolvedValueOnce(lockedNote);

    await appState.openNoteInTab('locked-note');
    expect(appState.passwordModalOpen).toBe(true);
    expect(appState.passwordModalMode).toBe('unlock');
    expect(appState.targetNoteForPassword?.id).toBe('locked-note');
    expect(appState.tabs.some((t) => t.note_id === 'locked-note')).toBe(false);
  });

  it('P2-16: emptyTrash closes trashed tabs and deleteNote flushes dirty edits before closing', async () => {
    const activeNote = makeNoteSummary({ id: 'keep-1', title: 'Keep', is_trash: false });
    const trashedNote = makeNoteSummary({ id: 'trash-1', title: 'Trash', is_trash: true });

    vi.spyOn(noteService, 'getNotes').mockImplementation(async (_fid, _tag, filterType) => {
      if (filterType === 'trash') return [trashedNote];
      if (filterType === 'all') return [activeNote];
      return [];
    });
    const emptySpy = vi.spyOn(noteService, 'emptyTrash').mockResolvedValue(undefined);
    const saveSpy = vi.spyOn(noteService, 'saveNote').mockResolvedValue(activeNote);
    const deleteSpy = vi.spyOn(noteService, 'deleteNote').mockResolvedValue(undefined);

    appState.tabs = [
      { id: 't-keep', note_id: 'keep-1', title: 'Keep', content: 'Updated before delete', is_dirty: true, cursor_line: 1, cursor_ch: 1, scroll_top: 0 },
      { id: 't-trash', note_id: 'trash-1', title: 'Trash', content: 'Old', is_dirty: false, cursor_line: 1, cursor_ch: 1, scroll_top: 0 },
    ];
    appState.openNoteRecords = { 'keep-1': activeNote, 'trash-1': trashedNote };
    appState.activeTabId = 't-trash';

    await appState.emptyTrash();
    expect(emptySpy).toHaveBeenCalledTimes(1);
    expect(appState.tabs.some((t) => t.note_id === 'trash-1')).toBe(false);
    expect(appState.openNoteRecords['trash-1']).toBeUndefined();
    expect(appState.tabs.some((t) => t.note_id === 'keep-1')).toBe(true);

    // Dirty active tab is flushed before soft delete
    appState.activeTabId = 't-keep';
    await appState.deleteNote('keep-1', false);
    expect(saveSpy).toHaveBeenCalledWith('keep-1', 'Updated before delete', 'Keep');
    expect(deleteSpy).toHaveBeenCalledWith('keep-1', false);
    expect(appState.tabs.some((t) => t.note_id === 'keep-1')).toBe(false);
    expect(appState.lastSoftDeletedNote?.noteId).toBe('keep-1');
  });

  it('P2-17: empty Scratchpad is excluded from convertScratchToNote and saveTab syncs updated.title', async () => {
    const createSpy = vi.spyOn(noteService, 'createNote');
    appState.createScratchTab('Scratchpad');
    if (appState.activeTab) {
      appState.activeTab.content = '   ';
      appState.activeTab.is_dirty = true;
    }

    await appState.convertScratchToNote();
    await appState.saveActiveNote();
    expect(createSpy).not.toHaveBeenCalled();

    // Persisted note save syncs updated.title from backend
    const savedFromBackend = makeNoteSummary({ id: 'n-sync', title: 'Canonical Server Title' });
    vi.spyOn(noteService, 'saveNote').mockResolvedValue(savedFromBackend);
    vi.spyOn(noteService, 'getNotes').mockResolvedValue([savedFromBackend]);

    appState.tabs = [
      { id: 'tab-sync', note_id: 'n-sync', title: 'Local Title', content: 'Body', is_dirty: true, cursor_line: 1, cursor_ch: 1, scroll_top: 0 },
    ];
    appState.activeTabId = 'tab-sync';
    await appState.saveActiveNote();

    expect(appState.activeTab?.title).toBe('Canonical Server Title');
    expect(appState.activeTab?.is_dirty).toBe(false);
  });

  it('P2-18: createNewNote clears search and switches non-folder filters to all', async () => {
    const created = makeNoteSummary({ id: 'new-note-1', title: 'Untitled Note', folder_id: null });
    const createdDetail = makeNoteDetail({ id: 'new-note-1', title: 'Untitled Note', content: '' });

    vi.spyOn(noteService, 'createNote').mockResolvedValue(created);
    vi.spyOn(noteService, 'readNote').mockResolvedValue(createdDetail);
    vi.spyOn(noteService, 'getNotes').mockResolvedValue([created]);

    appState.searchQuery = 'nonexistent';
    appState.searchResults = [{ note_id: 'x', title: 'x', snippet: 'x', rank: 1 }];
    appState.selectedSmartFolder = 'trash';
    appState.selectedTag = 'work';
    appState.selectedFolderId = null;

    await appState.createNewNote();

    expect(appState.searchQuery).toBe('');
    expect(appState.searchResults).toEqual([]);
    expect(appState.selectedTag).toBeNull();
    expect(appState.selectedSmartFolder).toBe('all');
    expect(appState.activeTab?.note_id).toBe('new-note-1');
  });

  it('P2-14, P2-16, P2-19: init clamps session widths, prunes purged tabs, validates active_tab_id, and flushOnClose saves dirty tabs', async () => {
    const liveNote = makeNoteSummary({ id: 'live-1', title: 'Live Note' });
    vi.spyOn(sessionService, 'getVaultPath').mockResolvedValue('C:\\Vault');
    vi.spyOn(noteService, 'getNotes').mockImplementation(async (_fid, _tag, filterType) => {
      if (filterType === 'all') return [liveNote];
      return [];
    });

    const mockSession: SessionState = {
      tabs: [
        { id: 'tab-live', note_id: 'live-1', title: 'Live Note', content: 'Hi', is_dirty: false, cursor_line: 0, cursor_ch: 0, scroll_top: -5 },
        { id: 'tab-purged', note_id: 'purged-99', title: 'Gone', content: 'Bye', is_dirty: false, cursor_line: 1, cursor_ch: 1, scroll_top: 0 },
      ],
      active_tab_id: 'missing-id',
      sidebar_width: 999,
      note_list_width: 100,
      sidebar_collapsed: false,
      note_list_collapsed: false,
      selected_folder_id: null,
      selected_tag: null,
      selected_smart_folder: 'all',
      theme: 'lavender',
      view_mode: 'list',
      word_wrap: true,
      font_size: 15,
      startup_view: 'all',
      confirm_tag_delete: true,
      confirm_permanent_delete: true,
    };
    vi.spyOn(sessionService, 'getSession').mockResolvedValue(mockSession);

    await appState.init();

    expect(appState.sidebarWidth).toBe(380);
    expect(appState.noteListWidth).toBe(240);
    expect(appState.tabs.map((t) => t.id)).toEqual(['tab-live']);
    expect(appState.activeTabId).toBe('tab-live');
    expect(appState.tabs[0].cursor_line).toBe(1);
    expect(appState.tabs[0].cursor_ch).toBe(1);
    expect(appState.tabs[0].scroll_top).toBe(0);

    // flushOnClose flushes pending dirty edits and persists session
    const saveNoteSpy = vi.spyOn(noteService, 'saveNote').mockResolvedValue(liveNote);
    const saveSessionSpy = vi.spyOn(sessionService, 'saveSession').mockResolvedValue(undefined);
    appState.updateTabContent('Before window close');
    await appState.flushOnClose();

    expect(saveNoteSpy).toHaveBeenCalledWith('live-1', 'Before window close', 'Live Note');
    expect(saveSessionSpy).toHaveBeenCalledTimes(1);
  });

  it('P2-20: updateTabViewport clamps and persists scroll_top, cursor_line, and cursor_ch', () => {
    appState.tabs = [
      { id: 't-vp', note_id: 'n1', title: 'VP', content: 'abc', is_dirty: false, cursor_line: 1, cursor_ch: 1, scroll_top: 0 },
    ];

    appState.updateTabViewport('t-vp', { scroll_top: 142.6, cursor_line: 9, cursor_ch: 14 });
    expect(appState.tabs[0].scroll_top).toBe(143);
    expect(appState.tabs[0].cursor_line).toBe(9);
    expect(appState.tabs[0].cursor_ch).toBe(14);

    appState.updateTabViewport('t-vp', { scroll_top: -25, cursor_line: 0, cursor_ch: -3 });
    expect(appState.tabs[0].scroll_top).toBe(0);
    expect(appState.tabs[0].cursor_line).toBe(1);
    expect(appState.tabs[0].cursor_ch).toBe(1);
  });

  it('P2-21: resolveConfirm delays focus restoration until confirmQueue drains', async () => {
    vi.useFakeTimers();
    const invokerFocus = vi.fn();
    const invokerEl = { isConnected: true, focus: invokerFocus } as unknown as HTMLElement;

    const p1 = appState.confirm({ message: 'First?', invokerElement: invokerEl });
    const p2 = appState.confirm({ message: 'Second?' });

    appState.resolveConfirm(true);
    expect(await p1).toBe(true);
    vi.advanceTimersByTime(60);
    // Queue is still active for p2, so invoker focus must not fire mid-queue
    expect(appState.confirmModalOpen).toBe(true);
    expect(invokerFocus).not.toHaveBeenCalled();

    appState.resolveConfirm(false);
    expect(await p2).toBe(false);
    expect(appState.confirmModalOpen).toBe(false);
  });
});

describe('Phase 2 Stage A Component & CSS Regression Guards (P2-01..P2-22)', () => {
  const sidebarSrc = fs.readFileSync(path.join(PROJECT_ROOT, 'src/lib/components/layout/Sidebar.svelte'), 'utf8');
  const noteListSrc = fs.readFileSync(path.join(PROJECT_ROOT, 'src/lib/components/layout/NoteList.svelte'), 'utf8');
  const editorSrc = fs.readFileSync(path.join(PROJECT_ROOT, 'src/lib/components/layout/Editor.svelte'), 'utf8');
  const toolbarSrc = fs.readFileSync(path.join(PROJECT_ROOT, 'src/lib/components/layout/Toolbar.svelte'), 'utf8');
  const tabBarSrc = fs.readFileSync(path.join(PROJECT_ROOT, 'src/lib/components/layout/TabBar.svelte'), 'utf8');
  const statusBarSrc = fs.readFileSync(path.join(PROJECT_ROOT, 'src/lib/components/layout/StatusBar.svelte'), 'utf8');
  const confirmModalSrc = fs.readFileSync(path.join(PROJECT_ROOT, 'src/lib/components/modals/ConfirmModal.svelte'), 'utf8');
  const pageSrc = fs.readFileSync(path.join(PROJECT_ROOT, 'src/routes/+page.svelte'), 'utf8');
  const titleBarSrc = fs.readFileSync(path.join(PROJECT_ROOT, 'src/lib/components/layout/TitleBar.svelte'), 'utf8');
  const appCssSrc = fs.readFileSync(path.join(PROJECT_ROOT, 'src/app.css'), 'utf8');

  it('P2-01: Sidebar unifies Quick Access, Folders, and Tags row alignment and fixes All Notes counter', () => {
    expect(sidebarSrc).toMatch(/\{appState\.allCount\}/);
    expect(sidebarSrc).not.toMatch(/appState\.allCount\s*\|\|\s*appState\.notes\.length/);
    expect(sidebarSrc).toMatch(/min-w-0 flex-1 truncate text-left">Recently Deleted/);
    const leadingSlots = sidebarSrc.match(/w-4 h-4 shrink-0 flex items-center justify-center/g) ?? [];
    expect(leadingSlots.length).toBeGreaterThanOrEqual(6);
  });

  it('P2-02: Sidebar fixes folder rename overflow, hides trailing actions while editing, adds Space key, and binds onclick on inline creation controls', () => {
    expect(sidebarSrc).not.toMatch(/\bw-28\b/);
    expect(sidebarSrc).toMatch(/flex-1 min-w-0/);
    expect(sidebarSrc).toMatch(/editingFolderId !== folder\.id/);
    expect(sidebarSrc).toMatch(/e\.key === 'Enter' \|\| e\.key === ' '/);
    // Inline creation Cancel, swatches, and Add keep preventDefault on mousedown and execute on onclick
    expect(sidebarSrc).toMatch(/onmousedown=\{\(e\) => e\.preventDefault\(\)\}\s*onclick=\{handleCreateTag\}/);
    expect(sidebarSrc).toMatch(/onmousedown=\{\(e\) => e\.preventDefault\(\)\}\s*onclick=\{\(\) => \{\s*newTagColor = col;/);
  });

  it('P2-03: Sidebar Tag Context Menu uses fixed + ResizeObserver clamping and window Escape focus restore', () => {
    expect(sidebarSrc).toMatch(/use:clampTagMenu/);
    expect(sidebarSrc).toMatch(/new ResizeObserver\(/);
    expect(sidebarSrc).toMatch(/class="fixed w-44/);
    expect(sidebarSrc).toMatch(/<svelte:window[\s\S]*?onkeydown=\{handleWindowKeydown\}/);
    expect(sidebarSrc).toMatch(/closeAllMenus\(true\)/);
  });

  it('P2-04: NoteList header truncates cleanly and replaces hidden select+dummy button with custom Sort menu', () => {
    expect(noteListSrc).toMatch(/panel-header-bar flex items-center justify-between gap-2 min-w-0/);
    expect(noteListSrc).not.toMatch(/opacity-0[^"]*<select|<select[^>]*opacity-0/);
    expect(noteListSrc).toMatch(/aria-haspopup="menu"/);
    expect(noteListSrc).toMatch(/role="menuitemradio"/);
  });

  it('P2-05: NoteList cards truncate tags, clean checklist preview tokens, add trash footer gap, and deduplicate confirm copy', () => {
    expect(noteListSrc).toMatch(/min-w-0 max-w-\[120px\]/);
    expect(noteListSrc).toMatch(/<span class="truncate">#{note\.tags\[0\]\}<\/span>/);
    expect(noteListSrc).toMatch(/\\\[ \\\]/);
    expect(noteListSrc).toMatch(/\\\[\[xX\]\\\]/);
    expect(noteListSrc).not.toMatch(/This cannot be undone\./);
    expect(appCssSrc).toMatch(/\.trash-summary-footer\s*\{[^}]*gap:\s*8px;/);
  });

  it('P2-06: Editor removes hardcoded 500px min-height in favor of flex-fill', () => {
    expect(editorSrc).not.toMatch(/min-h-\[500px\]/);
    expect(editorSrc).toMatch(/flex-1 min-h-0 flex flex-col/);
    expect(appCssSrc).toMatch(/\.editor-content-container \.ProseMirror\s*\{[^}]*flex:\s*1 1 auto;[^}]*min-height:\s*100%;/);
    expect(appCssSrc).not.toMatch(/\.editor-content-container \.ProseMirror\s*\{[^}]*min-height:\s*500px;/);
  });

  it('P2-07: Editor metadata spacing removes 18px override and omits false Personal folder fallback', () => {
    expect(appCssSrc).not.toMatch(/\.note-metadata-line\s*\{[^}]*margin-bottom:\s*18px;/);
    expect(editorSrc).not.toMatch(/\?\?\s*['"]Personal['"]/);
    expect(editorSrc).toMatch(/\{#if meta\.folder\}/);
  });

  it('P2-08: Editor, Toolbar, and +page Ctrl+Shift+P resolve active note from openNoteRecords', () => {
    expect(editorSrc).toMatch(/appState\.activeNoteRecord\s*\?\?\s*appState\.getNoteRecord/);
    expect(toolbarSrc).toMatch(/appState\.activeNoteRecord\s*\?\?\s*appState\.getNoteRecord/);
    expect(pageSrc).toMatch(/appState\.activeNoteRecord\s*\?\?\s*appState\.getNoteRecord/);
  });

  it('P2-09: Editor constrains no-wrap images, allows table horizontal scroll, and avoids double <=820px padding', () => {
    expect(appCssSrc).toMatch(/\.editor-no-wrap \.ProseMirror img\s*\{[^}]*width:\s*auto;[^}]*max-width:\s*100%;/);
    expect(appCssSrc).toMatch(/\.ProseMirror \.tableWrapper[\s\S]*?overflow-x:\s*auto;/);
    const media820 = appCssSrc.match(/@media \(max-width: 820px\)\s*\{([\s\S]*?)\n\}/)?.[1] ?? '';
    expect(media820).not.toMatch(/\.editor-page-container/);
  });

  it('P2-10: TabBar focus ring uses negative offset, ResizeObserver scrolls active tab, and keyboard nav works', () => {
    expect(appCssSrc).toMatch(/\.editor-panel \[role="tab"\]:focus-visible\s*\{[^}]*outline-offset:\s*-2px;/);
    expect(appCssSrc).toMatch(/@container \(max-width: 539\.98px\)[\s\S]*?\.editor-panel \[role="tablist"\] > \*\s*\{[^}]*min-width:\s*96px;/);
    expect(appCssSrc).toMatch(/@container \(max-width: 539\.98px\)[\s\S]*?\.editor-panel \[role="tablist"\] > \*\s*\{[^}]*max-width:\s*min\(200px,\s*100%\);/);
    expect(tabBarSrc).toMatch(/role="tablist"/);
    expect(tabBarSrc).toMatch(/scrollIntoView\(\{\s*behavior,\s*block:\s*'nearest',\s*inline:\s*'nearest'\s*\}\)/);
    expect(tabBarSrc).toMatch(/ArrowRight/);
    expect(tabBarSrc).toMatch(/ArrowLeft/);
    expect(tabBarSrc).toMatch(/group-focus-within:opacity-70/);
  });

  it('P2-11 & P2-13: StatusBar syncs save badge and uses @container breakpoints without orphaned separators', () => {
    expect(statusBarSrc).toMatch(/appState\.activeTab\.is_dirty/);
    expect(statusBarSrc).toMatch(/statusbar-word-separator/);
    expect(statusBarSrc).toMatch(/whitespace-nowrap shrink-0/);
    expect(appCssSrc).toMatch(/\.editor-panel\s*\{[^}]*container-type:\s*inline-size;/);
    expect(appCssSrc).not.toMatch(/@media \(max-width: 900px\)/);
    expect(appCssSrc).toMatch(/@container \(max-width: 399\.98px\)[\s\S]*?\.statusbar-word-separator/);
  });

  it('P2-12 & Gate 3: Toolbar adds scroll edge-fade signifiers, compact narrow select, and removes duplicate WrapText', () => {
    expect(toolbarSrc).toMatch(/linear-gradient\(to right, var\(--bg-toolbar\), transparent\)/);
    expect(toolbarSrc).toMatch(/linear-gradient\(to left, var\(--bg-toolbar\), transparent\)/);
    expect(toolbarSrc).toMatch(/max-w-\[92px\]/);
    expect(toolbarSrc).not.toMatch(/WrapText/);
  });

  it('P2-14 & P2-19: +page.svelte measures live splitters, cleans up listeners, supports keyboard resize, and flushes on close', () => {
    expect(appCssSrc).toMatch(/@media \(max-width: 1100px\)[\s\S]*?--notelist-min-width:\s*240px;/);
    expect(pageSrc).toMatch(/getBoundingClientRect\(\)/);
    expect(pageSrc).toMatch(/tabindex="0"/);
    expect(pageSrc).toMatch(/ArrowLeft/);
    expect(pageSrc).toMatch(/ArrowRight/);
    expect(pageSrc).toMatch(/beforeunload/);
    expect(pageSrc).toMatch(/flushOnClose/);
    expect(titleBarSrc).toMatch(/flushOnClose/);
  });

  it('P2-15 & P2-20: Editor removes 300ms internal lock, adds loadGeneration, and captures/restores viewport', () => {
    expect(editorSrc).not.toMatch(/setTimeout\(\(\)\s*=>\s*\{\s*isInternalUpdate\s*=\s*false/);
    expect(editorSrc).toMatch(/loadGeneration/);
    expect(editorSrc).toMatch(/updateTabViewport/);
    expect(editorSrc).toMatch(/setTextSelection/);
    expect(editorSrc).toMatch(/handleEditorClick[\s\S]*?data-note-title/);
  });

  it('P2-21: ConfirmModal tracks confirmOptions in $effect with cleanup and NoteList captures invoker before closing menu', () => {
    expect(confirmModalSrc).toMatch(/const opts = appState\.confirmOptions;/);
    expect(confirmModalSrc).toMatch(/return \(\) => clearTimeout\(timer\);/);
    expect(noteListSrc).toMatch(/const invokerEl = contextMenuTriggerEl;\s*closeContextMenu\(\);/);
  });
});
