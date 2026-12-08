// @ts-nocheck
import { describe, it, expect, beforeEach, afterEach, vi } from 'vitest';
import * as fs from 'node:fs';
import * as path from 'node:path';
import { appState } from '../stores/appState.svelte';
import { sessionService } from '../services/ipc';

const PROJECT_ROOT = process.cwd();

describe('Phase 3 Stage 3 — Portable Mode UI & State Isolation', () => {
  beforeEach(() => {
    vi.restoreAllMocks();
  });

  afterEach(() => {
    vi.restoreAllMocks();
  });

  it('hydrates Portable Mode status, runtime_cache_path, and null config_path', async () => {
    vi.spyOn(sessionService, 'bootstrapApp').mockResolvedValue({
      vault_path: 'E:\\NoteboxPortable\\vault',
      vault_status: {
        connected: true,
        mode: 'portable',
        vault_path: 'E:\\NoteboxPortable\\vault',
        config_path: null,
        legacy_vault_detected: null,
        diagnostic: null,
        previous_vault_path: null,
        runtime_cache_path: 'E:\\NoteboxPortable\\runtime-cache',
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
    expect(appState.vaultMode).toBe('portable');
    expect(appState.vaultPath).toBe('E:\\NoteboxPortable\\vault');
    expect(appState.vaultConfigPath).toBeNull();
    expect(appState.vaultRuntimeCachePath).toBe('E:\\NoteboxPortable\\runtime-cache');
    expect(appState.vaultDiagnostic).toBeNull();
  });

  it('exposes Portable Mode badge and WebView2 runtime-cache display in SettingsModal.svelte', () => {
    const settingsSrc = fs.readFileSync(
      path.join(PROJECT_ROOT, 'src/lib/components/modals/SettingsModal.svelte'),
      'utf8',
    );
    expect(settingsSrc).toMatch(/portable:\s*\{\s*label:\s*'Portable Mode'/);
    expect(settingsSrc).toMatch(/data-testid="portable-runtime-cache-path"/);
    expect(settingsSrc).toMatch(/WebView2 cache:/);
  });
});
