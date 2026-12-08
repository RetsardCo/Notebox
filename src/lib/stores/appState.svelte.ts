import {
  noteService,
  folderService,
  tagService,
  searchService,
  sessionService,
  windowLifecycleService,
} from '../services/ipc';
import type {
  NoteSummary,
  NoteDetail,
  Folder,
  SmartFolder,
  Tag,
  TabState,
  SessionState,
  BootstrapPayload,
  SearchResult,
  SortOption,
  ViewMode,
  ConfirmDialogOptions,
  ToastMessage,
  VaultMode,
  VaultDiagnostic,
  MigrationPreflightReport,
  BaseThemeId,
  CustomColorMode,
  CustomColorTokenKey,
  CustomUiColorsSettings,
  ThemeColorCustomization,
} from '../types';
import { clampZoom, zoomIn, zoomOut, resetZoom } from '../utils/zoom';
import {
  ALL_CUSTOMIZABLE_CSS_VARS,
  buildCustomCssVars,
  contrastRatio,
  createEmptyCustomUiColors,
  ensureAccessibleFgForBg,
  evaluatePaletteContrast,
  mixHex,
  normalizeBaseThemeId,
  parseHexColor,
  resolveEffectiveTokens,
  sanitizeCustomUiColors,
} from '../utils/customColors';

function formatErrorDetail(e: unknown): string {
  if (typeof e === 'string') return e;
  if (e instanceof Error) return e.message;
  try {
    return JSON.stringify(e);
  } catch {
    return String(e);
  }
}

const SIDEBAR_MIN_WIDTH = 200;
const SIDEBAR_MAX_WIDTH = 380;
const SIDEBAR_DEFAULT_WIDTH = 240;
const NOTELIST_MIN_WIDTH = 240;
const NOTELIST_MAX_WIDTH = 480;
const NOTELIST_DEFAULT_WIDTH = 300;
export const DEFAULT_LINE_HEIGHT = 1.3;
export const MIN_LINE_HEIGHT = 1.15;
export const MAX_LINE_HEIGHT = 2.0;
export const DEFAULT_PARAGRAPH_SPACING = 0;
export const MIN_PARAGRAPH_SPACING = 0;
export const MAX_PARAGRAPH_SPACING = 1.25;

function clampSessionWidth(value: unknown, min: number, max: number, fallback: number): number {
  if (typeof value !== 'number' || !Number.isFinite(value) || value <= 0) {
    return fallback;
  }
  return Math.max(min, Math.min(max, Math.round(value)));
}

export function clampLineHeight(value: unknown): number {
  if (typeof value !== 'number' || !Number.isFinite(value)) {
    return DEFAULT_LINE_HEIGHT;
  }
  const clamped = Math.max(MIN_LINE_HEIGHT, Math.min(MAX_LINE_HEIGHT, value));
  return Math.round(clamped * 100) / 100;
}

export function clampParagraphSpacing(value: unknown): number {
  if (typeof value !== 'number' || !Number.isFinite(value)) {
    return DEFAULT_PARAGRAPH_SPACING;
  }
  const clamped = Math.max(MIN_PARAGRAPH_SPACING, Math.min(MAX_PARAGRAPH_SPACING, value));
  return Math.round(clamped * 100) / 100;
}

export interface CloseFlushResult {
  ok: boolean;
  failedTabs: string[];
  sessionSaved: boolean;
  timedOut: boolean;
  errors: string[];
}

const autoSaveTimers = new Map<string, ReturnType<typeof setTimeout>>();
const inFlightSaves = new Map<string, Promise<boolean>>();
let sessionSaveTimer: ReturnType<typeof setTimeout> | null = null;
let inFlightCloseFlush: Promise<CloseFlushResult> | null = null;
let inFlightCloseRequest: Promise<boolean> | null = null;
let closeConfirmed = false;

class AppStore {
  // Navigation / Selection
  notes = $state<NoteSummary[]>([]);
  allNotesSnapshot = $state<NoteSummary[]>([]);
  openNoteRecords = $state<Record<string, NoteSummary | NoteDetail>>({});
  folders = $state<Folder[]>([]);
  tags = $state<Tag[]>([]);
  smartFolders = $state<SmartFolder[]>([]);

  private hasAllNotesSnapshot = false;
  private trashNotesSnapshot: NoteSummary[] = [];
  private hasVaultNoteIndex = false;
  private loadNotesSeq = 0;
  private searchSeq = 0;
  private savingTabIds = $state<Set<string>>(new Set());
  unlockedNoteIds = $state<Set<string>>(new Set());
  private pendingOpenRequests = new Map<string, Promise<void>>();
  private inFlightUnlocks = new Map<string, Promise<NoteDetail>>();
  private pendingRelocks = new Map<string, Promise<void>>();
  private lockedNoteVersions = new Map<string, number>();
  private latestOpenNoteId: string | null = null;
  private toastTimers = new Map<
    string,
    { timer: ReturnType<typeof setTimeout> | null; remainingMs: number; startedAt: number | null; paused: boolean }
  >();
  private activeSoftDeleteUndo: { toastId: string; noteId: string } | null = null;

  // Hook for Stage B soft-delete undo metadata
  lastSoftDeletedNote = $state<{ noteId: string; title: string; tabSnapshot: TabState | null } | null>(null);

  // Global Toasts
  toasts = $state<ToastMessage[]>([]);

  selectedFolderId = $state<string | null>(null);
  selectedTag = $state<string | null>(null);
  selectedSmartFolder = $state<string | null>('all');
  sortBy = $state<SortOption>('updated');
  viewMode = $state<ViewMode>('list');

  // Search
  searchQuery = $state<string>('');
  searchResults = $state<SearchResult[]>([]);
  isSearching = $state<boolean>(false);

  // Tabs & Notepad Session
  tabs = $state<TabState[]>([]);
  activeTabId = $state<string | null>(null);
  tabActivationSeq = $state<number>(0);
  tabActivationSource = $state<string>('init');

  // UI State
  sidebarWidth = $state<number>(240);
  noteListWidth = $state<number>(300);
  sidebarCollapsed = $state<boolean>(false);
  noteListCollapsed = $state<boolean>(false);
  theme = $state<string>('lavender');
  customUiColors = $state<CustomUiColorsSettings>(createEmptyCustomUiColors());
  wordWrap = $state<boolean>(true);
  autoFollowActiveTab = $state<boolean>(true);
  fontSize = $state<number>(15);
  lineHeight = $state<number>(DEFAULT_LINE_HEIGHT);
  paragraphSpacing = $state<number>(DEFAULT_PARAGRAPH_SPACING);
  density = $state<'compact' | 'comfortable' | 'spacious'>('comfortable');
  zoomLevel = $state<number>(100);

  // General Settings Persistence
  startupView = $state<'all' | 'pinned' | 'last_session'>('all');
  confirmTagDelete = $state<boolean>(true);
  confirmPermanentDelete = $state<boolean>(true);

  // Active Formatting Marks for Toolbar
  activeFormatting = $state<{
    bold: boolean;
    italic: boolean;
    underline: boolean;
    strike: boolean;
    highlight: boolean;
    heading: string;
    bulletList: boolean;
    orderedList: boolean;
    taskList: boolean;
    blockquote: boolean;
    codeBlock: boolean;
  }>({
    bold: false,
    italic: false,
    underline: false,
    strike: false,
    highlight: false,
    heading: 'p',
    bulletList: false,
    orderedList: false,
    taskList: false,
    blockquote: false,
    codeBlock: false,
  });

  // Quick Access Counts
  allCount = $state<number>(0);
  pinnedCount = $state<number>(0);
  checklistCount = $state<number>(0);
  trashCount = $state<number>(0);

  // Status Bar
  cursorLine = $state<number>(1);
  cursorCol = $state<number>(1);
  wordCount = $state<number>(0);
  charCount = $state<number>(0);
  saveStatus = $state<'saved' | 'saving' | 'dirty'>('saved');
  vaultPath = $state<string>('');
  dbConnected = $state<boolean>(false);
  vaultMode = $state<VaultMode>('first_launch');
  vaultConfigPath = $state<string | null>(null);
  legacyVaultDetected = $state<string | null>(null);
  previousVaultPath = $state<string | null>(null);
  migrationRecoveryNotice = $state<string | null>(null);
  vaultRuntimeCachePath = $state<string | null>(null);
  vaultDiagnostic = $state<VaultDiagnostic | null>(null);
  isRetryingVault = $state<boolean>(false);
  isMigratingVault = $state<boolean>(false);

  // Modals
  settingsOpen = $state<boolean>(false);
  exportModalOpen = $state<boolean>(false);
  subModalOpen = $state<boolean>(false);
  passwordModalOpen = $state<boolean>(false);
  passwordModalMode = $state<'lock' | 'unlock' | 'remove_lock'>('unlock');
  targetNoteForPassword = $state<NoteSummary | null>(null);
  findReplaceOpen = $state<boolean>(false);

  // Reusable Confirmation Dialog
  confirmModalOpen = $state<boolean>(false);
  confirmOptions = $state<ConfirmDialogOptions | null>(null);
  isConfirmSubmitting = $state<boolean>(false);
  private confirmResolve: ((value: boolean) => void) | null = null;
  private confirmQueue: Array<{ options: ConfirmDialogOptions; resolve: (val: boolean) => void }> = [];
  private confirmRestoreInvoker: HTMLElement | null = null;

  private toNoteSummary(note: NoteSummary | NoteDetail): NoteSummary {
    return {
      id: note.id,
      title: note.title,
      folder_id: note.folder_id,
      folder_name: note.folder_name,
      file_path: note.file_path,
      created_at: note.created_at,
      updated_at: note.updated_at,
      pinned: note.pinned,
      locked: note.locked,
      is_trash: note.is_trash,
      has_checklist: note.has_checklist,
      preview: 'preview' in note ? note.preview : '',
      word_count: note.word_count,
      char_count: note.char_count,
      tags: note.tags,
    };
  }

  private sanitizeLockedSummary<T extends NoteSummary | NoteDetail>(note: T): NoteSummary {
    const authenticated = this.unlockedNoteIds.has(note.id);
    return this.toNoteSummary({
      ...note,
      locked: true,
      preview: authenticated && 'preview' in note ? note.preview : '',
      tags: authenticated ? [...(note.tags ?? [])] : [],
    });
  }

  private scrubLockedNoteFromSnapshots(noteId: string) {
    const scrub = (list: NoteSummary[]): NoteSummary[] => {
      let changed = false;
      const next = list.map((n) => {
        if (n.id === noteId && (!n.locked || n.preview !== '' || n.tags.length > 0)) {
          changed = true;
          return { ...n, locked: true, preview: '', tags: [] };
        }
        return n;
      });
      return changed ? next : list;
    };
    this.notes = scrub(this.notes);
    this.allNotesSnapshot = scrub(this.allNotesSnapshot);
    this.trashNotesSnapshot = scrub(this.trashNotesSnapshot);
  }

  upsertNoteRecord(note: NoteSummary | NoteDetail) {
    // Never retain plaintext content, preview, or unauthenticated tags in frontend metadata cache for locked notes
    const safeRecord: NoteSummary | NoteDetail = note.locked
      ? this.sanitizeLockedSummary(note)
      : note;
    this.openNoteRecords = { ...this.openNoteRecords, [note.id]: safeRecord };
  }

  removeNoteRecord(noteId: string) {
    if (!(noteId in this.openNoteRecords)) return;
    const next = { ...this.openNoteRecords };
    delete next[noteId];
    this.openNoteRecords = next;
  }

  private bumpLockedNoteVersion(noteId: string): number {
    const next = (this.lockedNoteVersions.get(noteId) ?? 0) + 1;
    this.lockedNoteVersions.set(noteId, next);
    return next;
  }

  private getLockedNoteVersion(noteId: string): number {
    return this.lockedNoteVersions.get(noteId) ?? 0;
  }

  private setNoteAuthenticated(noteId: string, authenticated: boolean) {
    const has = this.unlockedNoteIds.has(noteId);
    if (authenticated === has) return;
    const next = new Set(this.unlockedNoteIds);
    if (authenticated) {
      next.add(noteId);
    } else {
      next.delete(noteId);
    }
    this.unlockedNoteIds = next;
  }

  isNoteLocked(noteId: string | null | undefined): boolean {
    if (!noteId) return false;
    return Boolean(this.getNoteRecord(noteId)?.locked);
  }

  isNoteAuthenticated(noteId: string | null | undefined): boolean {
    if (!noteId) return true;
    if (!this.isNoteLocked(noteId)) return true;
    return this.unlockedNoteIds.has(noteId);
  }

  isTabLocked(tab: TabState | null | undefined): boolean {
    return Boolean(tab?.note_id && this.isNoteLocked(tab.note_id));
  }

  isTabLockedAndUnauthenticated(tab: TabState | null | undefined): boolean {
    return Boolean(tab?.note_id && this.isNoteLocked(tab.note_id) && !this.unlockedNoteIds.has(tab.note_id));
  }

  getNoteRecord(noteId: string | null | undefined): NoteSummary | NoteDetail | null {
    if (!noteId) return null;
    return (
      this.openNoteRecords[noteId] ??
      this.allNotesSnapshot.find((n) => n.id === noteId) ??
      this.trashNotesSnapshot.find((n) => n.id === noteId) ??
      this.notes.find((n) => n.id === noteId) ??
      null
    );
  }

  get activeNoteRecord(): NoteSummary | NoteDetail | null {
    return this.getNoteRecord(this.activeTab?.note_id);
  }

  private openPasswordModalForNote(note: NoteSummary, mode: 'lock' | 'unlock' | 'remove_lock') {
    this.targetNoteForPassword = note;
    this.passwordModalMode = mode;
    this.passwordModalOpen = true;
  }

  requestUnlockForNote(note: NoteSummary | NoteDetail) {
    // Deduplicate repeated prompts or active in-flight unlock operations for the same note
    if (this.inFlightUnlocks.has(note.id)) return;
    if (
      this.passwordModalOpen &&
      this.passwordModalMode === 'unlock' &&
      this.targetNoteForPassword?.id === note.id
    ) {
      return;
    }
    this.openPasswordModalForNote(this.sanitizeLockedSummary(note), 'unlock');
  }

  closePasswordModal() {
    this.passwordModalOpen = false;
    this.targetNoteForPassword = null;
  }

  setExportModalOpen(open: boolean) {
    this.exportModalOpen = open;
  }

  setSubModalOpen(open: boolean) {
    this.subModalOpen = open;
  }

  get hasOpenModal(): boolean {
    return (
      this.settingsOpen ||
      this.exportModalOpen ||
      this.passwordModalOpen ||
      this.confirmModalOpen ||
      this.confirmOptions !== null ||
      this.subModalOpen
    );
  }

  pushToast(opts: Omit<ToastMessage, 'id'> & { id?: string }): string {
    const id = opts.id ?? `toast-${Date.now()}-${Math.random().toString(36).slice(2, 6)}`;
    const durationMs = opts.durationMs ?? (opts.type === 'error' ? 6000 : 4000);
    const toast: ToastMessage = {
      ...opts,
      id,
      durationMs,
      actionPending: opts.actionPending ?? false,
    };

    const existingTimer = this.toastTimers.get(id);
    if (existingTimer?.timer) {
      clearTimeout(existingTimer.timer);
      this.toastTimers.delete(id);
    }

    const existsIdx = this.toasts.findIndex((t) => t.id === id);
    if (existsIdx >= 0) {
      const next = [...this.toasts];
      next[existsIdx] = toast;
      this.toasts = next;
    } else {
      this.toasts = [...this.toasts, toast];
    }

    if (durationMs > 0) {
      const timer = setTimeout(() => {
        this.dismissToast(id);
      }, durationMs);
      this.toastTimers.set(id, {
        timer,
        remainingMs: durationMs,
        startedAt: Date.now(),
        paused: false,
      });
    }

    return id;
  }

  dismissToast(id: string) {
    const entry = this.toastTimers.get(id);
    if (entry?.timer) {
      clearTimeout(entry.timer);
    }
    this.toastTimers.delete(id);
    this.toasts = this.toasts.filter((t) => t.id !== id);
    if (this.activeSoftDeleteUndo?.toastId === id) {
      this.activeSoftDeleteUndo = null;
    }
  }

  pauseToast(id: string) {
    const entry = this.toastTimers.get(id);
    if (!entry || entry.paused) return;
    if (entry.timer) {
      clearTimeout(entry.timer);
      entry.timer = null;
    }
    if (entry.startedAt !== null) {
      const elapsed = Date.now() - entry.startedAt;
      entry.remainingMs = Math.max(0, entry.remainingMs - elapsed);
    }
    entry.startedAt = null;
    entry.paused = true;
  }

  resumeToast(id: string) {
    const entry = this.toastTimers.get(id);
    if (!entry || !entry.paused) return;
    const toast = this.toasts.find((t) => t.id === id);
    if (!toast || toast.actionPending) return;
    entry.paused = false;
    if (entry.remainingMs <= 0) {
      this.dismissToast(id);
      return;
    }
    entry.startedAt = Date.now();
    entry.timer = setTimeout(() => {
      this.dismissToast(id);
    }, entry.remainingMs);
  }

  async triggerToastAction(id: string): Promise<void> {
    const toast = this.toasts.find((t) => t.id === id);
    if (!toast || !toast.onAction || toast.actionPending) return;

    const entry = this.toastTimers.get(id);
    if (entry?.timer) {
      clearTimeout(entry.timer);
      entry.timer = null;
    }
    this.toastTimers.delete(id);

    this.toasts = this.toasts.map((t) => (t.id === id ? { ...t, actionPending: true } : t));
    try {
      await toast.onAction();
    } catch (e) {
      this.pushToast({
        type: 'error',
        message: 'Action failed.',
        detail: formatErrorDetail(e),
      });
    } finally {
      this.dismissToast(id);
    }
  }

  private invalidateSoftDeleteUndo(noteId?: string) {
    if (!this.activeSoftDeleteUndo) return;
    if (noteId && this.activeSoftDeleteUndo.noteId !== noteId) return;
    const { toastId } = this.activeSoftDeleteUndo;
    this.activeSoftDeleteUndo = null;
    this.dismissToast(toastId);
  }

  private syncSaveStatus() {
    const active = this.activeTab;
    if (!active) {
      this.saveStatus = 'saved';
      return;
    }
    if (this.savingTabIds.has(active.id)) {
      this.saveStatus = 'saving';
    } else {
      this.saveStatus = active.is_dirty ? 'dirty' : 'saved';
    }
  }

  private recordTabActivation(source: string) {
    this.tabActivationSource = source;
    this.tabActivationSeq += 1;
  }

  private clearAutoSaveTimer(tabId?: string) {
    if (tabId !== undefined) {
      const timer = autoSaveTimers.get(tabId);
      if (timer !== undefined) {
        clearTimeout(timer);
        autoSaveTimers.delete(tabId);
      }
      return;
    }
    for (const timer of autoSaveTimers.values()) {
      clearTimeout(timer);
    }
    autoSaveTimers.clear();
  }

  private isEmptyScratchTab(tab: TabState): boolean {
    if (tab.note_id) return false;
    if (tab.content.trim().length > 0) return false;
    const trimmedTitle = (tab.title || '').trim();
    return trimmedTitle.length === 0 || trimmedTitle === 'Untitled' || trimmedTitle === 'Scratchpad';
  }

  private syncOpenNoteRecordsFromLists(...lists: NoteSummary[][]) {
    const byId = new Map<string, NoteSummary>();
    for (const list of lists) {
      for (const n of list) {
        if (n && n.id) byId.set(n.id, n);
      }
    }
    if (byId.size === 0) return;

    const openNoteIds = new Set<string>();
    for (const tab of this.tabs) {
      if (tab.note_id) openNoteIds.add(tab.note_id);
    }
    if (openNoteIds.size === 0) return;

    let nextRecords: Record<string, NoteSummary | NoteDetail> | null = null;
    for (const noteId of openNoteIds) {
      const fresh = byId.get(noteId);
      if (fresh) {
        if (!nextRecords) nextRecords = { ...this.openNoteRecords };
        nextRecords[noteId] = fresh.locked
          ? this.sanitizeLockedSummary(fresh)
          : fresh;
      }
    }
    if (nextRecords) {
      this.openNoteRecords = nextRecords;
    }
  }

  // Active Tab Derived
  get activeTab(): TabState | null {
    if (!this.activeTabId) return null;
    return this.tabs.find((t) => t.id === this.activeTabId) || null;
  }

  // Filtered Notes Derived
  get displayedNotes(): NoteSummary[] {
    if (this.searchQuery.trim().length > 0) {
      const matchIds = new Set(this.searchResults.map((r) => r.note_id));
      return this.notes.filter((n) => matchIds.has(n.id));
    }
    return this.notes;
  }

  // Obsidian Backlinks Derived (independent of filtered this.notes)
  get currentBacklinks(): NoteSummary[] {
    const active = this.activeTab;
    if (!active || !active.title) return [];
    const title = active.title.toLowerCase();
    const pool =
      this.hasAllNotesSnapshot || this.allNotesSnapshot.length > 0
        ? this.allNotesSnapshot
        : this.notes.filter((n) => !n.is_trash);
    return pool.filter((n) => {
      if (n.is_trash || n.id === active.note_id) return false;
      return n.preview.toLowerCase().includes(`[[${title}`) || n.title.toLowerCase().includes(title);
    });
  }

  async openNoteByTitle(title: string) {
    const trimmedTitle = title.trim();
    if (!trimmedTitle) return;
    const clean = trimmedTitle.toLowerCase();

    let pool = this.allNotesSnapshot;
    try {
      const allActive = await noteService.getNotes(null, null, 'all');
      this.allNotesSnapshot = allActive;
      this.hasAllNotesSnapshot = true;
      pool = allActive;
    } catch {
      if (pool.length === 0) {
        pool = this.notes.filter((n) => !n.is_trash);
      }
    }

    const match = pool.find((n) => !n.is_trash && n.title.trim().toLowerCase() === clean);
    if (match) {
      await this.openNoteInTab(match.id);
    } else {
      try {
        const created = await noteService.createNote(this.selectedFolderId, trimmedTitle, `# ${trimmedTitle}\n\n`);
        this.upsertNoteRecord(created);
        this.searchQuery = '';
        this.searchResults = [];
        this.isSearching = false;
        if (!this.selectedFolderId) {
          this.selectedTag = null;
          this.selectedSmartFolder = 'all';
        }
        await this.loadNotes();
        await this.openNoteInTab(created.id);
      } catch (e) {
        console.error('Failed to create wiki-linked note:', e);
        this.pushToast({
          type: 'error',
          message: 'Failed to create linked note.',
          detail: formatErrorDetail(e),
        });
      }
    }
  }

  private filterNotesFromSnapshots(allNotes: NoteSummary[], trashNotes: NoteSummary[]): NoteSummary[] {
    if (this.selectedSmartFolder === 'trash') {
      return trashNotes;
    }
    let filtered = allNotes;
    if (this.selectedSmartFolder === 'pinned') {
      filtered = filtered.filter((n) => n.pinned);
    } else if (this.selectedSmartFolder === 'checklist') {
      filtered = filtered.filter((n) => n.has_checklist);
    }
    if (this.selectedFolderId) {
      filtered = filtered.filter((n) => n.folder_id === this.selectedFolderId);
    }
    if (this.selectedTag) {
      const targetTag = this.selectedTag.toLowerCase();
      filtered = filtered.filter(
        (n) =>
          (!n.locked || this.unlockedNoteIds.has(n.id)) &&
          n.tags?.some((t) => t.toLowerCase() === targetTag),
      );
    }
    return filtered;
  }

  private applyVaultSnapshots(allNotes: NoteSummary[], trashNotes: NoteSummary[]) {
    this.allNotesSnapshot = allNotes;
    this.hasAllNotesSnapshot = true;
    this.trashNotesSnapshot = trashNotes;
    this.hasVaultNoteIndex = true;
    this.allCount = allNotes.length;
    this.pinnedCount = allNotes.filter((n) => n.pinned).length;
    this.checklistCount = allNotes.filter((n) => n.has_checklist).length;
    this.trashCount = trashNotes.length;
    this.syncOpenNoteRecordsFromLists(allNotes, trashNotes, this.notes);
  }

  async init() {
    this.dbConnected = false;
    this.unlockedNoteIds = new Set();
    this.vaultDiagnostic = null;
    this.previousVaultPath = null;
    this.migrationRecoveryNotice = null;
    this.vaultRuntimeCachePath = null;
    closeConfirmed = false;
    let savedSession: SessionState | null = null;
    let bootstrap: BootstrapPayload | null = null;
    let bootstrapError: unknown = null;

    try {
      bootstrap = await sessionService.bootstrapApp();
    } catch (e) {
      console.warn('Batched bootstrap failed, falling back to individual startup calls:', e);
      bootstrap = null;
      bootstrapError = e;
    }

    if (bootstrap?.vault_status) {
      const vs = bootstrap.vault_status;
      this.vaultMode = vs.mode;
      this.vaultConfigPath = vs.config_path ?? null;
      this.legacyVaultDetected = vs.legacy_vault_detected ?? null;
      this.previousVaultPath = vs.previous_vault_path ?? null;
      this.migrationRecoveryNotice = vs.migration_recovery_notice ?? null;
      this.vaultRuntimeCachePath = vs.runtime_cache_path ?? null;
      this.vaultPath = vs.vault_path || bootstrap.vault_path || '';
      if (vs.migration_recovery_notice) {
        this.pushToast({
          type: 'info',
          message: vs.migration_recovery_notice,
        });
      }
      if (!vs.connected && vs.diagnostic) {
        this.vaultDiagnostic = vs.diagnostic;
        this.folders = [];
        this.tags = [];
        this.notes = [];
        this.tabs = [];
        this.activeTabId = null;
        this.applyTheme(this.theme);
        this.applyDensity(this.density);
        return;
      }
    }

    if (bootstrap) {
      this.vaultPath = bootstrap.vault_path || '';
      this.folders = bootstrap.folders || [];
      this.tags = bootstrap.tags || [];
      savedSession = bootstrap.session;
      if (bootstrap.session_error) {
        console.warn('Failed to load session:', bootstrap.session_error);
        this.pushToast({
          type: 'warning',
          message: 'Could not restore previous session.',
          detail: bootstrap.session_error,
        });
      }
    } else {
      const fallbackStatus = await sessionService.getVaultStatus().catch(() => null);
      if (fallbackStatus) {
        this.vaultMode = fallbackStatus.mode;
        this.vaultConfigPath = fallbackStatus.config_path ?? null;
        this.legacyVaultDetected = fallbackStatus.legacy_vault_detected ?? null;
        this.previousVaultPath = fallbackStatus.previous_vault_path ?? null;
        this.migrationRecoveryNotice = fallbackStatus.migration_recovery_notice ?? null;
        this.vaultRuntimeCachePath = fallbackStatus.runtime_cache_path ?? null;
        this.vaultPath = fallbackStatus.vault_path || '';
        if (fallbackStatus.migration_recovery_notice) {
          this.pushToast({
            type: 'info',
            message: fallbackStatus.migration_recovery_notice,
          });
        }
        if (!fallbackStatus.connected && fallbackStatus.diagnostic) {
          this.vaultDiagnostic = fallbackStatus.diagnostic;
          this.folders = [];
          this.tags = [];
          this.notes = [];
          this.tabs = [];
          this.activeTabId = null;
          this.applyTheme(this.theme);
          this.applyDensity(this.density);
          return;
        }
      }
      const [vaultPathResult, , , sessionResult] = await Promise.all([
        sessionService.getVaultPath().catch((e) => {
          console.warn('Could not get vault path:', e);
          return '';
        }),
        this.loadFolders(),
        this.loadTags(),
        sessionService.getSession().catch((e) => {
          console.warn('Failed to load session:', e);
          this.pushToast({
            type: 'warning',
            message: 'Could not restore previous session.',
            detail: formatErrorDetail(e),
          });
          return null;
        }),
      ]);
      this.vaultPath = vaultPathResult || this.vaultPath;
      savedSession = sessionResult;
    }

    // Apply startup view, filters, density, zoom, sort, and theme BEFORE initial note view hydration
    if (savedSession && savedSession.tabs && savedSession.tabs.length > 0) {
      this.sidebarWidth = clampSessionWidth(
        savedSession.sidebar_width,
        SIDEBAR_MIN_WIDTH,
        SIDEBAR_MAX_WIDTH,
        SIDEBAR_DEFAULT_WIDTH,
      );
      this.noteListWidth = clampSessionWidth(
        savedSession.note_list_width,
        NOTELIST_MIN_WIDTH,
        NOTELIST_MAX_WIDTH,
        NOTELIST_DEFAULT_WIDTH,
      );
      this.sidebarCollapsed = savedSession.sidebar_collapsed || false;
      this.noteListCollapsed = savedSession.note_list_collapsed || false;
      this.startupView = savedSession.startup_view || 'all';
      this.confirmTagDelete = savedSession.confirm_tag_delete !== false;
      this.confirmPermanentDelete = savedSession.confirm_permanent_delete !== false;

      if (this.startupView === 'all') {
        this.selectedSmartFolder = 'all';
        this.selectedFolderId = null;
        this.selectedTag = null;
      } else if (this.startupView === 'pinned') {
        this.selectedSmartFolder = 'pinned';
        this.selectedFolderId = null;
        this.selectedTag = null;
      } else {
        this.selectedFolderId = savedSession.selected_folder_id;
        this.selectedTag = savedSession.selected_tag;
        this.selectedSmartFolder = (savedSession.selected_folder_id || savedSession.selected_tag) ? null : (savedSession.selected_smart_folder || 'all');
      }

      this.theme = savedSession.theme || 'lavender';
      this.customUiColors = sanitizeCustomUiColors(savedSession.custom_ui_colors);
      this.viewMode = savedSession.view_mode || 'list';
      this.wordWrap = savedSession.word_wrap !== false;
      this.autoFollowActiveTab = savedSession.auto_follow_active_tab !== false;
      this.fontSize = savedSession.font_size || 15;
      this.lineHeight = clampLineHeight(savedSession.line_height);
      this.paragraphSpacing = clampParagraphSpacing(savedSession.paragraph_spacing);
      this.density = savedSession.density === 'compact' || savedSession.density === 'spacious' ? savedSession.density : 'comfortable';
      this.sortBy = savedSession.sort_by === 'created' || savedSession.sort_by === 'title' || savedSession.sort_by === 'updated' ? savedSession.sort_by : 'updated';
      this.zoomLevel = typeof savedSession.zoom_level === 'number' && Number.isFinite(savedSession.zoom_level) ? clampZoom(savedSession.zoom_level) : 100;
    } else if (savedSession) {
      this.sidebarWidth = clampSessionWidth(
        savedSession.sidebar_width,
        SIDEBAR_MIN_WIDTH,
        SIDEBAR_MAX_WIDTH,
        SIDEBAR_DEFAULT_WIDTH,
      );
      this.noteListWidth = clampSessionWidth(
        savedSession.note_list_width,
        NOTELIST_MIN_WIDTH,
        NOTELIST_MAX_WIDTH,
        NOTELIST_DEFAULT_WIDTH,
      );
      this.sidebarCollapsed = savedSession.sidebar_collapsed || false;
      this.noteListCollapsed = savedSession.note_list_collapsed || false;
      this.startupView = savedSession.startup_view || 'all';
      this.confirmTagDelete = savedSession.confirm_tag_delete !== false;
      this.confirmPermanentDelete = savedSession.confirm_permanent_delete !== false;

      if (this.startupView === 'all') {
        this.selectedSmartFolder = 'all';
        this.selectedFolderId = null;
        this.selectedTag = null;
      } else if (this.startupView === 'pinned') {
        this.selectedSmartFolder = 'pinned';
        this.selectedFolderId = null;
        this.selectedTag = null;
      } else {
        this.selectedFolderId = savedSession.selected_folder_id;
        this.selectedTag = savedSession.selected_tag;
        this.selectedSmartFolder = (savedSession.selected_folder_id || savedSession.selected_tag) ? null : (savedSession.selected_smart_folder || 'all');
      }

      this.theme = savedSession.theme || 'lavender';
      this.customUiColors = sanitizeCustomUiColors(savedSession.custom_ui_colors);
      this.viewMode = savedSession.view_mode || 'list';
      this.wordWrap = savedSession.word_wrap !== false;
      this.autoFollowActiveTab = savedSession.auto_follow_active_tab !== false;
      this.fontSize = savedSession.font_size || 15;
      this.lineHeight = clampLineHeight(savedSession.line_height);
      this.paragraphSpacing = clampParagraphSpacing(savedSession.paragraph_spacing);
      this.density = savedSession.density === 'compact' || savedSession.density === 'spacious' ? savedSession.density : 'comfortable';
      this.sortBy = savedSession.sort_by === 'created' || savedSession.sort_by === 'title' || savedSession.sort_by === 'updated' ? savedSession.sort_by : 'updated';
      this.zoomLevel = typeof savedSession.zoom_level === 'number' && Number.isFinite(savedSession.zoom_level) ? clampZoom(savedSession.zoom_level) : 100;
    }

    if (
      bootstrap &&
      this.selectedTag &&
      !this.tags.some((t) => t.name.toLowerCase() === this.selectedTag!.toLowerCase())
    ) {
      this.selectedTag = null;
      this.selectedSmartFolder = 'all';
    }

    this.applyTheme(this.theme);
    this.applyDensity(this.density);

    if (bootstrap) {
      const allNotes = bootstrap.all_notes || [];
      const trashNotes = bootstrap.trash_notes || [];
      this.notes = this.filterNotesFromSnapshots(allNotes, trashNotes);
      this.applyVaultSnapshots(allNotes, trashNotes);
      this.dbConnected = this.vaultPath.trim().length > 0;
    } else {
      const notesLoaded = await this.loadNotes(false);
      this.dbConnected = this.vaultPath.trim().length > 0 && notesLoaded;
      if (bootstrapError !== null && !this.dbConnected && !this.vaultDiagnostic) {
        this.vaultDiagnostic = {
          kind: 'corrupted_database',
          title: 'Vault initialization failed',
          message: 'Notebox could not connect to your vault during startup.',
          detail: formatErrorDetail(bootstrapError),
          path: this.vaultPath || null,
          config_path: this.vaultConfigPath,
          can_retry: true,
        };
        this.folders = [];
        this.tags = [];
        this.notes = [];
        this.tabs = [];
        this.activeTabId = null;
        return;
      }
    }

    // Restore tabs after vault note index is loaded so purged & locked tabs are handled safely
    let restored = false;
    let lockedPromptTarget: NoteSummary | null = null;
    if (savedSession && savedSession.tabs && savedSession.tabs.length > 0) {
      const existingById = new Map<string, NoteSummary>();
      if (this.hasVaultNoteIndex) {
        for (const n of this.allNotesSnapshot) existingById.set(n.id, n);
        for (const n of this.trashNotesSnapshot) existingById.set(n.id, n);
      }

      const validTabs: TabState[] = savedSession.tabs
        .filter((t) => {
          if (!t || typeof t !== 'object') return false;
          if (t.note_id === null) return true;
          if (!this.hasVaultNoteIndex || !existingById.has(t.note_id)) return false;
          const matched = existingById.get(t.note_id);
          if (matched?.locked) {
            if (savedSession?.active_tab_id === t.id) {
              lockedPromptTarget = matched;
            }
            return false;
          }
          return true;
        })
        .map((t) => ({
          ...t,
          cursor_line: Number.isFinite(t.cursor_line) && t.cursor_line >= 1 ? Math.floor(t.cursor_line) : 1,
          cursor_ch: Number.isFinite(t.cursor_ch) && t.cursor_ch >= 1 ? Math.floor(t.cursor_ch) : 1,
          scroll_top: Number.isFinite(t.scroll_top) && t.scroll_top >= 0 ? t.scroll_top : 0,
        }));

      this.tabs = validTabs;
      const hasValidActive =
        savedSession.active_tab_id !== null &&
        validTabs.some((t) => t.id === savedSession.active_tab_id);
      this.activeTabId = hasValidActive ? savedSession.active_tab_id : (validTabs[0]?.id ?? null);
      if (this.activeTabId) {
        this.recordTabActivation('session-restore');
      }

      if (validTabs.length > 0) {
        const restoredRecords: Record<string, NoteSummary | NoteDetail> = {};
        for (const t of validTabs) {
          if (t.note_id && existingById.has(t.note_id)) {
            restoredRecords[t.note_id] = existingById.get(t.note_id)!;
          }
        }
        this.openNoteRecords = restoredRecords;
        restored = true;
      }
    }

    // If no session restored, open the first unlocked note or create a scratch tab
    if (!restored || this.tabs.length === 0) {
      const firstOpenable = this.notes.find((n) => !n.locked) ?? this.notes[0];
      if (firstOpenable) {
        const preloaded = bootstrap?.initial_note;
        if (preloaded && preloaded.id === firstOpenable.id && !preloaded.locked) {
          this.upsertNoteRecord(preloaded);
          const newTab: TabState = {
            id: 'tab-' + Date.now() + '-' + Math.random().toString(36).substring(2, 6),
            note_id: preloaded.id,
            title: preloaded.title,
            content: preloaded.content,
            is_dirty: false,
            cursor_line: 1,
            cursor_ch: 1,
            scroll_top: 0,
          };
          this.tabs = [newTab];
          this.activeTabId = newTab.id;
          this.recordTabActivation('initial-note');
        } else {
          await this.openNoteInTab(firstOpenable.id);
        }
      } else {
        this.createScratchTab('Scratchpad');
      }
    }

    if (lockedPromptTarget) {
      this.requestUnlockForNote(lockedPromptTarget);
    }

    this.syncSaveStatus();
  }

  async retryVaultConnection(): Promise<boolean> {
    if (this.isRetryingVault) return false;
    this.isRetryingVault = true;
    try {
      const status = await sessionService.retryVaultConnection();
      if (status) {
        this.vaultMode = status.mode;
        this.vaultConfigPath = status.config_path ?? null;
        this.legacyVaultDetected = status.legacy_vault_detected ?? null;
        this.previousVaultPath = status.previous_vault_path ?? null;
        this.migrationRecoveryNotice = status.migration_recovery_notice ?? null;
        this.vaultRuntimeCachePath = status.runtime_cache_path ?? null;
        this.vaultPath = status.vault_path || '';
        this.vaultDiagnostic = status.diagnostic ?? null;
      }
      await this.init();
      return this.dbConnected && !this.vaultDiagnostic;
    } finally {
      this.isRetryingVault = false;
    }
  }

  async getMigrationPreflight(): Promise<MigrationPreflightReport> {
    return sessionService.getMigrationPreflight();
  }

  async migrateLegacyVault(): Promise<boolean> {
    if (this.isMigratingVault) return false;
    this.isMigratingVault = true;
    try {
      this.clearAutoSaveTimer();
      for (const tab of this.tabs) {
        if (tab.is_dirty && !this.isEmptyScratchTab(tab)) {
          const saved = await this.saveTab(tab.id);
          if (!saved) {
            this.pushToast({
              type: 'error',
              message: 'Save pending note changes before migrating vault.',
            });
            return false;
          }
        }
      }
      await this.persistSession();

      const res = await sessionService.runVaultMigration();
      this.unlockedNoteIds = new Set();
      await this.init();
      this.pushToast({
        type: 'success',
        message: `Migrated ${res.result.files_copied} files cleanly to installed vault storage.`,
        detail: `Original vault preserved at ${res.result.source_path}`,
      });
      return true;
    } catch (e) {
      this.pushToast({
        type: 'error',
        message: 'Vault migration failed.',
        detail: formatErrorDetail(e),
      });
      return false;
    } finally {
      this.isMigratingVault = false;
    }
  }

  async rollbackVaultMigration(): Promise<boolean> {
    if (this.isMigratingVault) return false;
    this.isMigratingVault = true;
    try {
      const res = await sessionService.rollbackVaultMigration();
      this.unlockedNoteIds = new Set();
      await this.init();
      this.pushToast({
        type: 'info',
        message: `Restored previous vault at ${res.result.restored_vault_path}.`,
        detail: res.result.archived_destination_path
          ? `Previous destination archived to ${res.result.archived_destination_path}`
          : undefined,
      });
      return true;
    } catch (e) {
      this.pushToast({
        type: 'error',
        message: 'Vault rollback failed.',
        detail: formatErrorDetail(e),
      });
      return false;
    } finally {
      this.isMigratingVault = false;
    }
  }

  applyTheme(theme: string) {
    let resolved = theme;
    if (theme === 'system') {
      if (typeof window !== 'undefined' && window.matchMedia && window.matchMedia('(prefers-color-scheme: dark)').matches) {
        resolved = 'midnight';
      } else {
        resolved = 'lavender';
      }
    } else if (theme === 'light') {
      resolved = 'lavender';
    } else if (theme === 'dark') {
      resolved = 'midnight';
    }
    this.theme = resolved;
    if (typeof document !== 'undefined') {
      document.documentElement.setAttribute('data-theme', resolved);
      document.documentElement.removeAttribute?.('data-theme-pending');
      document.documentElement.style?.removeProperty('background-color');
    }
    try {
      if (typeof window !== 'undefined' && typeof window.localStorage?.setItem === 'function') {
        window.localStorage.setItem('notebox:theme', resolved);
      }
    } catch {}
    this.applyCustomUiColors(normalizeBaseThemeId(resolved));
  }

  get activeBaseThemeId(): BaseThemeId {
    return normalizeBaseThemeId(this.theme);
  }

  get currentThemeCustomization(): ThemeColorCustomization | null {
    return this.customUiColors.perTheme[this.activeBaseThemeId] ?? null;
  }

  get isCurrentThemeCustomized(): boolean {
    const base = this.activeBaseThemeId;
    return (
      this.customUiColors.activeOverrideTheme === base &&
      Boolean(this.customUiColors.perTheme[base]?.enabled)
    );
  }

  get hasSavedCustomColorsForCurrentTheme(): boolean {
    const entry = this.customUiColors.perTheme[this.activeBaseThemeId];
    return Boolean(entry && (entry.simpleAccent || Object.keys(entry.tokens).length > 0));
  }

  get effectiveColorTokens(): Record<CustomColorTokenKey, string> {
    const base = this.activeBaseThemeId;
    const custom =
      this.customUiColors.activeOverrideTheme === base
        ? this.customUiColors.perTheme[base] ?? null
        : null;
    return resolveEffectiveTokens(base, custom);
  }

  get customPaletteContrast() {
    return evaluatePaletteContrast(this.effectiveColorTokens);
  }

  applyCustomUiColors(baseTheme: BaseThemeId = this.activeBaseThemeId) {
    const custom =
      this.customUiColors.activeOverrideTheme === baseTheme
        ? this.customUiColors.perTheme[baseTheme] ?? null
        : null;
    const vars = buildCustomCssVars(baseTheme, custom);
    const hasVars = Object.keys(vars).length > 0;

    if (typeof document !== 'undefined' && document.documentElement?.style) {
      const style = document.documentElement.style;
      for (const cssVar of ALL_CUSTOMIZABLE_CSS_VARS) {
        style.removeProperty(cssVar);
      }
      if (hasVars) {
        for (const [cssVar, val] of Object.entries(vars)) {
          style.setProperty(cssVar, val);
        }
      }
    }

    try {
      if (typeof window !== 'undefined' && window.localStorage) {
        if (hasVars && typeof window.localStorage.setItem === 'function') {
          window.localStorage.setItem(
            'notebox:custom-ui-vars',
            JSON.stringify({ theme: baseTheme, vars }),
          );
        } else if (typeof window.localStorage.removeItem === 'function') {
          window.localStorage.removeItem('notebox:custom-ui-vars');
        }
      }
    } catch {}
  }

  setCustomColorMode(mode: CustomColorMode) {
    const base = this.activeBaseThemeId;
    const existing = this.customUiColors.perTheme[base];
    const nextEntry: ThemeColorCustomization = existing
      ? { ...existing, mode }
      : { enabled: false, mode, tokens: {} };
    this.customUiColors = {
      ...this.customUiColors,
      perTheme: {
        ...this.customUiColors.perTheme,
        [base]: nextEntry,
      },
    };
    this.applyCustomUiColors(base);
    this.scheduleSessionSave();
  }

  setSimpleCustomAccent(rawHex: string): boolean {
    const parsed = parseHexColor(rawHex);
    if (!parsed) return false;
    const base = this.activeBaseThemeId;
    const existing = this.customUiColors.perTheme[base];
    const nextEntry: ThemeColorCustomization = {
      enabled: true,
      mode: 'simple',
      simpleAccent: parsed,
      tokens: existing?.tokens ? { ...existing.tokens } : {},
    };
    this.customUiColors = {
      activeOverrideTheme: base,
      perTheme: {
        ...this.customUiColors.perTheme,
        [base]: nextEntry,
      },
    };
    this.applyCustomUiColors(base);
    this.scheduleSessionSave();
    return true;
  }

  setCustomColorToken(key: CustomColorTokenKey, rawHex: string): boolean {
    const parsed = parseHexColor(rawHex);
    if (!parsed) return false;
    const base = this.activeBaseThemeId;
    const existing = this.customUiColors.perTheme[base];
    const nextTokens = {
      ...(existing?.tokens ?? {}),
      [key]: parsed,
    };
    const nextEntry: ThemeColorCustomization = {
      enabled: true,
      mode: 'advanced',
      ...(existing?.simpleAccent ? { simpleAccent: existing.simpleAccent } : {}),
      tokens: nextTokens,
    };
    this.customUiColors = {
      activeOverrideTheme: base,
      perTheme: {
        ...this.customUiColors.perTheme,
        [base]: nextEntry,
      },
    };
    this.applyCustomUiColors(base);
    this.scheduleSessionSave();
    return true;
  }

  resetCustomColorToken(key: CustomColorTokenKey) {
    const base = this.activeBaseThemeId;
    const existing = this.customUiColors.perTheme[base];
    if (!existing) return;

    if (existing.mode === 'simple' && key === 'accent') {
      const hasAdvTokens = Object.keys(existing.tokens).length > 0;
      if (!hasAdvTokens) {
        this.resetCustomPaletteForCurrentTheme();
        return;
      }
      const nextEntry: ThemeColorCustomization = {
        ...existing,
        enabled: false,
        simpleAccent: undefined,
      };
      this.customUiColors = {
        activeOverrideTheme:
          this.customUiColors.activeOverrideTheme === base
            ? null
            : this.customUiColors.activeOverrideTheme,
        perTheme: {
          ...this.customUiColors.perTheme,
          [base]: nextEntry,
        },
      };
      this.applyCustomUiColors(base);
      this.scheduleSessionSave();
      return;
    }

    const nextTokens = { ...existing.tokens };
    delete nextTokens[key];
    const hasRemaining = Object.keys(nextTokens).length > 0;

    const nextPerTheme = { ...this.customUiColors.perTheme };
    if (!hasRemaining && !existing.simpleAccent) {
      delete nextPerTheme[base];
    } else {
      nextPerTheme[base] = {
        ...existing,
        enabled: hasRemaining,
        tokens: nextTokens,
      };
    }

    this.customUiColors = {
      activeOverrideTheme: hasRemaining ? base : null,
      perTheme: nextPerTheme,
    };
    this.applyCustomUiColors(base);
    this.scheduleSessionSave();
  }

  applySavedCustomColorsForCurrentTheme() {
    const base = this.activeBaseThemeId;
    const existing = this.customUiColors.perTheme[base];
    if (!existing) return;
    const hasContent = Boolean(existing.simpleAccent) || Object.keys(existing.tokens).length > 0;
    if (!hasContent) return;
    const resolvedMode: CustomColorMode =
      existing.mode === 'simple' && existing.simpleAccent
        ? 'simple'
        : Object.keys(existing.tokens).length > 0
          ? 'advanced'
          : 'simple';
    this.customUiColors = {
      activeOverrideTheme: base,
      perTheme: {
        ...this.customUiColors.perTheme,
        [base]: {
          ...existing,
          enabled: true,
          mode: resolvedMode,
        },
      },
    };
    this.applyCustomUiColors(base);
    this.scheduleSessionSave();
  }

  restoreThemeDefaults() {
    const base = this.activeBaseThemeId;
    const existing = this.customUiColors.perTheme[base];
    const nextPerTheme = { ...this.customUiColors.perTheme };
    if (existing) {
      nextPerTheme[base] = {
        ...existing,
        enabled: false,
      };
    }
    this.customUiColors = {
      activeOverrideTheme: null,
      perTheme: nextPerTheme,
    };
    this.applyCustomUiColors(base);
    this.scheduleSessionSave();
  }

  resetCustomPaletteForCurrentTheme() {
    const base = this.activeBaseThemeId;
    const nextPerTheme = { ...this.customUiColors.perTheme };
    delete nextPerTheme[base];
    this.customUiColors = {
      activeOverrideTheme:
        this.customUiColors.activeOverrideTheme === base
          ? null
          : this.customUiColors.activeOverrideTheme,
      perTheme: nextPerTheme,
    };
    this.applyCustomUiColors(base);
    this.scheduleSessionSave();
  }

  fixCustomPaletteContrast() {
    const effective = this.effectiveColorTokens;
    const base = this.activeBaseThemeId;
    const existing = this.customUiColors.perTheme[base];
    const nextTokens = { ...(existing?.tokens ?? {}) };

    // Choose high-contrast primary text relative to Primary Background first;
    // if Surface sits in an opposite luminance polarity that conflicts with >= 4.5:1,
    // also adjust Surface so both background and cards stay readable together.
    const fixedPrimary = ensureAccessibleFgForBg(effective.textPrimary, effective.bgPrimary, 4.5);
    let nextSurface = effective.surface;
    if (contrastRatio(fixedPrimary, nextSurface) < 4.5) {
      nextSurface = mixHex(effective.bgPrimary, fixedPrimary, 0.04);
      nextTokens.surface = nextSurface;
    }

    const fixedSecondary = ensureAccessibleFgForBg(
      effective.textSecondary,
      effective.bgPrimary,
      4.5,
    );
    const tunedSecondary = mixHex(fixedSecondary, fixedPrimary, 0.12);
    nextTokens.textPrimary = fixedPrimary;
    nextTokens.textSecondary = tunedSecondary;

    this.customUiColors = {
      activeOverrideTheme: base,
      perTheme: {
        ...this.customUiColors.perTheme,
        [base]: {
          enabled: true,
          mode: 'advanced',
          ...(existing?.simpleAccent ? { simpleAccent: existing.simpleAccent } : {}),
          tokens: nextTokens,
        },
      },
    };
    this.applyCustomUiColors(base);
    this.scheduleSessionSave();
  }

  applyDensity(density: string) {
    const resolved: 'compact' | 'comfortable' | 'spacious' =
      density === 'compact' || density === 'spacious' ? density : 'comfortable';
    this.density = resolved;
    if (typeof document !== 'undefined') {
      document.documentElement.setAttribute('data-density', resolved);
    }
    try {
      if (typeof window !== 'undefined' && typeof window.localStorage?.setItem === 'function') {
        window.localStorage.setItem('notebox:density', resolved);
      }
    } catch {}
  }

  setDensity(density: 'compact' | 'comfortable' | 'spacious') {
    this.applyDensity(density);
    this.scheduleSessionSave();
  }

  setLineHeight(value: number) {
    this.lineHeight = clampLineHeight(value);
    this.scheduleSessionSave();
  }

  setParagraphSpacing(value: number) {
    this.paragraphSpacing = clampParagraphSpacing(value);
    this.scheduleSessionSave();
  }

  setAutoFollowActiveTab(enabled: boolean) {
    this.autoFollowActiveTab = Boolean(enabled);
    this.scheduleSessionSave();
  }

  setTheme(themeId: string) {
    // Selecting a predefined theme restores that theme's pure default palette
    // while keeping per-theme saved custom overrides available.
    if (this.customUiColors.activeOverrideTheme !== null) {
      this.customUiColors = {
        ...this.customUiColors,
        activeOverrideTheme: null,
      };
    }
    this.applyTheme(themeId);
    this.scheduleSessionSave();
  }

  toggleTheme() {
    const paletteOrder = ['warm-paper', 'midnight', 'forest', 'ocean', 'lavender', 'sunset'];
    const currentIndex = paletteOrder.indexOf(this.theme);
    const next = paletteOrder[(currentIndex + 1) % paletteOrder.length];
    this.setTheme(next);
  }

  toggleSidebar() {
    this.sidebarCollapsed = !this.sidebarCollapsed;
    this.scheduleSessionSave();
  }

  async loadFolders() {
    try {
      this.folders = await folderService.getFolders();
    } catch (e) {
      console.error('Failed to load folders:', e);
      this.pushToast({
        type: 'error',
        message: 'Failed to load folders.',
        detail: formatErrorDetail(e),
      });
    }
  }

  async loadTags() {
    try {
      this.tags = await tagService.getTags();
    } catch (e) {
      console.error('Failed to load tags:', e);
      this.pushToast({
        type: 'error',
        message: 'Failed to load tags.',
        detail: formatErrorDetail(e),
      });
    }
  }

  async loadSmartFolders() {
    try {
      this.smartFolders = await folderService.getSmartFolders();
    } catch (e) {
      console.error('Failed to load smart folders:', e);
      this.pushToast({
        type: 'error',
        message: 'Failed to load smart folders.',
        detail: formatErrorDetail(e),
      });
    }
  }

  async loadCounts(
    preloadedAll?: NoteSummary[] | null,
    preloadedTrash?: NoteSummary[] | null,
    refreshTags: boolean = true,
  ) {
    try {
      const [all, trash] = await Promise.all([
        preloadedAll ? Promise.resolve(preloadedAll) : noteService.getNotes(null, null, 'all'),
        preloadedTrash ? Promise.resolve(preloadedTrash) : noteService.getNotes(null, null, 'trash'),
        refreshTags ? this.loadTags() : Promise.resolve(),
      ]);
      this.applyVaultSnapshots(all, trash);
    } catch (e) {
      console.warn('Failed to load counts:', e);
    }
  }

  async loadNotes(refreshTags: boolean = true): Promise<boolean> {
    const seq = ++this.loadNotesSeq;
    try {
      const fid = this.selectedFolderId;
      const tag = this.selectedTag;
      const filterType = this.selectedSmartFolder;
      const loaded = await noteService.getNotes(fid, tag, filterType, this.sortBy);
      if (seq !== this.loadNotesSeq) return true;
      this.notes = loaded;
      const isAllQuery = fid === null && tag === null && (filterType === 'all' || filterType === null);
      const isTrashQuery = filterType === 'trash';
      await this.loadCounts(
        isAllQuery ? loaded : null,
        isTrashQuery ? loaded : null,
        refreshTags,
      );
      return true;
    } catch (e) {
      console.error('Failed to load notes:', e);
      this.pushToast({
        type: 'error',
        message: 'Failed to load notes.',
        detail: formatErrorDetail(e),
      });
      return false;
    }
  }

  clearSearch() {
    ++this.searchSeq;
    this.searchQuery = '';
    this.searchResults = [];
    this.isSearching = false;
  }

  async selectFolder(folderId: string | null) {
    this.clearSearch();
    this.selectedFolderId = folderId;
    this.selectedTag = null;
    this.selectedSmartFolder = null;
    await this.loadNotes();
    this.scheduleSessionSave();
  }

  async selectTag(tagName: string | null) {
    this.clearSearch();
    this.selectedTag = tagName;
    this.selectedFolderId = null;
    this.selectedSmartFolder = null;
    await this.loadNotes();
    this.scheduleSessionSave();
  }

  async setSortBy(sort: SortOption) {
    this.sortBy = sort;
    await this.loadNotes();
    this.scheduleSessionSave();
  }

  async refreshAfterFolderChange(deletedFolderId?: string) {
    if (deletedFolderId && this.selectedFolderId === deletedFolderId) {
      await this.selectSmartFolder('all');
    } else {
      await this.loadNotes();
    }
    await this.loadFolders();
    this.scheduleSessionSave();
  }

  async updateTag(id: string, name?: string, color?: string): Promise<Tag> {
    const existingTag = this.tags.find((t) => t.id === id);
    const oldName = existingTag?.name;

    const updated = await tagService.updateTag(id, name, color);

    // If active tag filter was the renamed tag, update active filter name
    if (oldName && this.selectedTag && this.selectedTag.toLowerCase() === oldName.toLowerCase() && name) {
      this.selectedTag = updated.name;
    }

    await this.loadTags();
    await this.loadNotes();
    this.scheduleSessionSave();
    return updated;
  }

  async deleteTag(id: string): Promise<void> {
    const tagToDelete = this.tags.find((t) => t.id === id);
    await tagService.deleteTag(id);

    // If active tag was deleted, clear active filter and return to All Notes
    if (tagToDelete && this.selectedTag && this.selectedTag.toLowerCase() === tagToDelete.name.toLowerCase()) {
      this.selectedTag = null;
      this.selectedSmartFolder = 'all';
    }

    await this.loadTags();
    await this.loadNotes();
    this.scheduleSessionSave();
  }

  async selectSmartFolder(filterType: string) {
    this.clearSearch();
    this.selectedSmartFolder = filterType;
    this.selectedFolderId = null;
    this.selectedTag = null;
    await this.loadNotes();
    this.scheduleSessionSave();
  }

  async executeSearch(query: string) {
    this.searchQuery = query;
    const seq = ++this.searchSeq;
    if (query.trim().length === 0) {
      this.searchResults = [];
      this.isSearching = false;
      return;
    }
    this.isSearching = true;
    try {
      const results = await searchService.searchNotes(query, this.selectedFolderId);
      if (seq === this.searchSeq) {
        this.searchResults = results;
      }
    } catch (e) {
      console.error('Search failed:', e);
      if (seq === this.searchSeq) {
        this.searchResults = [];
        this.pushToast({
          type: 'error',
          message: 'Search failed.',
          detail: formatErrorDetail(e),
        });
      }
    } finally {
      if (seq === this.searchSeq) {
        this.isSearching = false;
      }
    }
  }

  // Tabs management
  createScratchTab(title: string = 'Untitled') {
    if (this.activeTabId) {
      this.flushOutgoingTab(this.activeTabId);
    }
    const newTab: TabState = {
      id: 'tab-' + Date.now() + '-' + Math.random().toString(36).substring(2, 6),
      note_id: null,
      title,
      content: '',
      is_dirty: false,
      cursor_line: 1,
      cursor_ch: 1,
      scroll_top: 0,
    };
    this.tabs.push(newTab);
    this.activeTabId = newTab.id;
    this.recordTabActivation('new-tab');
    this.resetFormatting();
    this.syncSaveStatus();
    this.scheduleSessionSave();
  }

  private relockNoteSession(
    noteId: string,
    options?: { closeTabs?: boolean; skipFlush?: boolean },
  ): Promise<void> {
    const version = this.bumpLockedNoteVersion(noteId);
    const wasAuthenticated = this.unlockedNoteIds.has(noteId);
    const matchingTabs = this.tabs.filter((t) => t.note_id === noteId);
    const matchingTabIds = matchingTabs.map((t) => t.id);
    const flushPromises: Promise<boolean>[] = [];

    for (const t of matchingTabs) {
      this.clearAutoSaveTimer(t.id);
      if (!options?.skipFlush && wasAuthenticated && t.is_dirty && !this.isEmptyScratchTab(t)) {
        const detachedSnapshot: TabState = { ...t };
        flushPromises.push(this.saveTab(t.id, detachedSnapshot));
      }
      // Immediately scrub cached plaintext from frontend tab state
      t.content = '';
      t.is_dirty = false;
    }

    // Immediately revoke frontend authentication and scrub metadata/undo caches
    this.setNoteAuthenticated(noteId, false);
    this.scrubLockedNoteFromSnapshots(noteId);
    const existingRecord = this.openNoteRecords[noteId];
    if (existingRecord) {
      this.upsertNoteRecord(this.sanitizeLockedSummary(existingRecord));
    }
    if (this.lastSoftDeletedNote?.noteId === noteId && this.lastSoftDeletedNote.tabSnapshot) {
      this.lastSoftDeletedNote = {
        ...this.lastSoftDeletedNote,
        tabSnapshot: {
          ...this.lastSoftDeletedNote.tabSnapshot,
          content: '',
          is_dirty: false,
        },
      };
    }

    if (options?.closeTabs && matchingTabIds.length > 0) {
      this.removeTabsByIds(matchingTabIds);
    }

    const prevRelock = this.pendingRelocks.get(noteId);
    const relockPromise = (async () => {
      if (prevRelock) {
        await prevRelock.catch(() => {});
      }
      if (flushPromises.length > 0) {
        await Promise.allSettled(flushPromises);
      }
      for (const tid of matchingTabIds) {
        const inFlight = inFlightSaves.get(tid);
        if (inFlight) {
          await inFlight.catch(() => {});
        }
      }
      if (this.getLockedNoteVersion(noteId) === version) {
        try {
          await noteService.relockNote(noteId);
          await this.loadTags();
          if (
            this.selectedTag &&
            !this.tags.some((t) => t.name.toLowerCase() === this.selectedTag!.toLowerCase())
          ) {
            this.selectedTag = null;
            this.selectedSmartFolder = 'all';
            await this.loadNotes(false);
          }
        } catch (err) {
          console.warn('Failed to revoke backend unlock key:', err);
        }
      }
    })();

    this.pendingRelocks.set(noteId, relockPromise);
    void relockPromise.finally(() => {
      if (this.pendingRelocks.get(noteId) === relockPromise) {
        this.pendingRelocks.delete(noteId);
      }
    });

    return relockPromise;
  }

  private flushOutgoingTab(outgoingTabId: string | null) {
    if (!outgoingTabId) return;
    this.clearAutoSaveTimer(outgoingTabId);
    const outgoing = this.tabs.find((t) => t.id === outgoingTabId);
    if (!outgoing) return;
    if (outgoing.note_id && this.isNoteLocked(outgoing.note_id)) {
      void this.relockNoteSession(outgoing.note_id, { closeTabs: false });
      return;
    }
    if (outgoing.is_dirty && !this.isEmptyScratchTab(outgoing)) {
      void this.saveTab(outgoing.id);
    }
  }

  private findSafeNextActiveTabId(preferredIndex: number): string | null {
    if (this.tabs.length === 0) return null;
    const start = Math.min(Math.max(0, preferredIndex), this.tabs.length - 1);
    for (let offset = 0; offset < this.tabs.length; offset++) {
      const right = start + offset;
      if (right < this.tabs.length && !this.isTabLockedAndUnauthenticated(this.tabs[right])) {
        return this.tabs[right].id;
      }
      const left = start - offset;
      if (offset > 0 && left >= 0 && !this.isTabLockedAndUnauthenticated(this.tabs[left])) {
        return this.tabs[left].id;
      }
    }
    return null;
  }

  private removeTabsByIds(tabIds: string[]) {
    if (tabIds.length === 0) return;
    const idSet = new Set(tabIds);
    const activeWasClosed = this.activeTabId !== null && idSet.has(this.activeTabId);
    const prevActiveIndex = activeWasClosed ? this.tabs.findIndex((t) => t.id === this.activeTabId) : -1;

    const removedNoteIds = new Set<string>();
    for (const t of this.tabs) {
      if (idSet.has(t.id)) {
        this.clearAutoSaveTimer(t.id);
        if (t.note_id) removedNoteIds.add(t.note_id);
      }
    }

    this.tabs = this.tabs.filter((t) => !idSet.has(t.id));

    for (const noteId of removedNoteIds) {
      if (!this.tabs.some((t) => t.note_id === noteId)) {
        this.removeNoteRecord(noteId);
      }
    }

    if (activeWasClosed) {
      if (this.tabs.length > 0) {
        this.activeTabId = this.findSafeNextActiveTabId(prevActiveIndex);
        if (this.activeTabId) {
          this.recordTabActivation('close-fallback');
        }
      } else {
        this.activeTabId = null;
        this.createScratchTab('Scratchpad');
      }
    }

    this.syncSaveStatus();
    this.scheduleSessionSave();
  }

  openUnlockedNoteTab(noteDetail: NoteDetail) {
    this.upsertNoteRecord(noteDetail);
    if (noteDetail.locked) {
      this.setNoteAuthenticated(noteDetail.id, true);
    }
    const existing = this.tabs.find((t) => t.note_id === noteDetail.id);
    if (existing) {
      if (this.activeTabId && this.activeTabId !== existing.id) {
        this.flushOutgoingTab(this.activeTabId);
      }
      existing.title = noteDetail.title;
      existing.content = noteDetail.content;
      existing.is_dirty = false;
      this.activeTabId = existing.id;
    } else {
      if (this.activeTabId) {
        this.flushOutgoingTab(this.activeTabId);
      }
      const newTab: TabState = {
        id: 'tab-' + Date.now() + '-' + Math.random().toString(36).substring(2, 6),
        note_id: noteDetail.id,
        title: noteDetail.title,
        content: noteDetail.content,
        is_dirty: false,
        cursor_line: 1,
        cursor_ch: 1,
        scroll_top: 0,
      };
      this.tabs.push(newTab);
      this.activeTabId = newTab.id;
    }
    this.recordTabActivation('unlock-open');
    this.syncSaveStatus();
    this.scheduleSessionSave();
  }

  async openNoteInTab(
    noteId: string,
    initialViewport?: { cursor_line?: number; cursor_ch?: number; scroll_top?: number },
  ) {
    this.latestOpenNoteId = noteId;

    // Enforce locked-note authentication BEFORE activating any existing tab or fetching content
    const knownBefore = this.getNoteRecord(noteId);
    if (knownBefore?.locked && !this.isNoteAuthenticated(noteId)) {
      const lockedTab = this.tabs.find((t) => t.note_id === noteId);
      if (lockedTab) {
        lockedTab.content = '';
        lockedTab.is_dirty = false;
      }
      this.requestUnlockForNote(this.toNoteSummary(knownBefore));
      return;
    }

    // Check if tab already exists for this note
    const existing = this.tabs.find((t) => t.note_id === noteId);
    if (existing) {
      if (initialViewport) {
        if (initialViewport.cursor_line !== undefined) existing.cursor_line = initialViewport.cursor_line;
        if (initialViewport.cursor_ch !== undefined) existing.cursor_ch = initialViewport.cursor_ch;
        if (initialViewport.scroll_top !== undefined) existing.scroll_top = initialViewport.scroll_top;
      }
      this.setActiveTab(existing.id, 'notelist-open');
      return;
    }

    const inFlight = this.pendingOpenRequests.get(noteId);
    if (inFlight) {
      await inFlight;
      if (this.latestOpenNoteId === noteId) {
        const opened = this.tabs.find((t) => t.note_id === noteId);
        if (opened) {
          this.setActiveTab(opened.id, 'notelist-open');
        }
      }
      return;
    }

    const startVersion = this.getLockedNoteVersion(noteId);
    const openPromise = (async () => {
      try {
        const note = await noteService.readNote(noteId);
        // Abort if this note was locked or relocked while readNote was in flight
        if (this.getLockedNoteVersion(noteId) !== startVersion) {
          return;
        }
        if (note.locked && !this.unlockedNoteIds.has(note.id)) {
          this.upsertNoteRecord(note);
          if (this.latestOpenNoteId === noteId) {
            this.requestUnlockForNote(this.toNoteSummary(note));
          }
          return;
        }

        this.upsertNoteRecord(note);

        // Re-check after await in case another request created the tab
        const postAwaitExisting = this.tabs.find((t) => t.note_id === noteId);
        if (postAwaitExisting) {
          if (this.latestOpenNoteId === noteId) {
            this.setActiveTab(postAwaitExisting.id, 'notelist-open');
          }
          return;
        }

        const newTab: TabState = {
          id: 'tab-' + Date.now() + '-' + Math.random().toString(36).substring(2, 6),
          note_id: note.id,
          title: note.title,
          content: note.content,
          is_dirty: false,
          cursor_line: initialViewport?.cursor_line ?? 1,
          cursor_ch: initialViewport?.cursor_ch ?? 1,
          scroll_top: initialViewport?.scroll_top ?? 0,
        };

        if (this.latestOpenNoteId === noteId) {
          this.flushOutgoingTab(this.activeTabId);
          this.tabs.push(newTab);
          this.activeTabId = newTab.id;
          this.recordTabActivation('notelist-new-tab');
          this.syncSaveStatus();
          this.scheduleSessionSave();
        } else {
          this.tabs.push(newTab);
          this.scheduleSessionSave();
        }
      } catch (e) {
        console.error('Failed to open note in tab:', e);
        this.pushToast({
          type: 'error',
          message: 'Failed to open note.',
          detail: formatErrorDetail(e),
        });
      }
    })();

    this.pendingOpenRequests.set(noteId, openPromise);
    try {
      await openPromise;
    } finally {
      if (this.pendingOpenRequests.get(noteId) === openPromise) {
        this.pendingOpenRequests.delete(noteId);
      }
    }
  }

  async closeTab(tabId: string): Promise<void> {
    const index = this.tabs.findIndex((t) => t.id === tabId);
    if (index === -1) return;

    const closingTab = this.tabs[index];
    if (closingTab.note_id && this.isNoteLocked(closingTab.note_id)) {
      await this.relockNoteSession(closingTab.note_id, { closeTabs: true });
      return;
    }

    this.clearAutoSaveTimer(tabId);
    const shouldFlush = closingTab.is_dirty && !this.isEmptyScratchTab(closingTab);

    this.removeTabsByIds([tabId]);

    if (shouldFlush) {
      await this.saveTab(closingTab.id, closingTab);
    }
  }

  setActiveTab(tabId: string, source: string = 'tab-select') {
    const target = this.tabs.find((t) => t.id === tabId);
    if (!target) return;
    if (this.isTabLockedAndUnauthenticated(target)) {
      // Security boundary: existing tabs must never bypass locked-note authentication
      target.content = '';
      target.is_dirty = false;
      const record = this.getNoteRecord(target.note_id);
      const summary: NoteSummary = record
        ? this.toNoteSummary({ ...record, locked: true, preview: '' })
        : {
            id: target.note_id!,
            title: target.title || 'Untitled Note',
            folder_id: null,
            folder_name: null,
            file_path: '',
            created_at: '',
            updated_at: '',
            pinned: false,
            locked: true,
            is_trash: false,
            has_checklist: false,
            preview: '',
            word_count: 0,
            char_count: 0,
            tags: [],
          };
      this.requestUnlockForNote(summary);
      return;
    }
    const changed = this.activeTabId !== tabId;
    if (changed) {
      this.flushOutgoingTab(this.activeTabId);
      this.activeTabId = tabId;
      this.syncSaveStatus();
      this.scheduleSessionSave();
    }
    this.recordTabActivation(source);
  }

  nextTab() {
    if (this.tabs.length <= 1) return;
    const currentIndex = this.tabs.findIndex((t) => t.id === this.activeTabId);
    const nextIndex = (currentIndex + 1) % this.tabs.length;
    this.setActiveTab(this.tabs[nextIndex].id, 'keyboard-cycle');
  }

  prevTab() {
    if (this.tabs.length <= 1) return;
    const currentIndex = this.tabs.findIndex((t) => t.id === this.activeTabId);
    const prevIndex = (currentIndex - 1 + this.tabs.length) % this.tabs.length;
    this.setActiveTab(this.tabs[prevIndex].id, 'keyboard-cycle');
  }

  updateTabViewport(tabId: string, viewport: { scroll_top?: number; cursor_line?: number; cursor_ch?: number }) {
    const tab = this.tabs.find((t) => t.id === tabId);
    if (!tab) return;

    let changed = false;
    if (viewport.scroll_top !== undefined && Number.isFinite(viewport.scroll_top)) {
      const nextScroll = Math.max(0, Math.round(viewport.scroll_top));
      if (tab.scroll_top !== nextScroll) {
        tab.scroll_top = nextScroll;
        changed = true;
      }
    }
    if (viewport.cursor_line !== undefined && Number.isFinite(viewport.cursor_line)) {
      const nextLine = Math.max(1, Math.floor(viewport.cursor_line));
      if (tab.cursor_line !== nextLine) {
        tab.cursor_line = nextLine;
        changed = true;
      }
    }
    if (viewport.cursor_ch !== undefined && Number.isFinite(viewport.cursor_ch)) {
      const nextCh = Math.max(1, Math.floor(viewport.cursor_ch));
      if (tab.cursor_ch !== nextCh) {
        tab.cursor_ch = nextCh;
        changed = true;
      }
    }

    if (changed) {
      this.scheduleSessionSave();
    }
  }

  updateActiveNoteTitle(newTitle: string) {
    const tab = this.activeTab;
    if (!tab) return;
    if (this.isTabLockedAndUnauthenticated(tab)) return;
    if (tab.title === newTitle) return;

    tab.title = newTitle;
    tab.is_dirty = true;
    this.saveStatus = 'dirty';

    if (tab.note_id) {
      const note = this.notes.find((n) => n.id === tab.note_id);
      if (note) {
        note.title = newTitle || 'Untitled Note';
      }
      const record = this.openNoteRecords[tab.note_id];
      if (record) {
        this.upsertNoteRecord({ ...record, title: newTitle || 'Untitled Note' });
      }
    }

    const tabId = tab.id;
    this.clearAutoSaveTimer(tabId);
    const timer = setTimeout(() => {
      autoSaveTimers.delete(tabId);
      void this.saveTab(tabId);
    }, 400);
    autoSaveTimers.set(tabId, timer);

    this.scheduleSessionSave();
  }

  updateTabContent(content: string, newTitle?: string) {
    const tab = this.activeTab;
    if (!tab) return;
    if (this.isTabLockedAndUnauthenticated(tab)) return;

    // Guard: ignore if content and title have not changed
    if (tab.content === content && (!newTitle || tab.title === newTitle)) {
      return;
    }

    tab.content = content;
    tab.is_dirty = true;
    this.saveStatus = 'dirty';

    if (newTitle) {
      tab.title = newTitle;
    } else if (!tab.note_id && (!tab.title || tab.title === 'Untitled' || tab.title.trim() === '')) {
      // Auto-extract first non-empty heading or line as title only if no title yet on brand new scratch tabs
      const firstLine = content.split('\n').find((l) => l.trim().length > 0);
      if (firstLine) {
        tab.title = firstLine.replace(/^#+\s*/, '').trim().substring(0, 50) || 'Untitled';
      }
    }

    // Auto-save debounce (500ms), parameterized by edited tabId
    const tabId = tab.id;
    this.clearAutoSaveTimer(tabId);
    const timer = setTimeout(() => {
      autoSaveTimers.delete(tabId);
      void this.saveTab(tabId);
    }, 500);
    autoSaveTimers.set(tabId, timer);

    // Save session debounce (1000ms)
    this.scheduleSessionSave();
  }

  async saveTab(tabId: string, detachedTab?: TabState): Promise<boolean> {
    const prev = inFlightSaves.get(tabId);
    let prevOk = true;
    if (prev) {
      prevOk = await prev;
    }

    const tab = detachedTab ?? this.tabs.find((t) => t.id === tabId);
    if (!tab || !tab.is_dirty) {
      this.syncSaveStatus();
      return prevOk;
    }

    if (!tab.note_id && this.isEmptyScratchTab(tab)) {
      this.syncSaveStatus();
      return true;
    }

    const run = this._performSaveTab(tab, !!detachedTab);
    inFlightSaves.set(tabId, run);
    try {
      return await run;
    } finally {
      if (inFlightSaves.get(tabId) === run) {
        inFlightSaves.delete(tabId);
      }
      this.syncSaveStatus();
    }
  }

  closeTabsForLockedNote(noteId: string) {
    this.bumpLockedNoteVersion(noteId);
    this.setNoteAuthenticated(noteId, false);
    const matchingTabs = this.tabs.filter((t) => t.note_id === noteId);
    for (const t of matchingTabs) {
      t.content = '';
      t.is_dirty = false;
    }
    const matchingIds = matchingTabs.map((t) => t.id);
    if (matchingIds.length > 0) {
      this.removeTabsByIds(matchingIds);
    }
    const existing = this.openNoteRecords[noteId];
    this.scrubLockedNoteFromSnapshots(noteId);
    if (existing) {
      this.upsertNoteRecord(this.sanitizeLockedSummary(existing));
    }
    if (this.lastSoftDeletedNote?.noteId === noteId && this.lastSoftDeletedNote.tabSnapshot) {
      this.lastSoftDeletedNote = {
        ...this.lastSoftDeletedNote,
        tabSnapshot: {
          ...this.lastSoftDeletedNote.tabSnapshot,
          content: '',
          is_dirty: false,
        },
      };
    }
    this.scheduleSessionSave();
  }

  async lockNote(noteId: string, password: string): Promise<void> {
    this.bumpLockedNoteVersion(noteId);
    const matchingTabs = this.tabs.filter((t) => t.note_id === noteId);
    for (const t of matchingTabs) {
      this.clearAutoSaveTimer(t.id);
      if (t.is_dirty && !this.isEmptyScratchTab(t)) {
        const saved = await this.saveTab(t.id);
        if (!saved) {
          throw new Error('Failed to save pending edits before locking note.');
        }
      }
      const inFlight = inFlightSaves.get(t.id);
      if (inFlight) {
        await inFlight;
      }
    }
    await noteService.lockNote(noteId, password);
    this.closeTabsForLockedNote(noteId);
    await this.persistSession();
    await this.loadNotes();
  }

  async unlockNote(noteId: string, password: string): Promise<NoteDetail> {
    const existingUnlock = this.inFlightUnlocks.get(noteId);
    if (existingUnlock) {
      return existingUnlock;
    }

    const unlockPromise = (async () => {
      const pendingRelock = this.pendingRelocks.get(noteId);
      if (pendingRelock) {
        await pendingRelock.catch(() => {});
      }
      const detail = await noteService.unlockNote(noteId, password);
      this.bumpLockedNoteVersion(noteId);
      this.setNoteAuthenticated(noteId, true);
      const restoredTags = [...(detail.tags ?? [])];
      const restoreTags = (list: NoteSummary[]): NoteSummary[] =>
        list.map((n) => (n.id === noteId ? { ...n, tags: restoredTags } : n));
      this.notes = restoreTags(this.notes);
      this.allNotesSnapshot = restoreTags(this.allNotesSnapshot);
      this.trashNotesSnapshot = restoreTags(this.trashNotesSnapshot);
      this.openUnlockedNoteTab(detail);
      await this.loadTags();
      return detail;
    })();

    this.inFlightUnlocks.set(noteId, unlockPromise);
    try {
      return await unlockPromise;
    } finally {
      if (this.inFlightUnlocks.get(noteId) === unlockPromise) {
        this.inFlightUnlocks.delete(noteId);
      }
    }
  }

  async removeNoteLock(noteId: string, password: string): Promise<void> {
    const matchingTabs = this.tabs.filter((t) => t.note_id === noteId);
    for (const t of matchingTabs) {
      this.clearAutoSaveTimer(t.id);
      if (t.is_dirty && !this.isEmptyScratchTab(t)) {
        const saved = await this.saveTab(t.id);
        if (!saved) {
          throw new Error('Failed to save pending edits before removing password lock.');
        }
      }
      const inFlight = inFlightSaves.get(t.id);
      if (inFlight) {
        await inFlight;
      }
    }
    await noteService.removeNoteLock(noteId, password);
    const existingRecord = this.openNoteRecords[noteId];
    if (existingRecord) {
      this.upsertNoteRecord({ ...existingRecord, locked: false });
    }
    await this.loadNotes();
    this.bumpLockedNoteVersion(noteId);
    this.setNoteAuthenticated(noteId, false);
    const existing = this.tabs.find((t) => t.note_id === noteId);
    if (existing) {
      const noteDetail = await noteService.readNote(noteId);
      this.upsertNoteRecord(noteDetail);
      existing.title = noteDetail.title;
      existing.content = noteDetail.content;
      existing.is_dirty = false;
      this.syncSaveStatus();
    }
    this.scheduleSessionSave();
  }

  private async _performSaveTab(tab: TabState, isDetached: boolean): Promise<boolean> {
    const nextSaving = new Set(this.savingTabIds);
    nextSaving.add(tab.id);
    this.savingTabIds = nextSaving;
    this.syncSaveStatus();

    const snapshotContent = tab.content;
    const snapshotTitle = tab.title;

    try {
      if (tab.note_id) {
        const updated = await noteService.saveNote(tab.note_id, snapshotContent, snapshotTitle);
        if (tab.title === snapshotTitle) {
          tab.title = updated.title;
        }
        if (tab.content === snapshotContent && tab.title === updated.title) {
          tab.is_dirty = false;
        }
        if (!isDetached) {
          this.upsertNoteRecord(updated);
        }
        await this.loadNotes();
        await this.loadTags();
      } else {
        await this.convertScratchToNote(undefined, tab, isDetached, true);
      }
      return true;
    } catch (e) {
      console.error('Failed to auto-save note:', e);
      this.pushToast({
        type: 'error',
        message: 'Failed to save note.',
        detail: formatErrorDetail(e),
      });
      return false;
    } finally {
      const doneSaving = new Set(this.savingTabIds);
      doneSaving.delete(tab.id);
      this.savingTabIds = doneSaving;
      this.scheduleSessionSave();
    }
  }

  async saveActiveNote() {
    if (!this.activeTabId) return;
    this.clearAutoSaveTimer(this.activeTabId);
    await this.saveTab(this.activeTabId);
  }

  async convertScratchToNote(
    folderId?: string | null,
    tabOverride?: TabState,
    isDetached: boolean = false,
    rethrow: boolean = false,
  ) {
    const tab = tabOverride ?? this.activeTab;
    if (!tab || tab.note_id) return;
    if (this.isEmptyScratchTab(tab)) return;

    const snapshotContent = tab.content;
    const snapshotTitle = tab.title;

    try {
      const created = await noteService.createNote(
        folderId ?? this.selectedFolderId,
        snapshotTitle,
        snapshotContent,
      );
      tab.note_id = created.id;
      if (tab.title === snapshotTitle) {
        tab.title = created.title;
      }
      if (tab.content === snapshotContent && tab.title === created.title) {
        tab.is_dirty = false;
      }
      if (!isDetached) {
        this.upsertNoteRecord(created);
      }
      await this.loadNotes();
      await this.loadFolders();
      await this.loadTags();
      this.scheduleSessionSave();
    } catch (e) {
      console.error('Failed to convert scratch to note:', e);
      if (rethrow) {
        throw e;
      }
      this.pushToast({
        type: 'error',
        message: 'Failed to save new note.',
        detail: formatErrorDetail(e),
      });
    }
  }

  async createNewNote(folderId?: string | null) {
    try {
      const targetFolderId = folderId !== undefined ? folderId : this.selectedFolderId;
      const created = await noteService.createNote(targetFolderId);
      this.upsertNoteRecord(created);

      // Clear search and switch non-folder views to 'all' so the created note appears selected in NoteList
      this.clearSearch();
      if (targetFolderId) {
        this.selectedFolderId = targetFolderId;
        this.selectedTag = null;
        this.selectedSmartFolder = null;
      } else {
        this.selectedFolderId = null;
        this.selectedTag = null;
        this.selectedSmartFolder = 'all';
      }

      await this.loadNotes();
      await this.loadFolders();
      await this.openNoteInTab(created.id);
    } catch (e) {
      console.error('Failed to create new note:', e);
      this.pushToast({
        type: 'error',
        message: 'Failed to create note.',
        detail: formatErrorDetail(e),
      });
    }
  }

  async deleteNote(noteId: string, permanent: boolean = false) {
    try {
      const matchingTabs = this.tabs.filter((t) => t.note_id === noteId);
      for (const t of matchingTabs) {
        this.clearAutoSaveTimer(t.id);
      }

      if (permanent) {
        this.invalidateSoftDeleteUndo(noteId);
      } else {
        this.invalidateSoftDeleteUndo();
      }

      let undoMeta: { noteId: string; title: string; wasOpenInTab: boolean; tabSnapshot: TabState | null } | null = null;
      if (!permanent) {
        for (const t of matchingTabs) {
          if (t.is_dirty && !this.isEmptyScratchTab(t)) {
            await this.saveTab(t.id);
          }
        }
        const known = this.getNoteRecord(noteId);
        const isLockedNote = Boolean(known?.locked);
        const tabSnapshot = matchingTabs[0]
          ? {
              ...matchingTabs[0],
              content: isLockedNote ? '' : matchingTabs[0].content,
              is_dirty: false,
            }
          : null;
        undoMeta = {
          noteId,
          title: known?.title ?? tabSnapshot?.title ?? 'Untitled Note',
          wasOpenInTab: matchingTabs.length > 0,
          tabSnapshot,
        };
        this.lastSoftDeletedNote = {
          noteId: undoMeta.noteId,
          title: undoMeta.title,
          tabSnapshot: undoMeta.tabSnapshot,
        };
      }

      await noteService.deleteNote(noteId, permanent);
      this.bumpLockedNoteVersion(noteId);
      this.setNoteAuthenticated(noteId, false);
      this.removeTabsByIds(matchingTabs.map((t) => t.id));
      this.removeNoteRecord(noteId);

      await this.loadNotes();
      await this.loadFolders();
      await this.loadTags();

      if (!permanent && undoMeta) {
        const { title, wasOpenInTab, tabSnapshot } = undoMeta;
        const toastId = this.pushToast({
          type: 'info',
          message: `Moved "${title}" to Trash`,
          durationMs: 7000,
          actionLabel: 'Undo',
          onAction: async () => {
            try {
              await noteService.restoreNote(noteId);
              await this.loadNotes();
              await this.loadFolders();
              await this.loadTags();
              if (wasOpenInTab) {
                await this.openNoteInTab(
                  noteId,
                  tabSnapshot
                    ? {
                        cursor_line: tabSnapshot.cursor_line,
                        cursor_ch: tabSnapshot.cursor_ch,
                        scroll_top: tabSnapshot.scroll_top,
                      }
                    : undefined,
                );
              }
              this.activeSoftDeleteUndo = null;
            } catch (err) {
              this.activeSoftDeleteUndo = null;
              this.pushToast({
                type: 'error',
                message: `Failed to restore "${title}".`,
                detail: formatErrorDetail(err),
              });
            }
          },
        });
        this.activeSoftDeleteUndo = { toastId, noteId };
      }
    } catch (e) {
      console.error('Failed to delete note:', e);
      this.pushToast({
        type: 'error',
        message: permanent ? 'Failed to permanently delete note.' : 'Failed to move note to Trash.',
        detail: formatErrorDetail(e),
      });
    }
  }

  async restoreNote(noteId: string) {
    this.invalidateSoftDeleteUndo(noteId);
    try {
      await noteService.restoreNote(noteId);
      const existing = this.openNoteRecords[noteId];
      if (existing) {
        this.upsertNoteRecord({ ...existing, is_trash: false });
      }
      await this.loadNotes();
      await this.loadFolders();
      await this.loadTags();
    } catch (e) {
      console.error('Failed to restore note:', e);
      this.pushToast({
        type: 'error',
        message: 'Failed to restore note.',
        detail: formatErrorDetail(e),
      });
    }
  }

  async emptyTrash() {
    this.invalidateSoftDeleteUndo();
    try {
      const trashedIds = new Set<string>();
      try {
        const trashed = await noteService.getNotes(null, null, 'trash');
        for (const n of trashed) trashedIds.add(n.id);
      } catch {
        // fallback to in-memory snapshots
      }
      for (const n of this.notes) {
        if (n.is_trash) trashedIds.add(n.id);
      }
      for (const [id, rec] of Object.entries(this.openNoteRecords)) {
        if (rec.is_trash) trashedIds.add(id);
      }

      await noteService.emptyTrash();

      const matchingTabIds = this.tabs
        .filter((t) => t.note_id !== null && trashedIds.has(t.note_id))
        .map((t) => t.id);
      this.removeTabsByIds(matchingTabIds);
      for (const id of trashedIds) {
        this.removeNoteRecord(id);
      }

      await this.loadNotes();
      await this.loadFolders();
      await this.loadTags();
    } catch (e) {
      console.error('Failed to empty trash:', e);
      this.pushToast({
        type: 'error',
        message: 'Failed to empty Trash.',
        detail: formatErrorDetail(e),
      });
    }
  }

  async togglePinNote(noteId: string, currentPinned: boolean) {
    try {
      await noteService.pinNote(noteId, !currentPinned);
      const existing = this.openNoteRecords[noteId];
      if (existing) {
        this.upsertNoteRecord({ ...existing, pinned: !currentPinned });
      }
      await this.loadNotes();
    } catch (e) {
      console.error('Failed to toggle pin:', e);
      this.pushToast({
        type: 'error',
        message: 'Failed to update pin status.',
        detail: formatErrorDetail(e),
      });
    }
  }

  async moveNote(noteId: string, folderId: string | null) {
    try {
      await noteService.moveNote(noteId, folderId);
      const existing = this.openNoteRecords[noteId];
      if (existing) {
        const folderName = folderId ? (this.folders.find((f) => f.id === folderId)?.name ?? null) : null;
        this.upsertNoteRecord({ ...existing, folder_id: folderId, folder_name: folderName });
      }
      await this.loadNotes();
      await this.loadFolders();
    } catch (e) {
      console.error('Failed to move note:', e);
      this.pushToast({
        type: 'error',
        message: 'Failed to move note.',
        detail: formatErrorDetail(e),
      });
    }
  }

  async duplicateNote(noteId: string) {
    try {
      const copy = await noteService.duplicateNote(noteId);
      this.upsertNoteRecord(copy);
      await this.loadNotes();
      await this.loadFolders();
      await this.openNoteInTab(copy.id);
    } catch (e) {
      console.error('Failed to duplicate note:', e);
      this.pushToast({
        type: 'error',
        message: 'Failed to duplicate note.',
        detail: formatErrorDetail(e),
      });
    }
  }

  scheduleSessionSave() {
    if (this.vaultDiagnostic) return;
    if (sessionSaveTimer) {
      clearTimeout(sessionSaveTimer);
    }
    sessionSaveTimer = setTimeout(() => {
      sessionSaveTimer = null;
      void this.persistSession();
    }, 1000);
  }

  async persistSession(): Promise<boolean> {
    if (sessionSaveTimer) {
      clearTimeout(sessionSaveTimer);
      sessionSaveTimer = null;
    }
    if (this.vaultDiagnostic) {
      return true;
    }
    const sanitizedTabs: TabState[] = this.tabs.map((tab) => {
      if (!tab.note_id) return tab;
      const rec = this.getNoteRecord(tab.note_id);
      if (rec?.locked) {
        return {
          ...tab,
          content: '',
          is_dirty: false,
        };
      }
      return tab;
    });
    const session: SessionState = {
      tabs: sanitizedTabs,
      active_tab_id: this.activeTabId,
      sidebar_width: this.sidebarWidth,
      note_list_width: this.noteListWidth,
      sidebar_collapsed: this.sidebarCollapsed,
      note_list_collapsed: this.noteListCollapsed,
      selected_folder_id: this.selectedFolderId,
      selected_tag: this.selectedTag,
      selected_smart_folder: this.selectedSmartFolder,
      theme: this.theme,
      view_mode: this.viewMode,
      word_wrap: this.wordWrap,
      auto_follow_active_tab: this.autoFollowActiveTab,
      font_size: this.fontSize,
      line_height: this.lineHeight,
      paragraph_spacing: this.paragraphSpacing,
      density: this.density,
      zoom_level: this.zoomLevel,
      sort_by: this.sortBy,
      startup_view: this.startupView,
      confirm_tag_delete: this.confirmTagDelete,
      confirm_permanent_delete: this.confirmPermanentDelete,
      custom_ui_colors: this.customUiColors,
    };
    try {
      await sessionService.saveSession(session);
      return true;
    } catch (e) {
      console.warn('Failed to persist session:', e);
      this.pushToast({
        type: 'error',
        message: 'Failed to save session state.',
        detail: formatErrorDetail(e),
      });
      return false;
    }
  }

  async flushOnClose(timeoutMs: number = 5000): Promise<CloseFlushResult> {
    if (closeConfirmed && this.tabs.every((t) => !t.is_dirty || this.isEmptyScratchTab(t))) {
      return { ok: true, failedTabs: [], sessionSaved: true, timedOut: false, errors: [] };
    }
    if (this.vaultDiagnostic) {
      this.invalidateSoftDeleteUndo();
      this.clearAutoSaveTimer();
      if (sessionSaveTimer) {
        clearTimeout(sessionSaveTimer);
        sessionSaveTimer = null;
      }
      return { ok: true, failedTabs: [], sessionSaved: true, timedOut: false, errors: [] };
    }
    if (inFlightCloseFlush) {
      return inFlightCloseFlush;
    }

    const failedTabs: string[] = [];
    const errors: string[] = [];

    const run = (async (): Promise<CloseFlushResult> => {
      this.invalidateSoftDeleteUndo();
      this.clearAutoSaveTimer();
      if (sessionSaveTimer) {
        clearTimeout(sessionSaveTimer);
        sessionSaveTimer = null;
      }

      const flushWork = (async (): Promise<CloseFlushResult> => {
        const pendingSaves = Array.from(inFlightSaves.entries());
        if (pendingSaves.length > 0) {
          const settled = await Promise.allSettled(pendingSaves.map(([, p]) => p));
          settled.forEach((res, idx) => {
            if (res.status === 'rejected' || res.value === false) {
              const tabId = pendingSaves[idx][0];
              const tab = this.tabs.find((t) => t.id === tabId);
              const label = tab ? (tab.title || tab.id) : tabId;
              if (!failedTabs.includes(label)) {
                failedTabs.push(label);
              }
            }
          });
        }

        const dirtyTabs = this.tabs.filter((t) => t.is_dirty && !this.isEmptyScratchTab(t));
        if (dirtyTabs.length > 0) {
          const results = await Promise.allSettled(dirtyTabs.map((t) => this.saveTab(t.id)));
          results.forEach((res, idx) => {
            const tab = dirtyTabs[idx];
            if (res.status === 'rejected' || res.value === false || tab.is_dirty) {
              const label = tab.title || tab.id;
              if (!failedTabs.includes(label)) {
                failedTabs.push(label);
              }
            }
          });
        }

        const sessionSaved = await this.persistSession();
        if (!sessionSaved) {
          errors.push('Failed to persist session state.');
        }
        if (failedTabs.length > 0) {
          errors.push(`Failed to save ${failedTabs.length} note(s).`);
        }

        return {
          ok: failedTabs.length === 0 && sessionSaved,
          failedTabs: [...failedTabs],
          sessionSaved,
          timedOut: false,
          errors: [...errors],
        };
      })();

      let timer: ReturnType<typeof setTimeout> | null = null;
      const timeoutPromise = new Promise<CloseFlushResult>((resolve) => {
        timer = setTimeout(() => {
          const remainingDirty = this.tabs
            .filter((t) => t.is_dirty && !this.isEmptyScratchTab(t))
            .map((t) => t.title || t.id);
          resolve({
            ok: false,
            failedTabs: Array.from(new Set([...failedTabs, ...remainingDirty])),
            sessionSaved: false,
            timedOut: true,
            errors: ['Saving pending changes timed out before closing.'],
          });
        }, Math.max(10, timeoutMs));
      });

      try {
        return await Promise.race([flushWork, timeoutPromise]);
      } finally {
        if (timer) clearTimeout(timer);
        inFlightCloseFlush = null;
      }
    })();

    inFlightCloseFlush = run;
    return run;
  }

  async requestAppClose(
    source: 'titlebar' | 'native' = 'titlebar',
    flushFn: () => Promise<CloseFlushResult> = () => this.flushOnClose(),
    epoch: number | null = null,
  ): Promise<boolean> {
    if (inFlightCloseRequest) {
      return inFlightCloseRequest;
    }

    const run = (async (): Promise<boolean> => {
      try {
        closeConfirmed = false;
        try {
          await windowLifecycleService.ackCloseFlush(epoch);
        } catch (err) {
          console.warn(`Failed to acknowledge ${source} close flush:`, err);
        }

        const result = await flushFn();
        if (result.ok) {
          closeConfirmed = true;
          try {
            await windowLifecycleService.confirmWindowClose();
            return true;
          } catch (err) {
            closeConfirmed = false;
            console.error('Failed to confirm window close:', err);
            this.pushToast({
              type: 'error',
              message: 'Failed to close window.',
              detail: formatErrorDetail(err),
            });
            return false;
          }
        }

        this.pushToast({
          type: 'error',
          message: result.timedOut
            ? 'Saving changes timed out before closing.'
            : 'Could not save all changes before closing.',
          detail: result.errors[0],
        });

        const confirmDiscard = await this.confirm({
          title: result.timedOut ? 'Saving Timed Out Before Closing' : 'Unsaved Changes Could Not Be Saved',
          message:
            result.failedTabs.length > 0
              ? `Failed to save ${result.failedTabs.length} note(s) before closing. Keep Notebox open to retry saving, or close without saving.`
              : 'Your session or recent changes could not be saved before closing.',
          detail: 'Closing without saving may lose your most recent unsaved edits.',
          confirmText: 'Close Without Saving',
          cancelText: 'Keep Open',
          destructive: true,
        });

        if (confirmDiscard) {
          closeConfirmed = true;
          try {
            await windowLifecycleService.confirmWindowClose();
            return true;
          } catch (err) {
            closeConfirmed = false;
            console.error('Failed to close window:', err);
            this.pushToast({
              type: 'error',
              message: 'Failed to close window.',
              detail: formatErrorDetail(err),
            });
            return false;
          }
        }

        try {
          await windowLifecycleService.cancelWindowClose();
        } catch (err) {
          console.warn('Failed to reset window close state:', err);
        }
        return false;
      } finally {
        inFlightCloseRequest = null;
      }
    })();

    inFlightCloseRequest = run;
    return run;
  }

  updateMetrics(line: number, col: number, content: string) {
    this.cursorLine = line;
    this.cursorCol = col;
    const words = content.trim().split(/\s+/).filter(Boolean).length;
    this.wordCount = words;
    this.charCount = content.length;
  }

  updateFormatting(formatting: Partial<{
    bold: boolean;
    italic: boolean;
    underline: boolean;
    strike: boolean;
    highlight: boolean;
    heading: string;
    bulletList: boolean;
    orderedList: boolean;
    taskList: boolean;
    blockquote: boolean;
    codeBlock: boolean;
  }>) {
    this.activeFormatting = { ...this.activeFormatting, ...formatting };
  }

  resetFormatting() {
    this.activeFormatting = {
      bold: false,
      italic: false,
      underline: false,
      strike: false,
      highlight: false,
      heading: 'p',
      bulletList: false,
      orderedList: false,
      taskList: false,
      blockquote: false,
      codeBlock: false,
    };
  }

  zoomIn(): void {
    this.zoomLevel = zoomIn(this.zoomLevel);
    this.scheduleSessionSave();
  }

  zoomOut(): void {
    this.zoomLevel = zoomOut(this.zoomLevel);
    this.scheduleSessionSave();
  }

  resetZoom(): void {
    this.zoomLevel = resetZoom();
    this.scheduleSessionSave();
  }

  setZoomLevel(level: number): void {
    this.zoomLevel = clampZoom(level);
    this.scheduleSessionSave();
  }

  confirm(options: string | ConfirmDialogOptions): Promise<boolean> {
    return new Promise((resolve) => {
      let opts: ConfirmDialogOptions;
      const activeEl = typeof document !== 'undefined' ? (document.activeElement as HTMLElement | null) : null;
      const defaultInvoker = this.confirmModalOpen ? this.confirmRestoreInvoker : activeEl;
      if (typeof options === 'string') {
        const isDestructive = /delete|remove|erase|forever|undone|purge/i.test(options);
        opts = {
          title: isDestructive ? 'Confirm Deletion' : 'Confirm Action',
          message: options,
          confirmText: isDestructive ? 'Delete' : 'Confirm',
          cancelText: 'Cancel',
          destructive: isDestructive,
          invokerElement: defaultInvoker,
        };
      } else {
        const isDestructive = options.destructive !== undefined
          ? options.destructive
          : /delete|remove|erase|forever|undone|purge/i.test(options.message || options.title || '');
        opts = {
          title: options.title || (isDestructive ? 'Confirm Deletion' : 'Confirm Action'),
          message: options.message,
          detail: options.detail,
          confirmText: options.confirmText !== undefined ? options.confirmText : (isDestructive ? 'Delete' : 'Confirm'),
          cancelText: options.cancelText !== undefined ? options.cancelText : 'Cancel',
          destructive: isDestructive,
          invokerElement: options.invokerElement || defaultInvoker,
        };
      }

      if (this.confirmModalOpen) {
        // Enqueue concurrent confirm request to prevent hanging promises or overwritten UI state
        this.confirmQueue.push({ options: opts, resolve });
      } else {
        this.confirmRestoreInvoker = opts.invokerElement ?? null;
        this.confirmOptions = opts;
        this.confirmResolve = resolve;
        this.isConfirmSubmitting = false;
        this.confirmModalOpen = true;
      }
    });
  }

  resolveConfirm(confirmed: boolean) {
    if (this.isConfirmSubmitting) return;
    this.isConfirmSubmitting = true;
    const resolve = this.confirmResolve;
    const invoker = this.confirmOptions?.invokerElement;
    this.confirmResolve = null;
    this.confirmOptions = null;
    if (resolve) resolve(confirmed);

    if (this.confirmQueue.length > 0) {
      const next = this.confirmQueue.shift()!;
      this.confirmOptions = next.options;
      this.confirmResolve = next.resolve;
      this.isConfirmSubmitting = false;
      this.confirmModalOpen = true;
      return;
    }

    this.confirmModalOpen = false;
    this.isConfirmSubmitting = false;
    const restoreTarget = invoker ?? this.confirmRestoreInvoker;
    this.confirmRestoreInvoker = null;

    setTimeout(() => {
      try {
        if (restoreTarget && restoreTarget.isConnected && typeof restoreTarget.focus === 'function') {
          restoreTarget.focus();
          return;
        }
        if (typeof document !== 'undefined') {
          const fallback =
            document.querySelector<HTMLElement>('.notelist-card-item') ??
            document.querySelector<HTMLElement>('.notelist-empty-state button') ??
            document.querySelector<HTMLElement>('.notelist-cards-container, .notelist-panel');
          if (fallback && typeof fallback.focus === 'function') {
            if (!fallback.hasAttribute('tabindex') && (fallback.classList.contains('notelist-cards-container') || fallback.classList.contains('notelist-panel'))) {
              fallback.setAttribute('tabindex', '-1');
            }
            fallback.focus();
          }
        }
      } catch (_) {}
    }, 50);
  }
}

export const appState = new AppStore();
