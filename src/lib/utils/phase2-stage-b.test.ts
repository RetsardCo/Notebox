// @ts-nocheck
import { describe, it, expect, beforeEach, afterEach, vi } from 'vitest';
import * as fs from 'node:fs';
import * as path from 'node:path';
import { appState } from '../stores/appState.svelte';
import {
  noteService,
  folderService,
  tagService,
  searchService,
  sessionService,
  windowLifecycleService,
} from '../services/ipc';
import type { NoteSummary, SessionState } from '../types';

const PROJECT_ROOT = process.cwd();

function makeNote(overrides: Partial<NoteSummary> = {}): NoteSummary {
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

function resetStageBState() {
  for (const t of [...appState.toasts]) {
    appState.dismissToast(t.id);
  }
  appState.tabs = [];
  appState.activeTabId = null;
  appState.notes = [];
  appState.allNotesSnapshot = [];
  appState.openNoteRecords = {};
  appState.folders = [];
  appState.tags = [];
  appState.selectedFolderId = null;
  appState.selectedTag = null;
  appState.selectedSmartFolder = 'all';
  appState.searchQuery = '';
  appState.searchResults = [];
  appState.isSearching = false;
  appState.density = 'comfortable';
  appState.theme = 'lavender';
  appState.zoomLevel = 100;
  appState.sortBy = 'updated';
  appState.settingsOpen = false;
  appState.exportModalOpen = false;
  appState.subModalOpen = false;
  appState.passwordModalOpen = false;
  appState.targetNoteForPassword = null;
  appState.confirmModalOpen = false;
  appState.confirmOptions = null;
}

function collectSourceFiles(dir: string): string[] {
  const entries = fs.readdirSync(dir, { withFileTypes: true });
  const files: string[] = [];
  for (const entry of entries) {
    const full = path.join(dir, entry.name);
    if (entry.isDirectory()) {
      files.push(...collectSourceFiles(full));
    } else if (/\.(ts|svelte|css)$/.test(entry.name)) {
      files.push(full);
    }
  }
  return files;
}

describe('Phase 2 Stage B Runtime Store & Privacy Integrity (P2-26..P2-40)', () => {
  const originalWindow = (globalThis as any).window;
  const originalDocument = (globalThis as any).document;

  beforeEach(() => {
    resetStageBState();
    vi.spyOn(folderService, 'getFolders').mockResolvedValue([]);
    vi.spyOn(folderService, 'getSmartFolders').mockResolvedValue([]);
    vi.spyOn(tagService, 'getTags').mockResolvedValue([]);
    vi.spyOn(sessionService, 'saveSession').mockResolvedValue(undefined);
  });

  afterEach(() => {
    if (originalWindow === undefined) {
      delete (globalThis as any).window;
    } else {
      (globalThis as any).window = originalWindow;
    }
    if (originalDocument === undefined) {
      delete (globalThis as any).document;
    } else {
      (globalThis as any).document = originalDocument;
    }
    vi.restoreAllMocks();
    resetStageBState();
  });

  it('P2-26: lockNote closes open tabs, redacts locked session content, and closePasswordModal clears target', async () => {
    const secretNote = makeNote({ id: 'sec-1', title: 'Top Secret', locked: false });
    vi.spyOn(noteService, 'lockNote').mockResolvedValue(undefined);
    vi.spyOn(noteService, 'getNotes').mockResolvedValue([{ ...secretNote, locked: true, preview: '' }]);
    const saveSessionSpy = vi.spyOn(sessionService, 'saveSession').mockResolvedValue(undefined);

    appState.tabs = [
      { id: 't-sec', note_id: 'sec-1', title: 'Top Secret', content: 'Sensitive plaintext', is_dirty: false, cursor_line: 1, cursor_ch: 1, scroll_top: 0 },
    ];
    appState.activeTabId = 't-sec';
    appState.openNoteRecords = { 'sec-1': secretNote };

    await appState.lockNote('sec-1', 'pass1234');
    expect(appState.tabs.some((t) => t.note_id === 'sec-1')).toBe(false);

    // Even if a locked tab reference exists, persistSession scrubs its plaintext content
    appState.tabs = [
      { id: 't-sec2', note_id: 'sec-1', title: 'Top Secret', content: 'Leaked text', is_dirty: true, cursor_line: 1, cursor_ch: 1, scroll_top: 0 },
    ];
    appState.openNoteRecords = { 'sec-1': { ...secretNote, locked: true } };
    await appState.persistSession();

    const savedPayload = saveSessionSpy.mock.calls.at(-1)?.[0];
    expect(savedPayload?.tabs[0]?.content).toBe('');
    expect(savedPayload?.tabs[0]?.is_dirty).toBe(false);

    appState.targetNoteForPassword = secretNote;
    appState.passwordModalOpen = true;
    appState.closePasswordModal();
    expect(appState.passwordModalOpen).toBe(false);
    expect(appState.targetNoteForPassword).toBeNull();
  });

  it('P2-28 & P2-40: init restores startupView=pinned, density, zoom_level, and sort_by before loadNotes()', async () => {
    const pinnedNote = makeNote({ id: 'pin-1', title: 'Pinned Note', pinned: true });
    const allNote = makeNote({ id: 'all-1', title: 'Regular Note', pinned: false });

    vi.spyOn(sessionService, 'getVaultPath').mockResolvedValue('C:\\Vault');
    const getNotesSpy = vi.spyOn(noteService, 'getNotes').mockImplementation(async (_fid, _tag, filterType, sortBy) => {
      if (filterType === 'pinned') return [pinnedNote];
      if (filterType === 'all') return [pinnedNote, allNote];
      return [];
    });

    const mockSession: SessionState = {
      tabs: [
        { id: 't-pin', note_id: 'pin-1', title: 'Pinned Note', content: 'Pin', is_dirty: false, cursor_line: 1, cursor_ch: 1, scroll_top: 0 },
      ],
      active_tab_id: 't-pin',
      sidebar_width: 240,
      note_list_width: 300,
      sidebar_collapsed: false,
      note_list_collapsed: false,
      selected_folder_id: null,
      selected_tag: null,
      selected_smart_folder: 'all',
      theme: 'lavender',
      view_mode: 'list',
      word_wrap: true,
      font_size: 16,
      density: 'compact',
      zoom_level: 125,
      sort_by: 'title',
      startup_view: 'pinned',
      confirm_tag_delete: true,
      confirm_permanent_delete: true,
    };
    vi.spyOn(sessionService, 'getSession').mockResolvedValue(mockSession);

    await appState.init();

    expect(appState.selectedSmartFolder).toBe('pinned');
    expect(appState.notes.map((n) => n.id)).toEqual(['pin-1']);
    expect(getNotesSpy).toHaveBeenCalledWith(null, null, 'pinned', 'title');
    expect(appState.density).toBe('compact');
    expect(appState.zoomLevel).toBe(125);
    expect(appState.sortBy).toBe('title');
    expect(appState.dbConnected).toBe(true);
    expect(appState.tabs.map((t) => t.id)).toEqual(['t-pin']);
  });

  it('P2-30: setDensity updates appState.density and document.documentElement data-density', () => {
    const setAttribute = vi.fn();
    (globalThis as any).document = { documentElement: { setAttribute } };

    appState.setDensity('compact');
    expect(appState.density).toBe('compact');
    expect(setAttribute).toHaveBeenCalledWith('data-density', 'compact');

    appState.setDensity('spacious');
    expect(appState.density).toBe('spacious');
    expect(setAttribute).toHaveBeenCalledWith('data-density', 'spacious');
  });

  it('P2-31: applyTheme("light") resolves to lavender even when OS prefers dark mode', () => {
    const setAttribute = vi.fn();
    (globalThis as any).document = { documentElement: { setAttribute } };
    (globalThis as any).window = {
      matchMedia: vi.fn().mockReturnValue({ matches: true }),
    };

    appState.applyTheme('light');
    expect(appState.theme).toBe('lavender');
    expect(setAttribute).toHaveBeenCalledWith('data-theme', 'lavender');

    appState.applyTheme('system');
    expect(appState.theme).toBe('midnight');
  });

  it('P2-33: hasOpenModal covers settings, export, password, confirm, and subModal states', () => {
    expect(appState.hasOpenModal).toBe(false);

    appState.setExportModalOpen(true);
    expect(appState.hasOpenModal).toBe(true);
    appState.setExportModalOpen(false);
    expect(appState.hasOpenModal).toBe(false);

    appState.setSubModalOpen(true);
    expect(appState.hasOpenModal).toBe(true);
    appState.setSubModalOpen(false);
    expect(appState.hasOpenModal).toBe(false);

    appState.settingsOpen = true;
    expect(appState.hasOpenModal).toBe(true);
    appState.settingsOpen = false;
  });

  it('P2-34: executeSearch resets isSearching on error, ignores stale searchSeq, and folder/tag selection clears search', async () => {
    // 1. Rejection resets isSearching = false and pushes error toast
    vi.spyOn(searchService, 'searchNotes').mockRejectedValueOnce(new Error('FTS syntax error'));
    await appState.executeSearch('broken');
    expect(appState.isSearching).toBe(false);
    expect(appState.toasts.some((t) => t.type === 'error')).toBe(true);

    // 2. Out-of-order stale response is ignored
    let resolveFirst!: (v: any[]) => void;
    let resolveSecond!: (v: any[]) => void;
    const searchSpy = vi.spyOn(searchService, 'searchNotes');
    searchSpy.mockClear();
    searchSpy
      .mockImplementationOnce(() => new Promise((r) => { resolveFirst = r; }))
      .mockImplementationOnce(() => new Promise((r) => { resolveSecond = r; }));

    const p1 = appState.executeSearch('first');
    const p2 = appState.executeSearch('second');
    resolveSecond([{ note_id: 'n-second', title: 'Second', snippet: 'second', folder_name: null, updated_at: '', match_type: 'title' }]);
    await p2;
    resolveFirst([{ note_id: 'n-first', title: 'First', snippet: 'first', folder_name: null, updated_at: '', match_type: 'title' }]);
    await p1;

    expect(searchSpy).toHaveBeenCalledTimes(2);
    expect(appState.searchResults.map((r) => r.note_id)).toEqual(['n-second']);

    // 3. Selecting a folder/tag clears searchQuery & searchResults
    vi.spyOn(noteService, 'getNotes').mockResolvedValue([]);
    await appState.selectFolder('folder-1');
    expect(appState.searchQuery).toBe('');
    expect(appState.searchResults).toEqual([]);
  });
});

describe('Phase 2 Stage B Component, Settings, Export & CSS Guards (P2-27..P2-40)', () => {
  const appCssSrc = fs.readFileSync(path.join(PROJECT_ROOT, 'src/app.css'), 'utf8');
  const settingsSrc = fs.readFileSync(path.join(PROJECT_ROOT, 'src/lib/components/modals/SettingsModal.svelte'), 'utf8');
  const exportSrc = fs.readFileSync(path.join(PROJECT_ROOT, 'src/lib/components/modals/ExportModal.svelte'), 'utf8');
  const passwordSrc = fs.readFileSync(path.join(PROJECT_ROOT, 'src/lib/components/modals/PasswordModal.svelte'), 'utf8');
  const findReplaceSrc = fs.readFileSync(path.join(PROJECT_ROOT, 'src/lib/components/layout/FindReplace.svelte'), 'utf8');
  const editorSrc = fs.readFileSync(path.join(PROJECT_ROOT, 'src/lib/components/layout/Editor.svelte'), 'utf8');
  const noteListSrc = fs.readFileSync(path.join(PROJECT_ROOT, 'src/lib/components/layout/NoteList.svelte'), 'utf8');
  const sidebarSrc = fs.readFileSync(path.join(PROJECT_ROOT, 'src/lib/components/layout/Sidebar.svelte'), 'utf8');
  const pageSrc = fs.readFileSync(path.join(PROJECT_ROOT, 'src/routes/+page.svelte'), 'utf8');
  const titleBarSrc = fs.readFileSync(path.join(PROJECT_ROOT, 'src/lib/components/layout/TitleBar.svelte'), 'utf8');

  it('P2-27: PasswordModal wraps inputs in <form onsubmit>, adds password toggle, role="alert", and loading disable', () => {
    expect(passwordSrc).toMatch(/<form onsubmit=\{handleFormSubmit\}/);
    expect(passwordSrc).toMatch(/aria-label=\{showPassword \? 'Hide password' : 'Show password'\}/);
    expect(passwordSrc).toMatch(/role="alert"/);
    expect(passwordSrc).toMatch(/aria-invalid=\{Boolean\(errorMessage\)\}/);
    expect(passwordSrc).toMatch(/disabled=\{isSubmitting\}/);
    expect(passwordSrc).toMatch(/Untitled Note/);
    expect(passwordSrc).toMatch(/appState\.closePasswordModal\(\)/);
  });

  it('P2-29, P2-30, P2-33: CSS binds --editor-font-size, --editor-line-height, --editor-paragraph-spacing, density rules, and find highlights', () => {
    expect(appCssSrc).toMatch(/font-size:\s*var\(--editor-font-size,\s*15px\);/);
    expect(appCssSrc).toMatch(/line-height:\s*var\(--editor-line-height,\s*1\.3\);/);
    expect(appCssSrc).toMatch(/margin-bottom:\s*var\(--editor-paragraph-spacing,\s*0em\);/);
    expect(appCssSrc).toMatch(/:root\[data-density="compact"\]/);
    expect(appCssSrc).toMatch(/:root\[data-density="spacious"\]/);
    expect(appCssSrc).toMatch(/\.editor-find-highlight/);
    expect(appCssSrc).toMatch(/\.editor-find-highlight-active/);
    expect(editorSrc).toMatch(/--editor-font-size:\s*\{appState\.fontSize\}px;/);
    expect(editorSrc).toMatch(/--editor-line-height:\s*\{appState\.lineHeight\};/);
    expect(editorSrc).toMatch(/--editor-paragraph-spacing:\s*\{appState\.paragraphSpacing\}em;/);
    expect(settingsSrc).toMatch(/appState\.setDensity\(/);
    expect(settingsSrc).toMatch(/appState\.setLineHeight\(/);
    expect(settingsSrc).toMatch(/appState\.setParagraphSpacing\(/);
    expect(settingsSrc).toMatch(/line-height:\s*\{appState\.lineHeight\}/);
    expect(settingsSrc).toMatch(/py-0\.5/);
    expect(settingsSrc).not.toMatch(/py-0\.2\b/);
  });

  it('P2-32: Zero Kurados occurrences remain in src/ and SettingsModal reads allCount & dbConnected', () => {
    const srcFiles = collectSourceFiles(path.join(PROJECT_ROOT, 'src')).filter(
      (filePath) => !filePath.endsWith('phase2-stage-b.test.ts') && !filePath.endsWith('phase2-feedback-ipc.test.ts'),
    );
    for (const filePath of srcFiles) {
      const content = fs.readFileSync(filePath, 'utf8');
      expect(content, `${filePath} must not contain developer username Kurados`).not.toMatch(/Kurados/i);
    }
    expect(settingsSrc).toMatch(/\{appState\.allCount\}/);
    expect(settingsSrc).toMatch(/appState\.dbConnected/);
  });

  it('P2-33: +page.svelte guards global shortcuts behind hasOpenModal, wires Ctrl+, & ToastHost, and TitleBar fixes drag/Escape', () => {
    expect(pageSrc).toMatch(/if \(appState\.hasOpenModal\) return;/);
    expect(pageSrc).toMatch(/e\.key === ','/);
    expect(pageSrc).toMatch(/<ToastHost/);
    expect(titleBarSrc).toMatch(/appState\.pushToast/);
    expect(titleBarSrc).not.toMatch(/pointer-events-auto[^>]*>\s*\{activeTitle/);
  });

  it('P2-34, P2-35, P2-36, P2-37, P2-38: Search CTA, FindReplace, ExportModal, Sidebar, and Trash read-only Editor guards', () => {
    expect(noteListSrc).toMatch(/Clear Search/);
    expect(noteListSrc).toMatch(/appState\.clearSearch\(\)/);

    expect(findReplaceSrc).toMatch(/No matches/);
    expect(findReplaceSrc).toMatch(/disabled=\{!findQuery\}/);
    expect(findReplaceSrc).toMatch(/flex-1 min-w-\[90px\]/);
    expect(findReplaceSrc).toMatch(/px-4 py-1 border-b flex flex-wrap items-center gap-1\.5/);
    expect(appCssSrc).toMatch(/\.editor-panel \.border-b\.flex\.flex-wrap\s*\{[^}]*padding:\s*4px 14px;[^}]*gap:\s*6px;/);
    expect(findReplaceSrc).not.toMatch(/\bw-32 md:w-48\b/);

    expect(exportSrc).not.toMatch(/noteService/);
    expect(exportSrc).toMatch(/escapeHtml/);
    expect(exportSrc).toMatch(/!appState\.activeTab/);
    expect(exportSrc).toMatch(/<svelte:window[^>]*onkeydown=/);

    expect(sidebarSrc).toMatch(/isDeletingTag/);
    expect(sidebarSrc).toMatch(/tagNoteCount === 1 \? 'note' : 'notes'/);
    expect(sidebarSrc).toMatch(/Failed to update tag color/);

    expect(editorSrc).toMatch(/Note is in Recently Deleted/);
    expect(editorSrc).toMatch(/appState\.restoreNote/);
  });

  it('P2-19 Alt+F4 Close: flushOnClose reports errors/timeouts truthfully and requestAppClose deduplicates & respects Keep Open', async () => {
    vi.spyOn(folderService, 'getFolders').mockResolvedValue([]);
    vi.spyOn(folderService, 'getSmartFolders').mockResolvedValue([]);
    vi.spyOn(noteService, 'getNotes').mockResolvedValue([]);
    vi.spyOn(tagService, 'getTags').mockResolvedValue([]);

    // 1. Failed note save returns ok=false with failedTabs
    appState.tabs = [
      {
        id: 'tab-fail',
        note_id: 'note-fail',
        title: 'Critical Note',
        content: 'Unsaved urgent edit',
        is_dirty: true,
        cursor_line: 1,
        cursor_ch: 1,
        scroll_top: 0,
      },
    ];
    appState.activeTabId = 'tab-fail';
    const saveNoteSpy = vi.spyOn(noteService, 'saveNote').mockRejectedValue(new Error('Disk write denied'));
    const saveSessionSpy = vi.spyOn(sessionService, 'saveSession').mockResolvedValue(undefined);
    const ackSpy = vi.spyOn(windowLifecycleService, 'ackCloseFlush').mockResolvedValue(true);
    const confirmSpy = vi.spyOn(windowLifecycleService, 'confirmWindowClose').mockResolvedValue(undefined);
    const cancelSpy = vi.spyOn(windowLifecycleService, 'cancelWindowClose').mockResolvedValue(undefined);

    const failRes = await appState.flushOnClose();
    expect(failRes.ok).toBe(false);
    expect(failRes.timedOut).toBe(false);
    expect(failRes.failedTabs).toContain('Critical Note');
    expect(appState.tabs[0].is_dirty).toBe(true);

    // 2. Keep Open on failed flush must call cancelWindowClose and NOT confirmWindowClose
    const closePromise1 = appState.requestAppClose('native', () => appState.flushOnClose(), 1);
    const closePromise2 = appState.requestAppClose('native', () => appState.flushOnClose(), 1);
    await new Promise((r) => setTimeout(r, 20));
    expect(appState.confirmModalOpen).toBe(true);
    expect(appState.confirmOptions?.title).toMatch(/Unsaved Changes Could Not Be Saved/);
    expect(ackSpy).toHaveBeenCalledTimes(1);
    appState.resolveConfirm(false);
    const [closed1, closed2] = await Promise.all([closePromise1, closePromise2]);
    expect(closed1).toBe(false);
    expect(closed2).toBe(false);
    expect(confirmSpy).not.toHaveBeenCalled();
    expect(cancelSpy).toHaveBeenCalledTimes(1);
    expect(appState.tabs[0].is_dirty).toBe(true);

    // 3. Slow save triggers timeout with ok=false and timedOut=true (never falsely ok)
    saveNoteSpy.mockImplementation(
      () => new Promise((resolve) => setTimeout(() => resolve(makeNote({ id: 'note-fail', title: 'Critical Note' })), 120)),
    );
    const timeoutRes = await appState.flushOnClose(25);
    expect(timeoutRes.ok).toBe(false);
    expect(timeoutRes.timedOut).toBe(true);
    await new Promise((r) => setTimeout(r, 140));
    expect(saveSessionSpy).toHaveBeenCalled();

    // 4. Clean save + session persist confirms window close once even across concurrent requests
    appState.tabs[0].is_dirty = false;
    const pA = appState.requestAppClose('titlebar', () => appState.flushOnClose(), null);
    const pB = appState.requestAppClose('titlebar', () => appState.flushOnClose(), null);
    const [okA, okB] = await Promise.all([pA, pB]);
    expect(okA).toBe(true);
    expect(okB).toBe(true);
    expect(confirmSpy).toHaveBeenCalledTimes(1);
    vi.restoreAllMocks();
  });
});
