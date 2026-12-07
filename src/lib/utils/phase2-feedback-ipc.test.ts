// @ts-nocheck
import { describe, it, expect, beforeEach, afterEach, vi } from 'vitest';
import * as fs from 'node:fs';
import * as path from 'node:path';
import {
  noteService,
  folderService,
  tagService,
  searchService,
  imageService,
  sessionService,
} from '../services/ipc';
import { appState } from '../stores/appState.svelte';
import type { NoteSummary } from '../types';

const PROJECT_ROOT = process.cwd();

describe('Phase 2 Stage B: IPC Error Propagation & Vault Path Privacy (P2-23, P2-32)', () => {
  const originalWindow = (globalThis as any).window;

  afterEach(() => {
    if (originalWindow === undefined) {
      delete (globalThis as any).window;
    } else {
      (globalThis as any).window = originalWindow;
    }
    vi.restoreAllMocks();
  });

  it('P2-23: safeInvoke rejects and propagates Tauri invoke errors instead of returning mock fallbacks', async () => {
    const mockInvoke = vi.fn().mockRejectedValue(new Error('SQLite disk I/O error'));
    (globalThis as any).window = {
      __TAURI_INTERNALS__: {
        invoke: mockInvoke,
      },
    };

    await expect(noteService.getNotes(null, null, 'all')).rejects.toThrow('SQLite disk I/O error');
    await expect(noteService.createNote(null, 'Test', 'Body')).rejects.toThrow('SQLite disk I/O error');
    await expect(noteService.readNote('note-welcome')).rejects.toThrow('SQLite disk I/O error');
    await expect(noteService.saveNote('note-welcome', 'New body', 'Title')).rejects.toThrow('SQLite disk I/O error');
    await expect(folderService.getFolders()).rejects.toThrow('SQLite disk I/O error');
    await expect(tagService.getTags()).rejects.toThrow('SQLite disk I/O error');
    await expect(searchService.searchNotes('hello')).rejects.toThrow('SQLite disk I/O error');
    await expect(imageService.getImageData('.assets/images/x.png')).rejects.toThrow('SQLite disk I/O error');
    await expect(sessionService.getSession()).rejects.toThrow('SQLite disk I/O error');
    await expect(sessionService.getVaultPath()).rejects.toThrow('SQLite disk I/O error');
    expect(mockInvoke).toHaveBeenCalledTimes(10);
  });

  it('P2-23 & P2-32: !isTauri mode retains mock fallbacks and returns empty vaultPath without Kurados leak', async () => {
    delete (globalThis as any).window;

    const notes = await noteService.getNotes(null, null, 'all');
    expect(Array.isArray(notes)).toBe(true);
    expect(notes.length).toBeGreaterThan(0);

    const vaultPath = await sessionService.getVaultPath();
    expect(vaultPath).toBe('');

    const ipcSrc = fs.readFileSync(path.join(PROJECT_ROOT, 'src/lib/services/ipc.ts'), 'utf8');
    expect(ipcSrc).not.toMatch(/Kurados/i);
  });
});

describe('Phase 2 Stage B: ToastHost Accessibility & Action Contract (P2-24, P2-25)', () => {
  const toastHostSrc = fs.readFileSync(
    path.join(PROJECT_ROOT, 'src/lib/components/layout/ToastHost.svelte'),
    'utf8',
  );

  it('P2-24: ToastHost uses assertive alert for errors, polite status otherwise, and exposes Dismiss', () => {
    expect(toastHostSrc).toMatch(/role=\{isError \? 'alert' : 'status'\}/);
    expect(toastHostSrc).toMatch(/aria-live=\{isError \? 'assertive' : 'polite'\}/);
    expect(toastHostSrc).toMatch(/aria-label="Dismiss notification"/);
    expect(toastHostSrc).toMatch(/fixed bottom-12 right-4/);
  });

  it('P2-25: ToastHost supports Undo action pending lock and hover/focus pause-resume handlers', () => {
    expect(toastHostSrc).toMatch(/disabled=\{Boolean\(toast\.actionPending\)\}/);
    expect(toastHostSrc).toMatch(/Restoring\.\.\./);
    expect(toastHostSrc).toMatch(/onmouseenter=\{\(\) => onPause\?\.\(toast\.id\)\}/);
    expect(toastHostSrc).toMatch(/onmouseleave=\{\(\) => onResume\?\.\(toast\.id\)\}/);
    expect(toastHostSrc).toMatch(/onfocusin=\{\(\) => onPause\?\.\(toast\.id\)\}/);
    expect(toastHostSrc).toMatch(/onfocusout=/);
  });
});

describe('Phase 2 Stage B: appState Toast Queue, Error Propagation & Soft-Delete Undo (P2-24, P2-25)', () => {
  function resetToastAndStore() {
    for (const t of [...appState.toasts]) {
      appState.dismissToast(t.id);
    }
    appState.tabs = [];
    appState.activeTabId = null;
    appState.notes = [];
    appState.allNotesSnapshot = [];
    appState.openNoteRecords = {};
    appState.saveStatus = 'saved';
    appState.lastSoftDeletedNote = null;
  }

  beforeEach(() => {
    resetToastAndStore();
    vi.spyOn(folderService, 'getFolders').mockResolvedValue([]);
    vi.spyOn(tagService, 'getTags').mockResolvedValue([]);
    vi.spyOn(sessionService, 'saveSession').mockResolvedValue(undefined);
  });

  afterEach(() => {
    vi.useRealTimers();
    vi.restoreAllMocks();
    resetToastAndStore();
  });

  it('P2-24: pushToast, dismissToast, and triggerToastAction enforce single-flight deduplication', async () => {
    let resolveAction!: () => void;
    const actionSpy = vi.fn(
      () =>
        new Promise<void>((res) => {
          resolveAction = res;
        }),
    );

    const id = appState.pushToast({
      type: 'info',
      message: 'Restorable action',
      durationMs: 0,
      actionLabel: 'Undo',
      onAction: actionSpy,
    });

    expect(appState.toasts).toHaveLength(1);
    const p1 = appState.triggerToastAction(id);
    expect(appState.toasts[0].actionPending).toBe(true);
    const p2 = appState.triggerToastAction(id);

    resolveAction();
    await Promise.all([p1, p2]);

    expect(actionSpy).toHaveBeenCalledTimes(1);
    expect(appState.toasts).toHaveLength(0);
  });

  it('P2-24: failed convertScratchToNote keeps tab dirty and surfaces error toast instead of false Saved', async () => {
    vi.spyOn(noteService, 'createNote').mockRejectedValue(new Error('Permission denied'));

    appState.createScratchTab('Draft Note');
    appState.updateTabContent('Important unsaved text');
    await appState.saveActiveNote();

    expect(appState.activeTab?.is_dirty).toBe(true);
    expect(appState.saveStatus).toBe('dirty');
    expect(appState.toasts.some((t) => t.type === 'error')).toBe(true);
  });

  it('P2-25: soft-delete emits bounded Undo toast calling restoreNote once, and permanent delete invalidates it', async () => {
    const note: NoteSummary = {
      id: 'n-undo',
      title: 'Meeting Notes',
      folder_id: null,
      folder_name: null,
      file_path: 'Meeting Notes.md',
      created_at: '2026-01-01T00:00:00.000Z',
      updated_at: '2026-01-01T00:00:00.000Z',
      pinned: false,
      locked: false,
      is_trash: false,
      has_checklist: false,
      preview: 'Agenda',
      word_count: 1,
      char_count: 6,
      tags: [],
    };

    vi.spyOn(noteService, 'getNotes').mockResolvedValue([note]);
    vi.spyOn(noteService, 'deleteNote').mockResolvedValue(undefined);
    const restoreSpy = vi.spyOn(noteService, 'restoreNote').mockResolvedValue(undefined);
    vi.spyOn(noteService, 'readNote').mockResolvedValue({ ...note, content: 'Agenda' });

    appState.tabs = [
      { id: 't-undo', note_id: 'n-undo', title: 'Meeting Notes', content: 'Agenda', is_dirty: false, cursor_line: 3, cursor_ch: 5, scroll_top: 40 },
    ];
    appState.activeTabId = 't-undo';
    appState.openNoteRecords = { 'n-undo': note };

    await appState.deleteNote('n-undo', false);

    const undoToast = appState.toasts.find((t) => t.actionLabel === 'Undo');
    expect(undoToast).toBeDefined();
    expect(undoToast?.durationMs).toBeGreaterThanOrEqual(6000);
    expect(undoToast?.durationMs).toBeLessThanOrEqual(8000);

    // Double-triggering Undo calls restoreNote only once
    await Promise.all([
      appState.triggerToastAction(undoToast!.id),
      appState.triggerToastAction(undoToast!.id),
    ]);
    expect(restoreSpy).toHaveBeenCalledTimes(1);
    expect(restoreSpy).toHaveBeenCalledWith('n-undo');
    expect(appState.tabs.some((t) => t.note_id === 'n-undo')).toBe(true);

    // Soft-delete again, then permanent delete invalidates pending Undo toast
    await appState.deleteNote('n-undo', false);
    expect(appState.toasts.some((t) => t.actionLabel === 'Undo')).toBe(true);
    await appState.deleteNote('n-undo', true);
    expect(appState.toasts.some((t) => t.actionLabel === 'Undo')).toBe(false);
  });

  it('P2-25: failed Undo restore surfaces error toast', async () => {
    vi.spyOn(noteService, 'getNotes').mockResolvedValue([]);
    vi.spyOn(noteService, 'deleteNote').mockResolvedValue(undefined);
    vi.spyOn(noteService, 'restoreNote').mockRejectedValue(new Error('Restore I/O error'));

    await appState.deleteNote('missing-id', false);
    const undoToast = appState.toasts.find((t) => t.actionLabel === 'Undo');
    expect(undoToast).toBeDefined();

    await appState.triggerToastAction(undoToast!.id);
    expect(appState.toasts.some((t) => t.type === 'error' && t.message.includes('Failed to restore'))).toBe(true);
  });
});
