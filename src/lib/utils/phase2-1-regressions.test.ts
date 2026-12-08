// @ts-nocheck
import { describe, it, expect, beforeEach, afterEach, vi } from 'vitest';
import * as fs from 'node:fs';
import * as path from 'node:path';
import {
  appState,
  DEFAULT_LINE_HEIGHT,
  DEFAULT_PARAGRAPH_SPACING,
  clampLineHeight,
  clampParagraphSpacing,
} from '../stores/appState.svelte';
import {
  noteService,
  folderService,
  tagService,
  sessionService,
} from '../services/ipc';
import type { BootstrapPayload, NoteSummary, NoteDetail, SessionState } from '../types';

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

function makeNoteDetail(overrides: Partial<NoteDetail> = {}): NoteDetail {
  const base = makeNote(overrides);
  return {
    ...base,
    content: overrides.content ?? '1. First item\n2. Second item',
  };
}

function resetStore() {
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
  appState.smartFolders = [];
  appState.selectedFolderId = null;
  appState.selectedTag = null;
  appState.selectedSmartFolder = 'all';
  appState.theme = 'lavender';
  appState.density = 'comfortable';
  appState.fontSize = 15;
  appState.lineHeight = DEFAULT_LINE_HEIGHT;
  appState.paragraphSpacing = DEFAULT_PARAGRAPH_SPACING;
  appState.saveStatus = 'saved';
  appState.vaultPath = '';
  appState.dbConnected = false;
  appState.allCount = 0;
  appState.pinnedCount = 0;
  appState.checklistCount = 0;
  appState.trashCount = 0;
}

describe('Phase 2.1 Startup Performance & Integrity Regressions (RC-1..RC-4)', () => {
  const originalWindow = (globalThis as any).window;
  const originalDocument = (globalThis as any).document;

  beforeEach(() => {
    resetStore();
  });

  afterEach(() => {
    vi.useRealTimers();
    vi.restoreAllMocks();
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
    resetStore();
  });

  it('RC-1: Native window starts hidden, pre-paint theme script exists in app.html, and +page reveals after init', () => {
    const tauriConf = JSON.parse(
      fs.readFileSync(path.join(PROJECT_ROOT, 'src-tauri/tauri.conf.json'), 'utf8'),
    );
    expect(tauriConf.app.windows[0].visible).toBe(false);

    const appHtml = fs.readFileSync(path.join(PROJECT_ROOT, 'src/app.html'), 'utf8');
    expect(appHtml).toContain("localStorage.getItem('notebox:theme')");
    expect(appHtml).toContain("setAttribute('data-theme'");
    expect(appHtml).toContain('#0b1510');
    expect(appHtml).toContain('#ede5d8');

    const pageSrc = fs.readFileSync(path.join(PROJECT_ROOT, 'src/routes/+page.svelte'), 'utf8');
    expect(pageSrc).toMatch(/appState\.init\(\)\.finally\(revealMainWindow\)/);
    expect(pageSrc).toMatch(/windowLifecycleService\.showMainWindow\(\)/);
  });

  it('RC-1: applyTheme and applyDensity cache resolved settings in window.localStorage', () => {
    const store = new Map<string, string>();
    const setAttribute = vi.fn();
    const removeAttribute = vi.fn();
    const removeProperty = vi.fn();
    (globalThis as any).document = {
      documentElement: {
        setAttribute,
        removeAttribute,
        style: { removeProperty },
      },
    };
    (globalThis as any).window = {
      localStorage: {
        setItem: (k: string, v: string) => store.set(k, v),
        getItem: (k: string) => store.get(k) ?? null,
      },
    };

    appState.applyTheme('forest');
    appState.applyDensity('compact');

    expect(setAttribute).toHaveBeenCalledWith('data-theme', 'forest');
    expect(removeAttribute).toHaveBeenCalledWith('data-theme-pending');
    expect(setAttribute).toHaveBeenCalledWith('data-density', 'compact');
    expect(removeProperty).toHaveBeenCalledWith('background-color');
    expect(store.get('notebox:theme')).toBe('forest');
    expect(store.get('notebox:density')).toBe('compact');
  });

  it('RC-3: Single-IPC bootstrap_app hydrates entire workspace without redundant IPCs or unintended saves', async () => {
    const welcomeContent = [
      '1. **First Item**',
      '   - Nested bullet A',
      '2. **Second Item**',
      '',
      '- [x] Task done',
    ].join('\n');

    const n1 = makeNote({ id: 'n-welcome', title: 'Welcome to Notebox', pinned: true, has_checklist: true, tags: ['welcome'] });
    const n2 = makeNote({ id: 'n-work', title: 'Work Spec', folder_id: 'f-work', folder_name: 'Work', tags: ['work'] });
    const nTrash = makeNote({ id: 'n-trash', title: 'Deleted Note', is_trash: true });

    const session: SessionState = {
      tabs: [
        {
          id: 'tab-welcome',
          note_id: 'n-welcome',
          title: 'Welcome to Notebox',
          content: welcomeContent,
          is_dirty: false,
          cursor_line: 2,
          cursor_ch: 5,
          scroll_top: 120,
        },
      ],
      active_tab_id: 'tab-welcome',
      sidebar_width: 250,
      note_list_width: 310,
      sidebar_collapsed: false,
      note_list_collapsed: false,
      selected_folder_id: null,
      selected_tag: null,
      selected_smart_folder: 'all',
      theme: 'forest',
      view_mode: 'list',
      word_wrap: true,
      font_size: 16,
      line_height: 1.25,
      paragraph_spacing: 0.25,
      density: 'compact',
      zoom_level: 100,
      sort_by: 'updated',
      startup_view: 'all',
      confirm_tag_delete: true,
      confirm_permanent_delete: true,
    };

    const payload: BootstrapPayload = {
      vault_path: 'C:\\Temp\\DisposableVault',
      folders: [{ id: 'f-work', name: 'Work', parent_id: null, icon: '💼', sort_order: 1, note_count: 1, created_at: '2026-01-01T00:00:00Z' }],
      tags: [{ id: 't-work', name: 'work', color: '#3b82f6', note_count: 1 }],
      session,
      session_error: null,
      all_notes: [n1, n2],
      trash_notes: [nTrash],
      initial_note: null,
    };

    const bootstrapSpy = vi.spyOn(sessionService, 'bootstrapApp').mockResolvedValue(payload);
    const getVaultSpy = vi.spyOn(sessionService, 'getVaultPath');
    const getSessionSpy = vi.spyOn(sessionService, 'getSession');
    const getFoldersSpy = vi.spyOn(folderService, 'getFolders');
    const getSmartFoldersSpy = vi.spyOn(folderService, 'getSmartFolders');
    const getTagsSpy = vi.spyOn(tagService, 'getTags');
    const getNotesSpy = vi.spyOn(noteService, 'getNotes');
    const readNoteSpy = vi.spyOn(noteService, 'readNote');
    const saveNoteSpy = vi.spyOn(noteService, 'saveNote');

    await appState.init();

    expect(bootstrapSpy).toHaveBeenCalledTimes(1);
    expect(getVaultSpy).not.toHaveBeenCalled();
    expect(getSessionSpy).not.toHaveBeenCalled();
    expect(getFoldersSpy).not.toHaveBeenCalled();
    expect(getSmartFoldersSpy).not.toHaveBeenCalled();
    expect(getTagsSpy).not.toHaveBeenCalled();
    expect(getNotesSpy).not.toHaveBeenCalled();
    expect(readNoteSpy).not.toHaveBeenCalled();
    expect(saveNoteSpy).not.toHaveBeenCalled();

    expect(appState.vaultPath).toBe('C:\\Temp\\DisposableVault');
    expect(appState.dbConnected).toBe(true);
    expect(appState.theme).toBe('forest');
    expect(appState.density).toBe('compact');
    expect(appState.lineHeight).toBe(1.25);
    expect(appState.paragraphSpacing).toBe(0.25);
    expect(appState.allCount).toBe(2);
    expect(appState.pinnedCount).toBe(1);
    expect(appState.checklistCount).toBe(1);
    expect(appState.trashCount).toBe(1);
    expect(appState.notes.map((n) => n.id)).toEqual(['n-welcome', 'n-work']);
    expect(appState.activeTab?.content).toBe(welcomeContent);
    expect(appState.activeTab?.is_dirty).toBe(false);
    expect(appState.saveStatus).toBe('saved');
  });

  it('RC-3: First-ever launch uses bootstrap.initial_note without extra read_note or save_note IPC', async () => {
    const welcomeDetail = makeNoteDetail({
      id: 'n-welcome',
      title: 'Welcome to Notebox',
      pinned: true,
      has_checklist: true,
      content: '1. Numbered item\n   - Nested bullet\n2. Second numbered item',
    });

    vi.spyOn(sessionService, 'bootstrapApp').mockResolvedValue({
      vault_path: 'C:\\Temp\\NewVault',
      folders: [],
      tags: [],
      session: null,
      session_error: null,
      all_notes: [welcomeDetail],
      trash_notes: [],
      initial_note: welcomeDetail,
    });
    const readSpy = vi.spyOn(noteService, 'readNote');
    const saveSpy = vi.spyOn(noteService, 'saveNote');

    await appState.init();

    expect(readSpy).not.toHaveBeenCalled();
    expect(saveSpy).not.toHaveBeenCalled();
    expect(appState.tabs).toHaveLength(1);
    expect(appState.activeTab?.note_id).toBe('n-welcome');
    expect(appState.activeTab?.content).toBe(welcomeDetail.content);
    expect(appState.activeTab?.is_dirty).toBe(false);
    expect(appState.saveStatus).toBe('saved');
  });

  it('RC-3: Fallback init skips dead getSmartFolders and deduplicates loadCounts note queries', async () => {
    const pinned = makeNote({ id: 'n1', pinned: true, has_checklist: true });
    const plain = makeNote({ id: 'n2', pinned: false, has_checklist: false });
    const trashed = makeNote({ id: 'n3', is_trash: true });

    vi.spyOn(sessionService, 'bootstrapApp').mockResolvedValue(null);
    vi.spyOn(sessionService, 'getVaultPath').mockResolvedValue('C:\\Temp\\Vault');
    vi.spyOn(sessionService, 'getSession').mockResolvedValue(null);
    vi.spyOn(folderService, 'getFolders').mockResolvedValue([]);
    const smartSpy = vi.spyOn(folderService, 'getSmartFolders').mockResolvedValue([]);
    vi.spyOn(tagService, 'getTags').mockResolvedValue([]);
    const getNotesSpy = vi.spyOn(noteService, 'getNotes').mockImplementation(async (_fid, _tag, filterType) => {
      if (filterType === 'all') return [pinned, plain];
      if (filterType === 'trash') return [trashed];
      return [];
    });
    vi.spyOn(noteService, 'readNote').mockResolvedValue(makeNoteDetail({ id: 'n1' }));

    await appState.init();

    expect(smartSpy).not.toHaveBeenCalled();
    // Should fetch 'all' once and 'trash' once — never redundant 'pinned' or 'checklist'
    const filterCalls = getNotesSpy.mock.calls.map((c) => c[2]);
    expect(filterCalls).toEqual(['all', 'trash']);
    expect(appState.allCount).toBe(2);
    expect(appState.pinnedCount).toBe(1);
    expect(appState.checklistCount).toBe(1);
    expect(appState.trashCount).toBe(1);
  });

  it('RC-4: Editor.svelte disables emitUpdate on every setEditable call and guards onUpdate with !transaction.docChanged', () => {
    const editorSrc = fs.readFileSync(
      path.join(PROJECT_ROOT, 'src/lib/components/layout/Editor.svelte'),
      'utf8',
    );

    // Every editor.setEditable(...) call must pass `false` as 2nd argument (emitUpdate = false)
    const setEditableCalls = [...editorSrc.matchAll(/editor\.setEditable\(([^)]+)\)/g)];
    expect(setEditableCalls.length).toBeGreaterThanOrEqual(3);
    for (const match of setEditableCalls) {
      expect(match[1], `setEditable(${match[1]}) must pass emitUpdate=false`).toMatch(/,\s*false\s*$/);
    }

    // onUpdate must inspect transaction.docChanged so internal non-document transactions never trigger saves
    expect(editorSrc).toMatch(/onUpdate:\s*\(\{\s*editor:\s*ed,\s*transaction\s*\}\)\s*=>\s*\{\s*if\s*\(isInternalUpdate\s*\|\|\s*!transaction\.docChanged\)\s*return;/);
  });

  it('RC-4: updateTabContent with unchanged content does not mark tab dirty or trigger save_note', async () => {
    vi.useFakeTimers();
    const saveNoteSpy = vi.spyOn(noteService, 'saveNote');

    appState.tabs = [
      {
        id: 'tab-1',
        note_id: 'note-1',
        title: 'Clean Note',
        content: '1. Ordered one\n2. Ordered two',
        is_dirty: false,
        cursor_line: 1,
        cursor_ch: 1,
        scroll_top: 0,
      },
    ];
    appState.activeTabId = 'tab-1';
    appState.saveStatus = 'saved';

    // Identical content must be a strict no-op
    appState.updateTabContent('1. Ordered one\n2. Ordered two');
    await vi.advanceTimersByTimeAsync(1500);

    expect(appState.activeTab?.is_dirty).toBe(false);
    expect(appState.saveStatus).toBe('saved');
    expect(saveNoteSpy).not.toHaveBeenCalled();
  });
});

describe('Phase 2.1 Editor Typography & List CSS Integrity', () => {
  afterEach(() => {
    vi.restoreAllMocks();
    resetStore();
  });

  it('defaults to Notepad-calibrated compact lineHeight (1.3) and zero paragraphSpacing (0)', () => {
    expect(DEFAULT_LINE_HEIGHT).toBe(1.3);
    expect(DEFAULT_PARAGRAPH_SPACING).toBe(0);
    expect(appState.lineHeight).toBe(1.3);
    expect(appState.paragraphSpacing).toBe(0);
  });

  it('clamps lineHeight [1.15..2.0] and paragraphSpacing [0..1.25] and falls back on invalid values', () => {
    expect(clampLineHeight(0.5)).toBe(1.15);
    expect(clampLineHeight(3.5)).toBe(2.0);
    expect(clampLineHeight(1.35)).toBe(1.35);
    expect(clampLineHeight(Number.NaN)).toBe(1.3);
    expect(clampLineHeight(undefined)).toBe(1.3);

    expect(clampParagraphSpacing(-0.5)).toBe(0);
    expect(clampParagraphSpacing(5.0)).toBe(1.25);
    expect(clampParagraphSpacing(0.6)).toBe(0.6);
    expect(clampParagraphSpacing(Number.POSITIVE_INFINITY)).toBe(0);
    expect(clampParagraphSpacing(null)).toBe(0);
  });

  it('updates lineHeight and paragraphSpacing immediately and persists them in session.json payload', async () => {
    const saveSessionSpy = vi.spyOn(sessionService, 'saveSession').mockResolvedValue(undefined);

    appState.setLineHeight(1.45);
    appState.setParagraphSpacing(0.35);

    expect(appState.lineHeight).toBe(1.45);
    expect(appState.paragraphSpacing).toBe(0.35);

    const saved = await appState.persistSession();
    expect(saved).toBe(true);
    expect(saveSessionSpy).toHaveBeenCalledTimes(1);
    const persisted = saveSessionSpy.mock.calls[0][0];
    expect(persisted.line_height).toBe(1.45);
    expect(persisted.paragraph_spacing).toBe(0.35);
  });

  it('scopes paragraph spacing away from lists, checklists, and tables and restores visible disc/decimal markers', () => {
    const css = fs.readFileSync(path.join(PROJECT_ROOT, 'src/app.css'), 'utf8');

    expect(css).toMatch(/\.ProseMirror li p,\s*\.ProseMirror ul\[data-type="taskList"\] li p,\s*\.ProseMirror th p,\s*\.ProseMirror td p\s*\{\s*margin-bottom:\s*0;\s*\}/);
    expect(css).toMatch(/\.ProseMirror ul:not\(\[data-type="taskList"\]\)\s*\{\s*list-style-type:\s*disc;\s*\}/);
    expect(css).toMatch(/\.ProseMirror ol\s*\{\s*list-style-type:\s*decimal;\s*\}/);
    expect(css).toMatch(/ul\[data-type="taskList"\] li > label\s*\{[\s\S]*calc\(\(1em \* var\(--editor-line-height, 1\.3\) - 17px\) \/ 2\)/);

    // All 6 themes and 3 densities remain intact
    for (const theme of ['warm-paper', 'midnight', 'forest', 'ocean', 'lavender', 'sunset']) {
      expect(css).toContain(`data-theme="${theme}"`);
    }
    expect(css).toContain('data-density="compact"');
    expect(css).toContain('data-density="spacious"');

    // Blocking Fix #1: data-theme-pending must hide body directly (not body > *, which fails on display: contents)
    expect(css).toMatch(/:root\[data-theme-pending="1"\]\s+body\s*\{\s*opacity:\s*0;\s*visibility:\s*hidden;\s*\}/);
    expect(css).not.toContain('body > *');

    // Blocking Fix #2: save_session stays synchronous to preserve serialization on rapid close flushes
    const sessionRs = fs.readFileSync(path.join(PROJECT_ROOT, 'src-tauri/src/commands/session.rs'), 'utf8');
    expect(sessionRs).toMatch(/#\[tauri::command\]\s*pub fn save_session\(/);
    expect(sessionRs).not.toMatch(/pub async fn save_session\(/);
  });
});
