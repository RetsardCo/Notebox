// @ts-nocheck
import { describe, it, expect, beforeEach, afterEach, vi } from 'vitest';
import * as fs from 'node:fs';
import * as path from 'node:path';
import { appState } from '../stores/appState.svelte';
import { sessionService, windowLifecycleService } from '../services/ipc';

const PROJECT_ROOT = process.cwd();

describe('Phase 3 Stage 1 — Installed Storage Status & Vault Recovery State', () => {
  beforeEach(() => {
    vi.restoreAllMocks();
  });

  afterEach(() => {
    vi.restoreAllMocks();
  });

  it('hydrates VaultMode and enters recovery state without seeding tabs when disconnected', async () => {
    const diagPayload = {
      connected: false,
      mode: 'installed_config' as const,
      vault_path: 'C:\\Users\\Test\\AppData\\Local\\NoteboxData\\vault',
      config_path: 'C:\\Users\\Test\\AppData\\Local\\NoteboxData\\config.json',
      legacy_vault_detected: null,
      diagnostic: {
        kind: 'missing_vault' as const,
        title: 'Configured vault not found',
        message: 'Refused to overwrite missing vault with an empty replacement.',
        detail: 'Missing directory',
        path: 'C:\\Users\\Test\\AppData\\Local\\NoteboxData\\vault',
        config_path: 'C:\\Users\\Test\\AppData\\Local\\NoteboxData\\config.json',
        can_retry: true,
      },
    };

    vi.spyOn(sessionService, 'bootstrapApp').mockResolvedValue({
      vault_path: diagPayload.vault_path,
      vault_status: diagPayload,
      folders: [],
      tags: [],
      session: null,
      session_error: null,
      all_notes: [],
      trash_notes: [],
      initial_note: null,
    });

    await appState.init();

    expect(appState.dbConnected).toBe(false);
    expect(appState.vaultMode).toBe('installed_config');
    expect(appState.vaultDiagnostic?.kind).toBe('missing_vault');
    expect(appState.tabs).toHaveLength(0);
    expect(appState.vaultConfigPath).toBe(diagPayload.config_path);
  });

  it('clears diagnostic state cleanly when connected VaultStatusPayload arrives', async () => {
    vi.spyOn(sessionService, 'bootstrapApp').mockResolvedValue({
      vault_path: 'C:\\Users\\Test\\AppData\\Local\\NoteboxData\\vault',
      vault_status: {
        connected: true,
        mode: 'first_launch',
        vault_path: 'C:\\Users\\Test\\AppData\\Local\\NoteboxData\\vault',
        config_path: 'C:\\Users\\Test\\AppData\\Local\\NoteboxData\\config.json',
        legacy_vault_detected: null,
        diagnostic: null,
      },
      folders: [],
      tags: [],
      session: null,
      session_error: null,
      all_notes: [],
      trash_notes: [],
      initial_note: null,
    });

    await appState.init();

    expect(appState.dbConnected).toBe(true);
    expect(appState.vaultDiagnostic).toBeNull();
    expect(appState.vaultMode).toBe('first_launch');
  });

  it('enforces Recovery UI and Storage Mode badge contracts in Svelte components', () => {
    const pageSrc = fs.readFileSync(path.join(PROJECT_ROOT, 'src/routes/+page.svelte'), 'utf8');
    const settingsSrc = fs.readFileSync(
      path.join(PROJECT_ROOT, 'src/lib/components/modals/SettingsModal.svelte'),
      'utf8',
    );

    expect(pageSrc).toMatch(/data-testid="vault-recovery-view"/);
    expect(pageSrc).toMatch(/data-testid="vault-diagnostic-kind"/);
    expect(pageSrc).toMatch(/data-testid="vault-recovery-retry"/);
    expect(settingsSrc).toMatch(/data-testid="vault-mode-badge"/);
    expect(settingsSrc).not.toMatch(/sync this directory with Git, Dropbox, or OneDrive/i);
  });

  it('closes cleanly in Vault Recovery Mode without attempting saveSession', async () => {
    vi.spyOn(sessionService, 'bootstrapApp').mockResolvedValue({
      vault_path: 'Z:\\MissingNoteboxVault',
      vault_status: {
        connected: false,
        mode: 'installed_config',
        vault_path: 'Z:\\MissingNoteboxVault',
        config_path: 'C:\\Users\\Test\\AppData\\Local\\NoteboxData\\config.json',
        legacy_vault_detected: null,
        diagnostic: {
          kind: 'unavailable_drive',
          title: 'Drive unavailable',
          message: 'Drive Z: is unavailable.',
          detail: 'Unavailable drive',
          path: 'Z:\\MissingNoteboxVault',
          config_path: 'C:\\Users\\Test\\AppData\\Local\\NoteboxData\\config.json',
          can_retry: true,
        },
      },
      folders: [],
      tags: [],
      session: null,
      session_error: null,
      all_notes: [],
      trash_notes: [],
      initial_note: null,
    });

    await appState.init();
    expect(appState.vaultDiagnostic?.kind).toBe('unavailable_drive');

    const saveSpy = vi.spyOn(sessionService, 'saveSession').mockRejectedValue(new Error('Vault unavailable'));
    const ackSpy = vi.spyOn(windowLifecycleService, 'ackCloseFlush').mockResolvedValue();
    const confirmSpy = vi.spyOn(windowLifecycleService, 'confirmWindowClose').mockResolvedValue();

    const closed = await appState.requestAppClose('native', () => appState.flushOnClose(), 99);

    expect(closed).toBe(true);
    expect(saveSpy).not.toHaveBeenCalled();
    expect(ackSpy).toHaveBeenCalledWith(99);
    expect(confirmSpy).toHaveBeenCalledTimes(1);
  });

  it('populates vaultDiagnostic when bootstrapApp rejects unexpectedly', async () => {
    vi.spyOn(sessionService, 'bootstrapApp').mockRejectedValue(new Error('IPC backend crashed'));
    vi.spyOn(sessionService, 'getVaultStatus').mockRejectedValue(new Error('Status unavailable'));
    vi.spyOn(sessionService, 'getVaultPath').mockRejectedValue(new Error('No vault path'));
    vi.spyOn(sessionService, 'getSession').mockResolvedValue(null);
    vi.spyOn(appState, 'loadFolders').mockResolvedValue(undefined);
    vi.spyOn(appState, 'loadTags').mockResolvedValue(undefined);
    vi.spyOn(appState, 'loadNotes').mockResolvedValue(false);

    await appState.init();

    expect(appState.dbConnected).toBe(false);
    expect(appState.vaultDiagnostic).not.toBeNull();
    expect(appState.vaultDiagnostic?.kind).toBe('corrupted_database');
    expect(appState.vaultDiagnostic?.detail).toMatch(/IPC backend crashed/);
  });

  it('does not leak stale inFlightCloseFlush after recovery-mode flushOnClose followed by retryVaultConnection', async () => {
    const brokenPayload = {
      vault_path: 'Z:\\MissingNoteboxVault',
      vault_status: {
        connected: false,
        mode: 'installed_config' as const,
        vault_path: 'Z:\\MissingNoteboxVault',
        config_path: 'C:\\Users\\Test\\AppData\\Local\\NoteboxData\\config.json',
        legacy_vault_detected: null,
        diagnostic: {
          kind: 'unavailable_drive' as const,
          title: 'Drive unavailable',
          message: 'Drive Z: is unavailable.',
          detail: 'Unavailable drive',
          path: 'Z:\\MissingNoteboxVault',
          config_path: 'C:\\Users\\Test\\AppData\\Local\\NoteboxData\\config.json',
          can_retry: true,
        },
      },
      folders: [],
      tags: [],
      session: null,
      session_error: null,
      all_notes: [],
      trash_notes: [],
      initial_note: null,
    };
    const recoveredStatus = {
      connected: true,
      mode: 'installed_config' as const,
      vault_path: 'C:\\Users\\Test\\AppData\\Local\\NoteboxData\\vault',
      config_path: 'C:\\Users\\Test\\AppData\\Local\\NoteboxData\\config.json',
      legacy_vault_detected: null,
      diagnostic: null,
    };
    const recoveredPayload = {
      vault_path: recoveredStatus.vault_path,
      vault_status: recoveredStatus,
      folders: [],
      tags: [],
      session: null,
      session_error: null,
      all_notes: [],
      trash_notes: [],
      initial_note: null,
    };

    const bootstrapSpy = vi.spyOn(sessionService, 'bootstrapApp').mockResolvedValueOnce(brokenPayload);
    await appState.init();
    expect(appState.vaultDiagnostic?.kind).toBe('unavailable_drive');

    const saveSpy = vi.spyOn(sessionService, 'saveSession').mockResolvedValue(undefined);
    const firstFlush = await appState.flushOnClose();
    expect(firstFlush.ok).toBe(true);
    expect(saveSpy).not.toHaveBeenCalled();

    // Simulate live recovery via Retry Connection and verify normal close flush still persists session
    vi.spyOn(sessionService, 'retryVaultConnection').mockResolvedValue(recoveredStatus);
    bootstrapSpy.mockResolvedValueOnce(recoveredPayload);
    const ok = await appState.retryVaultConnection();
    expect(ok).toBe(true);
    expect(appState.vaultDiagnostic).toBeNull();

    appState.tabs = [
      {
        id: 'scratch-1',
        note_id: null,
        title: 'Recovered Scratch',
        content: 'Edited after recovery',
        is_dirty: true,
        scroll_pos: 0,
        cursor_pos: 0,
      },
    ];
    const secondFlush = await appState.flushOnClose();
    expect(secondFlush.ok).toBe(true);
    expect(saveSpy).toHaveBeenCalledTimes(1);
  });
});
