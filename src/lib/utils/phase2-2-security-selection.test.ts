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
import {
  classifyEditorPointerHit,
  shouldPreventEditorMouseDown,
  isScrollbarPointerEvent,
  parseCssZoom,
  computeLineHalfLeadingPx,
} from './editorSelection';
import {
  isTabFullyVisible,
  computeAutoFollowScrollLeft,
} from './tabAutoFollow';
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

function makeDetail(overrides: Partial<NoteDetail> = {}): NoteDetail {
  const base = makeNote(overrides);
  return {
    ...base,
    content: overrides.content ?? 'Body text',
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
  appState.unlockedNoteIds = new Set();
  appState.folders = [];
  appState.tags = [];
  appState.smartFolders = [];
  appState.selectedFolderId = null;
  appState.selectedTag = null;
  appState.selectedSmartFolder = 'all';
  appState.passwordModalOpen = false;
  appState.passwordModalMode = 'unlock';
  appState.targetNoteForPassword = null;
  appState.lastSoftDeletedNote = null;
  appState.autoFollowActiveTab = true;
  appState.saveStatus = 'saved';
}

describe('Phase 2.2 P2.2-01 — Locked Note Authentication & Tab Security', () => {
  beforeEach(() => {
    resetStore();
    vi.spyOn(folderService, 'getFolders').mockResolvedValue([]);
    vi.spyOn(tagService, 'getTags').mockResolvedValue([]);
    vi.spyOn(sessionService, 'saveSession').mockResolvedValue(undefined);
    vi.spyOn(noteService, 'relockNote').mockResolvedValue(undefined);
  });

  afterEach(() => {
    vi.restoreAllMocks();
    resetStore();
  });

  it('Switching away from an unlocked locked-note tab immediately scrubs plaintext, revokes backend key, and returning via tab requires password', async () => {
    const unlockedNote = makeNote({ id: 'n-public', title: 'Public Note', locked: false });
    const lockedNote = makeNote({ id: 'n-secret', title: 'Secret Plan', locked: true, preview: '' });
    const secretDetail = makeDetail({
      id: 'n-secret',
      title: 'Secret Plan',
      locked: true,
      preview: '',
      content: 'TOP SECRET LAUNCH CODE 9942',
    });

    appState.notes = [unlockedNote, lockedNote];
    appState.allNotesSnapshot = [unlockedNote, lockedNote];
    appState.tabs = [
      {
        id: 'tab-public',
        note_id: 'n-public',
        title: 'Public Note',
        content: 'Public body',
        is_dirty: false,
        cursor_line: 1,
        cursor_ch: 1,
        scroll_top: 0,
      },
    ];
    appState.activeTabId = 'tab-public';

    vi.spyOn(noteService, 'unlockNote').mockResolvedValue(secretDetail);
    const relockSpy = vi.spyOn(noteService, 'relockNote').mockResolvedValue(undefined);

    // 1. Unlock note -> opens authenticated tab, metadata cache does NOT retain plaintext content
    await appState.unlockNote('n-secret', 'CorrectPass123!');
    const secretTab = appState.tabs.find((t) => t.note_id === 'n-secret');
    expect(secretTab).toBeDefined();
    expect(appState.activeTabId).toBe(secretTab.id);
    expect(secretTab.content).toBe('TOP SECRET LAUNCH CODE 9942');
    expect(appState.isNoteAuthenticated('n-secret')).toBe(true);
    expect('content' in (appState.openNoteRecords['n-secret'] ?? {})).toBe(false);

    // 2. Switch away to Public tab -> IMMEDIATELY scrubs Secret tab content and revokes auth
    appState.setActiveTab('tab-public');
    expect(appState.activeTabId).toBe('tab-public');
    expect(secretTab.content).toBe('');
    expect(secretTab.is_dirty).toBe(false);
    expect(appState.isNoteAuthenticated('n-secret')).toBe(false);
    await new Promise((r) => setTimeout(r, 10));
    expect(relockSpy).toHaveBeenCalledWith('n-secret');

    // 3. Clicking the ALREADY-OPEN Secret tab MUST NOT activate it and MUST open PasswordModal
    appState.setActiveTab(secretTab.id);
    expect(appState.activeTabId).toBe('tab-public');
    expect(appState.passwordModalOpen).toBe(true);
    expect(appState.passwordModalMode).toBe('unlock');
    expect(appState.targetNoteForPassword?.id).toBe('n-secret');
    expect(secretTab.content).toBe('');

    // 4. Ctrl+Tab (nextTab / prevTab) onto the locked tab ALSO cannot bypass authentication
    appState.closePasswordModal();
    appState.nextTab();
    expect(appState.activeTabId).toBe('tab-public');
    expect(appState.passwordModalOpen).toBe(true);
    expect(appState.targetNoteForPassword?.id).toBe('n-secret');
  });

  it('Dirty edits on an authenticated locked tab are saved BEFORE backend key revocation on tab switch', async () => {
    const events: string[] = [];
    const publicNote = makeNote({ id: 'n-pub', title: 'Public', locked: false });
    const lockedNote = makeNote({ id: 'n-sec', title: 'Secret', locked: true, preview: '' });
    const secretDetail = makeDetail({
      id: 'n-sec',
      title: 'Secret',
      locked: true,
      preview: '',
      content: 'Original secret',
    });

    appState.notes = [publicNote, lockedNote];
    appState.allNotesSnapshot = [publicNote, lockedNote];
    appState.tabs = [
      { id: 't-pub', note_id: 'n-pub', title: 'Public', content: 'Hello', is_dirty: false, cursor_line: 1, cursor_ch: 1, scroll_top: 0 },
    ];
    appState.activeTabId = 't-pub';

    vi.spyOn(noteService, 'unlockNote').mockResolvedValue(secretDetail);
    vi.spyOn(noteService, 'getNotes').mockResolvedValue([publicNote, lockedNote]);
    vi.spyOn(noteService, 'saveNote').mockImplementation(async (_id, content) => {
      events.push(`save:${content}`);
      await new Promise((r) => setTimeout(r, 15));
      return lockedNote;
    });
    vi.spyOn(noteService, 'relockNote').mockImplementation(async (id) => {
      events.push(`relock:${id}`);
    });

    await appState.unlockNote('n-sec', 'Pass1234');
    appState.updateTabContent('Edited secret before switching');
    expect(appState.activeTab?.is_dirty).toBe(true);

    // Switch away: frontend scrubs immediately, backend saves first, then relocks
    appState.setActiveTab('t-pub');
    const secTab = appState.tabs.find((t) => t.note_id === 'n-sec');
    expect(secTab?.content).toBe('');
    expect(secTab?.is_dirty).toBe(false);

    await new Promise((r) => setTimeout(r, 50));
    expect(events).toEqual(['save:Edited secret before switching', 'relock:n-sec']);
  });

  it('Closing a locked note tab revokes auth & backend key; closing last unlocked tab never falls back onto a locked tab', async () => {
    const publicNote = makeNote({ id: 'n-pub', title: 'Public', locked: false });
    const lockedNote = makeNote({ id: 'n-sec', title: 'Secret', locked: true, preview: '' });
    const secretDetail = makeDetail({ id: 'n-sec', title: 'Secret', locked: true, content: 'Secret text' });

    appState.notes = [publicNote, lockedNote];
    appState.allNotesSnapshot = [publicNote, lockedNote];
    appState.tabs = [
      { id: 't-pub', note_id: 'n-pub', title: 'Public', content: 'Pub', is_dirty: false, cursor_line: 1, cursor_ch: 1, scroll_top: 0 },
    ];
    appState.activeTabId = 't-pub';

    vi.spyOn(noteService, 'unlockNote').mockResolvedValue(secretDetail);
    const relockSpy = vi.spyOn(noteService, 'relockNote').mockResolvedValue(undefined);

    await appState.unlockNote('n-sec', 'Pass1234');
    appState.setActiveTab('t-pub');

    // Close the only unlocked tab while the locked tab remains in TabBar -> activeTabId must become null, NOT the locked tab!
    await appState.closeTab('t-pub');
    expect(appState.activeTabId).toBeNull();
    expect(appState.tabs.length).toBe(1);
    expect(appState.tabs[0].note_id).toBe('n-sec');
    expect(appState.tabs[0].content).toBe('');

    // Now unlock and close the locked tab itself -> revokes backend key & removes tab
    relockSpy.mockClear();
    await appState.unlockNote('n-sec', 'Pass1234');
    const secTabId = appState.tabs.find((t) => t.note_id === 'n-sec')!.id;
    await appState.closeTab(secTabId);
    expect(appState.tabs.some((t) => t.note_id === 'n-sec')).toBe(false);
    expect(appState.isNoteAuthenticated('n-sec')).toBe(false);
    expect(relockSpy).toHaveBeenCalledWith('n-sec');

    // Reopening via openNoteInTab must prompt for password and never call readNote to leak content
    const readSpy = vi.spyOn(noteService, 'readNote');
    await appState.openNoteInTab('n-sec');
    expect(readSpy).not.toHaveBeenCalled();
    expect(appState.passwordModalOpen).toBe(true);
    expect(appState.targetNoteForPassword?.id).toBe('n-sec');
  });

  it('Multiple locked notes authenticate independently; unlocking Note B re-locks & scrubs Note A; wrong password never exposes content', async () => {
    const noteA = makeNote({ id: 'lock-a', title: 'Secret A', locked: true, preview: '' });
    const noteB = makeNote({ id: 'lock-b', title: 'Secret B', locked: true, preview: '' });
    appState.notes = [noteA, noteB];
    appState.allNotesSnapshot = [noteA, noteB];

    vi.spyOn(noteService, 'unlockNote').mockImplementation(async (id, pw) => {
      if (id === 'lock-a' && pw === 'passA') {
        return makeDetail({ id: 'lock-a', title: 'Secret A', locked: true, content: 'Content A' });
      }
      if (id === 'lock-b' && pw === 'passB') {
        return makeDetail({ id: 'lock-b', title: 'Secret B', locked: true, content: 'Content B' });
      }
      throw new Error('Incorrect password');
    });

    await appState.unlockNote('lock-a', 'passA');
    const tabA = appState.tabs.find((t) => t.note_id === 'lock-a')!;
    expect(appState.activeTabId).toBe(tabA.id);
    expect(tabA.content).toBe('Content A');

    // Wrong password for B fails and leaves B unauthenticated
    await expect(appState.unlockNote('lock-b', 'passA')).rejects.toThrow('Incorrect password');
    expect(appState.isNoteAuthenticated('lock-b')).toBe(false);
    expect(appState.tabs.some((t) => t.note_id === 'lock-b')).toBe(false);

    // Correct password for B opens B AND immediately scrubs & re-locks A
    await appState.unlockNote('lock-b', 'passB');
    const tabB = appState.tabs.find((t) => t.note_id === 'lock-b')!;
    expect(appState.activeTabId).toBe(tabB.id);
    expect(tabB.content).toBe('Content B');
    expect(tabA.content).toBe('');
    expect(appState.isNoteAuthenticated('lock-a')).toBe(false);
    expect(appState.isNoteAuthenticated('lock-b')).toBe(true);

    // Clicking Tab A now prompts for A's password without switching away from B
    appState.setActiveTab(tabA.id);
    expect(appState.activeTabId).toBe(tabB.id);
    expect(appState.passwordModalOpen).toBe(true);
    expect(appState.targetNoteForPassword?.id).toBe('lock-a');
  });

  it('Repeated password prompts and concurrent unlock calls deduplicate cleanly; in-flight readNote racing with lockNote aborts', async () => {
    const note = makeNote({ id: 'n-race', title: 'Race Note', locked: false });
    appState.notes = [note];
    appState.allNotesSnapshot = [note];

    // 1. In-flight readNote aborted when lockNote runs before readNote resolves
    let resolveRead!: (v: NoteDetail) => void;
    vi.spyOn(noteService, 'readNote').mockImplementation(
      () => new Promise((r) => { resolveRead = r; }),
    );
    vi.spyOn(noteService, 'lockNote').mockResolvedValue(undefined);
    vi.spyOn(noteService, 'getNotes').mockResolvedValue([{ ...note, locked: true, preview: '' }]);

    const openPromise = appState.openNoteInTab('n-race');
    await appState.lockNote('n-race', 'LockPass123!');
    resolveRead(makeDetail({ id: 'n-race', title: 'Race Note', locked: false, content: 'Stale pre-lock plaintext' }));
    await openPromise;
    expect(appState.tabs.some((t) => t.note_id === 'n-race')).toBe(false);

    // 2. Repeated requestUnlockForNote does not churn modal; concurrent unlockNote deduplicates to 1 IPC
    const lockedSummary = { ...note, locked: true, preview: '' };
    appState.requestUnlockForNote(lockedSummary);
    appState.requestUnlockForNote(lockedSummary);
    expect(appState.passwordModalOpen).toBe(true);
    expect(appState.targetNoteForPassword?.id).toBe('n-race');

    let resolveUnlock!: (v: NoteDetail) => void;
    const unlockSpy = vi.spyOn(noteService, 'unlockNote').mockImplementation(
      () => new Promise((r) => { resolveUnlock = r; }),
    );

    const p1 = appState.unlockNote('n-race', 'LockPass123!');
    const p2 = appState.unlockNote('n-race', 'LockPass123!');
    expect(unlockSpy).toHaveBeenCalledTimes(1);

    resolveUnlock(makeDetail({ id: 'n-race', title: 'Race Note', locked: true, content: 'Authorized content' }));
    const [d1, d2] = await Promise.all([p1, p2]);
    expect(d1.content).toBe('Authorized content');
    expect(d2.content).toBe('Authorized content');
  });

  it('Locking an active or inactive tab closes it immediately, persists clean session, and removing+re-locking works cleanly', async () => {
    const pub = makeNote({ id: 'n-pub', title: 'Public', locked: false });
    const target = makeNote({ id: 'n-target', title: 'Target', locked: false });
    appState.notes = [pub, target];
    appState.allNotesSnapshot = [pub, target];
    appState.tabs = [
      { id: 't-pub', note_id: 'n-pub', title: 'Public', content: 'Pub', is_dirty: false, cursor_line: 1, cursor_ch: 1, scroll_top: 0 },
      { id: 't-target', note_id: 'n-target', title: 'Target', content: 'Sensitive', is_dirty: false, cursor_line: 1, cursor_ch: 1, scroll_top: 0 },
    ];
    appState.activeTabId = 't-pub'; // Target is INACTIVE tab

    const saveSessionSpy = vi.spyOn(sessionService, 'saveSession').mockResolvedValue(undefined);
    vi.spyOn(noteService, 'lockNote').mockResolvedValue(undefined);
    vi.spyOn(noteService, 'getNotes').mockResolvedValue([pub, { ...target, locked: true, preview: '' }]);

    // Lock while inactive -> closes inactive tab, keeps Public active, persists session immediately
    await appState.lockNote('n-target', 'Pass1111');
    expect(appState.tabs.some((t) => t.note_id === 'n-target')).toBe(false);
    expect(appState.activeTabId).toBe('t-pub');
    expect(saveSessionSpy).toHaveBeenCalled();

    // Unlock -> remove lock -> re-lock active tab -> closes active tab & switches safely to Public
    vi.spyOn(noteService, 'unlockNote').mockResolvedValue(
      makeDetail({ id: 'n-target', title: 'Target', locked: true, content: 'Sensitive' }),
    );
    await appState.unlockNote('n-target', 'Pass1111');
    expect(appState.activeTab?.note_id).toBe('n-target');

    vi.spyOn(noteService, 'removeNoteLock').mockResolvedValue(undefined);
    vi.spyOn(noteService, 'getNotes').mockResolvedValue([pub, target]);
    vi.spyOn(noteService, 'readNote').mockResolvedValue(
      makeDetail({ id: 'n-target', title: 'Target', locked: false, content: 'Sensitive' }),
    );
    await appState.removeNoteLock('n-target', 'Pass1111');
    expect(appState.isNoteLocked('n-target')).toBe(false);

    vi.spyOn(noteService, 'getNotes').mockResolvedValue([pub, { ...target, locked: true, preview: '' }]);
    await appState.lockNote('n-target', 'NewPass2222');
    expect(appState.tabs.some((t) => t.note_id === 'n-target')).toBe(false);
    expect(appState.activeTabId).toBe('t-pub');
  });

  it('Session restoration via bootstrap_app never exposes locked tab content and prompts when active tab was locked', async () => {
    const pub = makeNote({ id: 'n-pub', title: 'Public', locked: false });
    const sec = makeNote({ id: 'n-sec', title: 'Secret', locked: true, preview: '' });
    const session: SessionState = {
      tabs: [
        { id: 't-pub', note_id: 'n-pub', title: 'Public', content: 'Pub body', is_dirty: false, cursor_line: 1, cursor_ch: 1, scroll_top: 0 },
        { id: 't-sec', note_id: 'n-sec', title: 'Secret', content: 'SHOULD NEVER SHOW', is_dirty: false, cursor_line: 1, cursor_ch: 1, scroll_top: 0 },
      ],
      active_tab_id: 't-sec',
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
      font_size: 15,
      line_height: 1.3,
      paragraph_spacing: 0,
      density: 'comfortable',
      zoom_level: 100,
      sort_by: 'updated',
      startup_view: 'all',
      confirm_tag_delete: true,
      confirm_permanent_delete: true,
    };
    const payload: BootstrapPayload = {
      vault_path: 'C:\\Temp\\TestVault',
      folders: [],
      tags: [],
      session,
      session_error: null,
      all_notes: [pub, sec],
      trash_notes: [],
      initial_note: null,
    };

    vi.spyOn(sessionService, 'bootstrapApp').mockResolvedValue(payload);
    await appState.init();

    expect(appState.tabs.some((t) => t.note_id === 'n-sec')).toBe(false);
    expect(appState.activeTabId).toBe('t-pub');
    expect(appState.passwordModalOpen).toBe(true);
    expect(appState.passwordModalMode).toBe('unlock');
    expect(appState.targetNoteForPassword?.id).toBe('n-sec');
  });

  it('Blocks direct mutations on an unauthenticated locked active tab and scrubs soft-delete undo snapshot', async () => {
    const sec = makeNote({ id: 'n-sec', title: 'Secret', locked: true, preview: '' });
    appState.notes = [sec];
    appState.allNotesSnapshot = [sec];
    appState.tabs = [
      { id: 't-sec', note_id: 'n-sec', title: 'Secret', content: '', is_dirty: false, cursor_line: 1, cursor_ch: 1, scroll_top: 0 },
    ];
    appState.activeTabId = 't-sec'; // Simulates defensive state if somehow active while unauthenticated

    appState.updateTabContent('Injected text');
    appState.updateActiveNoteTitle('Hijacked Title');
    expect(appState.tabs[0].content).toBe('');
    expect(appState.tabs[0].title).toBe('Secret');
    expect(appState.tabs[0].is_dirty).toBe(false);

    // Soft-deleting a locked note scrubs tabSnapshot.content
    vi.spyOn(noteService, 'deleteNote').mockResolvedValue(undefined);
    vi.spyOn(noteService, 'getNotes').mockResolvedValue([]);
    appState.tabs[0].content = 'Should be scrubbed';
    await appState.deleteNote('n-sec', false);
    expect(appState.lastSoftDeletedNote?.tabSnapshot?.content).toBe('');
  });

  it('removeNoteLock flushes dirty edits before decrypting and never transiently exposes unauthenticated locked state', async () => {
    const events: string[] = [];
    const secLocked = makeNote({ id: 'n-rm', title: 'Secret Doc', locked: true, preview: '' });
    const secUnlocked = makeNote({ id: 'n-rm', title: 'Secret Doc', locked: false, preview: 'Edited before remove' });
    appState.notes = [secLocked];
    appState.allNotesSnapshot = [secLocked];

    vi.spyOn(noteService, 'unlockNote').mockResolvedValue(
      makeDetail({ id: 'n-rm', title: 'Secret Doc', locked: true, content: 'Initial secret' }),
    );
    vi.spyOn(noteService, 'saveNote').mockImplementation(async (_id, content) => {
      events.push(`save:${content}`);
      return secLocked;
    });
    vi.spyOn(noteService, 'removeNoteLock').mockImplementation(async () => {
      events.push('remove_lock');
    });
    vi.spyOn(noteService, 'getNotes').mockImplementation(async (_f, _t, filter) => {
      if (filter === 'trash') return [];
      // At the moment loadNotes runs after removeNoteLock, tab must NOT have flickered to unauthenticated locked
      const active = appState.activeTab;
      if (active) {
        expect(appState.isTabLockedAndUnauthenticated(active)).toBe(false);
      }
      return [secUnlocked];
    });
    vi.spyOn(noteService, 'readNote').mockResolvedValue(
      makeDetail({ id: 'n-rm', title: 'Secret Doc', locked: false, content: 'Edited before remove' }),
    );

    await appState.unlockNote('n-rm', 'Pass1234!');
    appState.updateTabContent('Edited before remove');
    expect(appState.activeTab?.is_dirty).toBe(true);

    await appState.removeNoteLock('n-rm', 'Pass1234!');
    expect(events).toEqual(['save:Edited before remove', 'remove_lock']);
    expect(appState.isNoteLocked('n-rm')).toBe(false);
    expect(appState.activeTab?.content).toBe('Edited before remove');
    expect(appState.activeTab?.is_dirty).toBe(false);
  });

  it('getNoteRecord and isNoteLocked still recognize locked notes residing in Trash snapshot while viewing All Notes', async () => {
    const pub = makeNote({ id: 'n-pub', title: 'Public', locked: false, is_trash: false });
    const trashedLocked = makeNote({ id: 'n-trash-lock', title: 'Trashed Secret', locked: true, is_trash: true, preview: '' });
    vi.spyOn(noteService, 'getNotes').mockImplementation(async (_f, _t, filter) => {
      return filter === 'trash' ? [trashedLocked] : [pub];
    });

    await appState.loadNotes(false);
    expect(appState.notes.map((n) => n.id)).toEqual(['n-pub']);
    expect(appState.isNoteLocked('n-trash-lock')).toBe(true);
    expect(appState.isNoteAuthenticated('n-trash-lock')).toBe(false);
  });
});

describe('Phase 2.2 P2.2-02 — Editor Whitespace Click Selection Integrity', () => {
  const pmRect = { left: 400, right: 1100, top: 200, bottom: 760 };
  const firstBlockRect = { left: 400, right: 1100, top: 200, bottom: 220 };
  const lastBlockRect = { left: 400, right: 1100, top: 240, bottom: 260 };
  const line1Rect = { left: 400, right: 560, top: 200, bottom: 219.5 };
  const indentedListRect = { left: 424, right: 540, top: 220, bottom: 239.5 };

  it('Clicking actual text always allows normal caret placement (with or without selection)', () => {
    const hit = classifyEditorPointerHit({
      clientX: 450,
      clientY: 210,
      pmRect,
      firstBlockRect,
      lastBlockRect,
      textLineRects: [line1Rect],
      isEmptyBlockAtPoint: false,
      isAtomicBlockHit: false,
    });
    expect(hit).toBe('text');
    expect(shouldPreventEditorMouseDown(hit, true)).toBe(false);
    expect(shouldPreventEditorMouseDown(hit, false)).toBe(false);
  });

  it('Clicking left outer whitespace (padding left of ProseMirror) prevents clearing selection or jumping caret', () => {
    const hit = classifyEditorPointerHit({
      clientX: 380,
      clientY: 210,
      pmRect,
      firstBlockRect,
      lastBlockRect,
      textLineRects: [],
      isEmptyBlockAtPoint: false,
      isAtomicBlockHit: false,
    });
    expect(hit).toBe('outer-whitespace');
    expect(shouldPreventEditorMouseDown(hit, true)).toBe(true);
    expect(shouldPreventEditorMouseDown(hit, false)).toBe(true);
  });

  it('Clicking right outer whitespace (padding right of ProseMirror) prevents clearing selection or jumping caret', () => {
    const hit = classifyEditorPointerHit({
      clientX: 1120,
      clientY: 210,
      pmRect,
      firstBlockRect,
      lastBlockRect,
      textLineRects: [],
      isEmptyBlockAtPoint: false,
      isAtomicBlockHit: false,
    });
    expect(hit).toBe('outer-whitespace');
    expect(shouldPreventEditorMouseDown(hit, true)).toBe(true);
    expect(shouldPreventEditorMouseDown(hit, false)).toBe(true);
  });

  it('Clicking below the final paragraph never clears selection AND never moves caret to document end', () => {
    const hitInsidePmBelow = classifyEditorPointerHit({
      clientX: 440,
      clientY: 340, // Inside pmRect.bottom (760) but below lastBlockRect.bottom (260)
      pmRect,
      firstBlockRect,
      lastBlockRect,
      textLineRects: [],
      isEmptyBlockAtPoint: false,
      isAtomicBlockHit: false,
    });
    expect(hitInsidePmBelow).toBe('below-content');
    expect(shouldPreventEditorMouseDown(hitInsidePmBelow, true)).toBe(true);
    expect(shouldPreventEditorMouseDown(hitInsidePmBelow, false)).toBe(true);

    const hitBottomPadding = classifyEditorPointerHit({
      clientX: 440,
      clientY: 785, // Below pmRect.bottom (760)
      pmRect,
      firstBlockRect,
      lastBlockRect,
      textLineRects: [],
      isEmptyBlockAtPoint: false,
      isAtomicBlockHit: false,
    });
    expect(hitBottomPadding).toBe('below-content');
    expect(shouldPreventEditorMouseDown(hitBottomPadding, true)).toBe(true);
    expect(shouldPreventEditorMouseDown(hitBottomPadding, false)).toBe(true);
  });

  it('Clicking right inner whitespace (right of short line) or left indented whitespace preserves selection when selected, allows normal caret when unselected', () => {
    const hitRightOfLine = classifyEditorPointerHit({
      clientX: 800,
      clientY: 210,
      pmRect,
      firstBlockRect,
      lastBlockRect,
      textLineRects: [line1Rect],
      isEmptyBlockAtPoint: false,
      isAtomicBlockHit: false,
    });
    expect(hitRightOfLine).toBe('inner-whitespace');
    expect(shouldPreventEditorMouseDown(hitRightOfLine, true)).toBe(true);
    expect(shouldPreventEditorMouseDown(hitRightOfLine, false)).toBe(false);

    const hitLeftOfList = classifyEditorPointerHit({
      clientX: 410,
      clientY: 230,
      pmRect,
      firstBlockRect,
      lastBlockRect,
      textLineRects: [indentedListRect],
      isEmptyBlockAtPoint: false,
      isAtomicBlockHit: false,
    });
    expect(hitLeftOfList).toBe('inner-whitespace');
    expect(shouldPreventEditorMouseDown(hitLeftOfList, true)).toBe(true);
    expect(shouldPreventEditorMouseDown(hitLeftOfList, false)).toBe(false);
  });

  it('Empty paragraph blocks allow caret placement when unselected (brand-new note / blank lines) and preserve selection when selected', () => {
    const hitEmpty = classifyEditorPointerHit({
      clientX: 420,
      clientY: 210,
      pmRect,
      firstBlockRect,
      lastBlockRect,
      textLineRects: [],
      isEmptyBlockAtPoint: true,
      isAtomicBlockHit: false,
    });
    expect(hitEmpty).toBe('empty-block');
    expect(shouldPreventEditorMouseDown(hitEmpty, false)).toBe(false);
    expect(shouldPreventEditorMouseDown(hitEmpty, true)).toBe(true);
  });

  it('Atomic blocks (images / horizontal rules) remain clickable and scrollbar clicks are never intercepted', () => {
    const hitImage = classifyEditorPointerHit({
      clientX: 500,
      clientY: 230,
      pmRect,
      firstBlockRect,
      lastBlockRect,
      textLineRects: [],
      isEmptyBlockAtPoint: false,
      isAtomicBlockHit: true,
    });
    expect(hitImage).toBe('text');
    expect(shouldPreventEditorMouseDown(hitImage, true)).toBe(false);

    const mockScrollContainer = {
      scrollHeight: 1200,
      clientHeight: 600,
      scrollWidth: 800,
      clientWidth: 793,
      clientLeft: 0,
      clientTop: 0,
      getBoundingClientRect: () => ({ left: 300, top: 80, right: 1100, bottom: 680 }),
    } as unknown as HTMLElement;

    expect(isScrollbarPointerEvent(mockScrollContainer, 1096, 200)).toBe(true);
    expect(isScrollbarPointerEvent(mockScrollContainer, 700, 200)).toBe(false);
  });

  it('High line-height half-leading keeps inter-line clicks classified as text without exposing outer/below whitespace', () => {
    const wrappedLine1 = { left: 400, right: 900, top: 200, bottom: 233.5 };
    const wrappedLine2 = { left: 400, right: 860, top: 233.5, bottom: 267 };
    const tallPmRect = { left: 400, right: 1100, top: 200, bottom: 760 };
    const tallBlockRect = { left: 400, right: 1100, top: 200, bottom: 267 };

    const hitBetweenLines = classifyEditorPointerHit({
      clientX: 520,
      clientY: 233.5,
      pmRect: tallPmRect,
      firstBlockRect: tallBlockRect,
      lastBlockRect: tallBlockRect,
      textLineRects: [wrappedLine1, wrappedLine2],
      isEmptyBlockAtPoint: false,
      isAtomicBlockHit: false,
    });
    expect(hitBetweenLines).toBe('text');
    expect(shouldPreventEditorMouseDown(hitBetweenLines, true)).toBe(false);

    const hitBelowTallBlock = classifyEditorPointerHit({
      clientX: 520,
      clientY: 290,
      pmRect: tallPmRect,
      firstBlockRect: tallBlockRect,
      lastBlockRect: tallBlockRect,
      textLineRects: [wrappedLine1, wrappedLine2],
      isEmptyBlockAtPoint: false,
      isAtomicBlockHit: false,
    });
    expect(hitBelowTallBlock).toBe('below-content');
    expect(shouldPreventEditorMouseDown(hitBelowTallBlock, true)).toBe(true);
  });

  it('Component contracts: Editor removes focus("end") click trap, resets ProseMirror history & untracks $effect, and TabBar/ExportModal enforce lock boundary', () => {
    const editorSrc = fs.readFileSync(path.join(PROJECT_ROOT, 'src/lib/components/layout/Editor.svelte'), 'utf8');
    const tabBarSrc = fs.readFileSync(path.join(PROJECT_ROOT, 'src/lib/components/layout/TabBar.svelte'), 'utf8');
    const exportSrc = fs.readFileSync(path.join(PROJECT_ROOT, 'src/lib/components/modals/ExportModal.svelte'), 'utf8');

    expect(editorSrc).not.toMatch(/focus\(['"]end['"]\)/);
    expect(editorSrc).toMatch(/onmousedowncapture=\{handleEditorMouseDown\}/);
    expect(editorSrc).toMatch(/isTabLockedAndUnauthenticated/);
    expect(editorSrc).toMatch(/clearEditorForLockedOrEmptyState/);
    expect(editorSrc).toMatch(/EditorState\.create/);
    expect(editorSrc).toMatch(/untrack\(/);
    expect(editorSrc).toMatch(/\.column-resize-handle/);
    expect(editorSrc).toMatch(/resize-cursor/);
    expect(tabBarSrc).toMatch(/appState\.isTabLocked\(tab\)/);
    expect(tabBarSrc).toMatch(/appState\.passwordModalOpen/);
    expect(exportSrc).toMatch(/isTabLockedAndUnauthenticated/);
  });

  it('Table resize cursor rule, zoom-scaled half-leading across 75%/100%/125%/150% at lineHeight 2.0, locked-tag cache isolation/restoration, async image scrub, and Tab Auto-Follow contracts hold', async () => {
    const appCss = fs.readFileSync(path.join(PROJECT_ROOT, 'src/app.css'), 'utf8');
    const editorSrc = fs.readFileSync(path.join(PROJECT_ROOT, 'src/lib/components/layout/Editor.svelte'), 'utf8');
    const tabBarSrc = fs.readFileSync(path.join(PROJECT_ROOT, 'src/lib/components/layout/TabBar.svelte'), 'utf8');
    const settingsSrc = fs.readFileSync(path.join(PROJECT_ROOT, 'src/lib/components/modals/SettingsModal.svelte'), 'utf8');
    const noteListSrc = fs.readFileSync(path.join(PROJECT_ROOT, 'src/lib/components/layout/NoteList.svelte'), 'utf8');

    // 1. Table resize cursor & handle CSS + Editor exemption
    expect(appCss).toMatch(/\.ProseMirror\.resize-cursor\s*\{[^}]*cursor:\s*col-resize/);
    expect(editorSrc).toMatch(/pmEl\.classList\.contains\(['"]resize-cursor['"]\)/);

    // 2. Zoom parsing + half-leading across 75%, 100%, 125%, 150% with fontSize=20px, lineHeight=2.0
    expect(parseCssZoom('75%')).toBeCloseTo(0.75, 4);
    expect(parseCssZoom('1.25')).toBeCloseTo(1.25, 4);
    expect(parseCssZoom('150%')).toBeCloseTo(1.5, 4);
    expect(parseCssZoom('normal')).toBe(1);

    for (const zoom of [0.75, 1, 1.25, 1.5]) {
      const glyphHeight = 26 * zoom;
      const halfLeading = computeLineHalfLeadingPx(40, glyphHeight, zoom);
      expect(halfLeading).toBeGreaterThan(5);
      expect(glyphHeight + 2 * halfLeading).toBeGreaterThanOrEqual(40 * zoom - 0.1);
    }

    // 3. Locked-note tag metadata isolation & restoration in frontend store
    const taggedSecret = makeNote({
      id: 'n-tag-secret',
      title: 'Secret Tagged',
      locked: true,
      preview: 'leak',
      tags: ['secretalpha', 'shared'],
    });
    appState.upsertNoteRecord(taggedSecret);
    expect(appState.openNoteRecords['n-tag-secret']?.tags).toEqual([]);
    expect(appState.openNoteRecords['n-tag-secret']?.preview).toBe('');
    expect(noteListSrc).toMatch(/appState\.isNoteAuthenticated\(note\.id\)/);

    const unlockedDetail = makeDetail({
      id: 'n-tag-secret',
      title: 'Secret Tagged',
      locked: true,
      preview: '',
      tags: ['secretalpha', 'shared'],
      content: 'Body #secretalpha #shared',
    });
    vi.spyOn(noteService, 'unlockNote').mockResolvedValue(unlockedDetail);
    const getTagsSpy = vi.spyOn(tagService, 'getTags').mockResolvedValue([
      { id: 't1', name: 'secretalpha', color: '#8b5cf6', note_count: 1 },
      { id: 't2', name: 'shared', color: '#10b981', note_count: 2 },
    ]);
    appState.notes = [{ ...taggedSecret, preview: '', tags: [] }];
    appState.allNotesSnapshot = [{ ...taggedSecret, preview: '', tags: [] }];

    await appState.unlockNote('n-tag-secret', 'Pass1234!');
    expect(appState.openNoteRecords['n-tag-secret']?.tags).toEqual(['secretalpha', 'shared']);
    expect(appState.notes.find((n) => n.id === 'n-tag-secret')?.tags).toEqual(['secretalpha', 'shared']);
    expect(appState.tags.some((t) => t.name === 'secretalpha')).toBe(true);
    expect(getTagsSpy).toHaveBeenCalled();

    // Switching away scrubs tags back to [] and calls relock + loadTags
    const publicNote = makeNote({ id: 'n-public-2', title: 'Public', locked: false, tags: ['shared'] });
    appState.notes = [publicNote, { ...taggedSecret, tags: ['secretalpha', 'shared'] }];
    appState.tabs.push({
      id: 't-pub-2',
      note_id: 'n-public-2',
      title: 'Public',
      content: 'Hello',
      is_dirty: false,
      cursor_line: 1,
      cursor_ch: 1,
      scroll_top: 0,
    });
    vi.spyOn(tagService, 'getTags').mockResolvedValue([{ id: 't2', name: 'shared', color: '#10b981', note_count: 1 }]);
    appState.setActiveTab('t-pub-2');
    expect(appState.openNoteRecords['n-tag-secret']?.tags).toEqual([]);
    expect(appState.notes.find((n) => n.id === 'n-tag-secret')?.tags).toEqual([]);

    // 4. Async image hydration scrubs outgoing document & disables editing BEFORE await
    const loadTabFnIdx = editorSrc.indexOf('async function loadTabContent');
    const awaitImgIdx = editorSrc.indexOf('await imageService.getImageData', loadTabFnIdx);
    const preAwaitSlice = editorSrc.slice(loadTabFnIdx, awaitImgIdx);
    expect(preAwaitSlice).toMatch(/isHydratingTab\s*=\s*true/);
    expect(preAwaitSlice).toMatch(/editor\.setEditable\(false,\s*false\)/);
    expect(preAwaitSlice).toMatch(/resetEditorDocWithoutHistory\(['"]['"]\)/);

    // 5. Configurable Tab Auto-Follow defaults, legacy session hydration, toggle & persistence + UI contracts
    expect(appState.autoFollowActiveTab).toBe(true);
    expect(settingsSrc).toMatch(/Tab Behavior/);
    expect(settingsSrc).toMatch(/Automatically Keep Active Tab Visible/);
    expect(settingsSrc).toMatch(/Automatically scroll the tab strip to keep the active note visible\./);
    expect(tabBarSrc).toMatch(/isProgrammaticScroll/);
    expect(tabBarSrc).toMatch(/scheduleUserScrollRestore/);
    expect(tabBarSrc).toMatch(/function handleScroll\(/);
    expect(tabBarSrc).toMatch(/function handlePointerDown\(/);
    expect(tabBarSrc).toMatch(/if\s*\(!appState\.autoFollowActiveTab\)\s*\{\s*return;\s*\}/);
    expect(tabBarSrc).toMatch(/widthChanged\s*&&\s*appState\.autoFollowActiveTab/);
    expect(tabBarSrc).toMatch(/focus\(\{\s*preventScroll:\s*true\s*\}\)/);
    expect(tabBarSrc).toMatch(/tabActivationSeq/);
    expect(tabBarSrc).toMatch(/completedFollowSeq\s*=\s*seq/);

    // Pure geometry helper: detects visibility, computes minimal restore target without infinite loops
    expect(isTabFullyVisible({ left: 585, right: 1064 }, { left: 720, right: 860 })).toBe(true);
    expect(isTabFullyVisible({ left: 585, right: 1064 }, { left: 400, right: 530 })).toBe(false);
    expect(
      computeAutoFollowScrollLeft({
        scrollLeft: 700,
        scrollWidth: 1915,
        clientWidth: 479,
        containerRect: { left: 615, right: 1064 },
        tabRect: { left: 740, right: 880 },
        isFirstTab: false,
        canScrollLeft: true,
      }),
    ).toBeNull();
    // Tab 7 scrolled far right -> scrolls left to bring left edge + padding into view
    expect(
      computeAutoFollowScrollLeft({
        scrollLeft: 1436,
        scrollWidth: 1915,
        clientWidth: 479,
        containerRect: { left: 615, right: 1094 },
        tabRect: { left: 40, right: 180 },
        isFirstTab: false,
        canScrollLeft: true,
      }),
    ).toBe(857);
    // Tab 7 scrolled far left -> scrolls right with chevron width compensation when !canScrollLeft
    expect(
      computeAutoFollowScrollLeft({
        scrollLeft: 0,
        scrollWidth: 1915,
        clientWidth: 479,
        containerRect: { left: 585, right: 1064 },
        tabRect: { left: 1385, right: 1525 },
        isFirstTab: false,
        canScrollLeft: false,
      }),
    ).toBe(495);
    // First tab scrolled away -> returns 0 cleanly
    expect(
      computeAutoFollowScrollLeft({
        scrollLeft: 1400,
        scrollWidth: 1915,
        clientWidth: 479,
        containerRect: { left: 615, right: 1094 },
        tabRect: { left: -780, right: -640 },
        isFirstTab: true,
        canScrollLeft: true,
      }),
    ).toBe(0);
    // Ultra-narrow viewport covering tab does not loop
    expect(isTabFullyVisible({ left: 600, right: 680 }, { left: 590, right: 710 })).toBe(true);

    // Re-selecting an already-active off-screen tab still increments tabActivationSeq so ON mode reveals it
    const seqBefore = appState.tabActivationSeq;
    appState.setActiveTab('t-pub-2', 'notelist-open');
    expect(appState.tabActivationSeq).toBe(seqBefore + 1);
    expect(appState.tabActivationSource).toBe('notelist-open');

    // Legacy session omitting auto_follow_active_tab defaults to ON (true)
    const legacySessionPayload: BootstrapPayload = {
      vault_path: 'C:\\Temp\\TestVault',
      folders: [],
      tags: [],
      session: {
        tabs: [],
        active_tab_id: null,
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
        font_size: 15,
      },
      session_error: null,
      all_notes: [publicNote],
      trash_notes: [],
      initial_note: null,
    };
    vi.spyOn(sessionService, 'bootstrapApp').mockResolvedValue(legacySessionPayload);
    vi.spyOn(noteService, 'readNote').mockResolvedValue(makeDetail({ id: 'n-public-2', title: 'Public', content: 'Hello' }));
    await appState.init();
    expect(appState.autoFollowActiveTab).toBe(true);

    // Toggling OFF saves auto_follow_active_tab: false and survives init() restoration
    const saveSessionSpy = vi.spyOn(sessionService, 'saveSession').mockResolvedValue(undefined);
    appState.setAutoFollowActiveTab(false);
    expect(appState.autoFollowActiveTab).toBe(false);
    await appState.persistSession();
    const persistedArg = saveSessionSpy.mock.calls.at(-1)?.[0];
    expect(persistedArg?.auto_follow_active_tab).toBe(false);

    vi.spyOn(sessionService, 'bootstrapApp').mockResolvedValue({
      ...legacySessionPayload,
      session: persistedArg!,
    });
    await appState.init();
    expect(appState.autoFollowActiveTab).toBe(false);
  });
});
