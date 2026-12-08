// @ts-nocheck
import { describe, it, expect, beforeEach, afterEach, vi } from 'vitest';
import * as fs from 'node:fs';
import * as path from 'node:path';
import { appState } from '../stores/appState.svelte';
import { sessionService } from '../services/ipc';

const PROJECT_ROOT = process.cwd();

describe('Phase 3 Stage 2 — Safe Vault Migration UI & Store Lifecycle', () => {
  beforeEach(() => {
    vi.restoreAllMocks();
  });

  afterEach(() => {
    vi.restoreAllMocks();
  });

  it('hydrates previousVaultPath and pushes recovery notice toast on startup', async () => {
    vi.spyOn(sessionService, 'bootstrapApp').mockResolvedValue({
      vault_path: 'C:\\Users\\Test\\AppData\\Local\\NoteboxData\\vault',
      vault_status: {
        connected: true,
        mode: 'installed_config',
        vault_path: 'C:\\Users\\Test\\AppData\\Local\\NoteboxData\\vault',
        config_path: 'C:\\Users\\Test\\AppData\\Local\\NoteboxData\\config.json',
        legacy_vault_detected: 'C:\\Users\\Test\\Documents\\Notebox',
        diagnostic: null,
        previous_vault_path: 'C:\\Users\\Test\\Documents\\Notebox',
        migration_recovery_notice: 'Completed interrupted vault migration safely.',
      },
      folders: [],
      tags: [],
      session: null,
      session_error: null,
      all_notes: [],
      trash_notes: [],
      initial_note: null,
    });

    const toastSpy = vi.spyOn(appState, 'pushToast');
    await appState.init();

    expect(appState.previousVaultPath).toBe('C:\\Users\\Test\\Documents\\Notebox');
    expect(appState.migrationRecoveryNotice).toBe('Completed interrupted vault migration safely.');
    expect(toastSpy).toHaveBeenCalledWith(
      expect.objectContaining({
        type: 'info',
        message: 'Completed interrupted vault migration safely.',
      }),
    );
  });

  it('executes migrateLegacyVault, persists legacy session first, clears unlocked keys, and reloads installed vault', async () => {
    const legacyPayload = {
      vault_path: 'C:\\Users\\Test\\Documents\\Notebox',
      vault_status: {
        connected: true,
        mode: 'legacy_documents' as const,
        vault_path: 'C:\\Users\\Test\\Documents\\Notebox',
        config_path: 'C:\\Users\\Test\\AppData\\Local\\NoteboxData\\config.json',
        legacy_vault_detected: 'C:\\Users\\Test\\Documents\\Notebox',
        diagnostic: null,
      },
      folders: [],
      tags: [],
      session: null,
      session_error: null,
      all_notes: [],
      trash_notes: [],
      initial_note: null,
    };

    const installedPayload = {
      vault_path: 'C:\\Users\\Test\\AppData\\Local\\NoteboxData\\vault',
      vault_status: {
        connected: true,
        mode: 'installed_config' as const,
        vault_path: 'C:\\Users\\Test\\AppData\\Local\\NoteboxData\\vault',
        config_path: 'C:\\Users\\Test\\AppData\\Local\\NoteboxData\\config.json',
        legacy_vault_detected: 'C:\\Users\\Test\\Documents\\Notebox',
        diagnostic: null,
        previous_vault_path: 'C:\\Users\\Test\\Documents\\Notebox',
      },
      folders: [],
      tags: [],
      session: null,
      session_error: null,
      all_notes: [],
      trash_notes: [],
      initial_note: null,
    };

    const bootSpy = vi.spyOn(sessionService, 'bootstrapApp').mockResolvedValueOnce(legacyPayload);
    await appState.init();
    appState.unlockedNoteIds = new Set(['locked-1']);

    const saveSessSpy = vi.spyOn(sessionService, 'saveSession').mockResolvedValue(undefined);
    const runSpy = vi.spyOn(sessionService, 'runVaultMigration').mockResolvedValue({
      result: {
        migration_id: 'abcd1234',
        source_path: 'C:\\Users\\Test\\Documents\\Notebox',
        destination_path: 'C:\\Users\\Test\\AppData\\Local\\NoteboxData\\vault',
        config_path: 'C:\\Users\\Test\\AppData\\Local\\NoteboxData\\config.json',
        files_copied: 12,
        total_bytes_verified: 4096,
        locked_notes_verified: 1,
      },
      vault_status: installedPayload.vault_status,
    });
    bootSpy.mockResolvedValueOnce(installedPayload);

    const ok = await appState.migrateLegacyVault();

    expect(ok).toBe(true);
    expect(saveSessSpy).toHaveBeenCalledTimes(1);
    expect(runSpy).toHaveBeenCalledTimes(1);
    expect(appState.vaultMode).toBe('installed_config');
    expect(appState.previousVaultPath).toBe('C:\\Users\\Test\\Documents\\Notebox');
    expect(appState.unlockedNoteIds.size).toBe(0);
    expect(appState.isMigratingVault).toBe(false);
  });

  it('executes rollbackVaultMigration and restores legacy mode cleanly', async () => {
    vi.spyOn(sessionService, 'rollbackVaultMigration').mockResolvedValue({
      result: {
        restored_vault_path: 'C:\\Users\\Test\\Documents\\Notebox',
        archived_destination_path: 'C:\\Users\\Test\\AppData\\Local\\NoteboxData\\vault.rollback-1',
        config_path: 'C:\\Users\\Test\\AppData\\Local\\NoteboxData\\config.json',
      },
      vault_status: {
        connected: true,
        mode: 'installed_config',
        vault_path: 'C:\\Users\\Test\\Documents\\Notebox',
        config_path: 'C:\\Users\\Test\\AppData\\Local\\NoteboxData\\config.json',
        legacy_vault_detected: 'C:\\Users\\Test\\Documents\\Notebox',
        diagnostic: null,
        previous_vault_path: null,
      },
    });
    vi.spyOn(sessionService, 'bootstrapApp').mockResolvedValue({
      vault_path: 'C:\\Users\\Test\\Documents\\Notebox',
      vault_status: {
        connected: true,
        mode: 'installed_config',
        vault_path: 'C:\\Users\\Test\\Documents\\Notebox',
        config_path: 'C:\\Users\\Test\\AppData\\Local\\NoteboxData\\config.json',
        legacy_vault_detected: 'C:\\Users\\Test\\Documents\\Notebox',
        diagnostic: null,
        previous_vault_path: null,
      },
      folders: [],
      tags: [],
      session: null,
      session_error: null,
      all_notes: [],
      trash_notes: [],
      initial_note: null,
    });

    const ok = await appState.rollbackVaultMigration();
    expect(ok).toBe(true);
    expect(appState.previousVaultPath).toBeNull();
    expect(appState.vaultPath).toBe('C:\\Users\\Test\\Documents\\Notebox');
  });

  it('wires migration and rollback cards safely in SettingsModal.svelte', () => {
    const settingsSrc = fs.readFileSync(
      path.join(PROJECT_ROOT, 'src/lib/components/modals/SettingsModal.svelte'),
      'utf8',
    );
    expect(settingsSrc).toMatch(/data-testid="legacy-migration-card"/);
    expect(settingsSrc).toMatch(/data-testid="migration-preflight-btn"/);
    expect(settingsSrc).toMatch(/data-testid="migration-run-btn"/);
    expect(settingsSrc).toMatch(/data-testid="migration-rollback-card"/);
    expect(settingsSrc).toMatch(/data-testid="migration-rollback-btn"/);
  });
});
