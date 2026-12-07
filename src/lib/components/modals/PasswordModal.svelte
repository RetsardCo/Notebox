<script lang="ts">
  import { appState } from '$lib/stores/appState.svelte';
  import { Lock, Unlock, X, AlertCircle, Eye, EyeOff } from '@lucide/svelte';

  let password = $state('');
  let confirmPassword = $state('');
  let showPassword = $state(false);
  let errorMessage = $state('');
  let isSubmitting = $state(false);
  let dialogRef = $state<HTMLDivElement | null>(null);
  let passwordInputRef = $state<HTMLInputElement | null>(null);

  function resetForm() {
    password = '';
    confirmPassword = '';
    showPassword = false;
    errorMessage = '';
    isSubmitting = false;
  }

  function closeModal() {
    if (isSubmitting) return;
    appState.closePasswordModal();
    resetForm();
  }

  function formatPasswordError(err: unknown, mode: 'lock' | 'unlock' | 'remove_lock'): string {
    const raw =
      err instanceof Error
        ? err.message
        : typeof err === 'string'
          ? err
          : err != null
            ? String(err)
            : '';
    const lower = raw.toLowerCase();
    if (lower.includes('incorrect password') || lower.includes('invalid password') || lower.includes('wrong password')) {
      return 'Incorrect password. Please try again.';
    }
    if (lower.includes('note not found')) {
      return 'This note could not be found.';
    }
    if (lower.includes('already locked')) {
      return 'This note is already locked.';
    }
    if (lower.includes('not locked')) {
      return 'This note is not currently locked.';
    }
    if (lower.includes('at least')) {
      return 'Password must be at least 4 characters long.';
    }
    if (mode === 'lock') return 'Could not lock note. Please try again.';
    if (mode === 'remove_lock') return 'Could not remove lock. Please try again.';
    return 'Incorrect password or unable to unlock note.';
  }

  $effect(() => {
    if (appState.passwordModalOpen) {
      const timer = setTimeout(() => {
        passwordInputRef?.focus();
      }, 30);
      return () => clearTimeout(timer);
    }
    resetForm();
  });

  function handleWindowKeydown(e: KeyboardEvent) {
    if (!appState.passwordModalOpen) return;
    if (e.key === 'Escape') {
      e.preventDefault();
      e.stopPropagation();
      closeModal();
    }
  }

  function handleDialogKeydown(e: KeyboardEvent) {
    if (e.key === 'Escape') {
      e.preventDefault();
      e.stopPropagation();
      closeModal();
      return;
    }
    if (e.key === 'Tab' && dialogRef) {
      const focusable = dialogRef.querySelectorAll<HTMLElement>(
        'button:not([disabled]), input:not([disabled]), [tabindex]:not([tabindex="-1"])',
      );
      if (focusable.length === 0) return;
      const first = focusable[0];
      const last = focusable[focusable.length - 1];
      if (!dialogRef.contains(document.activeElement)) {
        e.preventDefault();
        (e.shiftKey ? last : first).focus();
        return;
      }
      if (e.shiftKey && document.activeElement === first) {
        e.preventDefault();
        last.focus();
      } else if (!e.shiftKey && document.activeElement === last) {
        e.preventDefault();
        first.focus();
      }
    }
  }

  async function handleLockSubmit() {
    if (!appState.targetNoteForPassword || isSubmitting) return;
    if (password.length < 4) {
      errorMessage = 'Password must be at least 4 characters long.';
      return;
    }
    if (password !== confirmPassword) {
      errorMessage = 'Passwords do not match.';
      return;
    }

    isSubmitting = true;
    errorMessage = '';
    try {
      await appState.lockNote(appState.targetNoteForPassword.id, password);
      appState.closePasswordModal();
      resetForm();
      appState.pushToast({ type: 'success', message: 'Note locked.' });
    } catch (e) {
      errorMessage = formatPasswordError(e, 'lock');
    } finally {
      isSubmitting = false;
    }
  }

  async function handleUnlockSubmit() {
    const targetId = appState.targetNoteForPassword?.id;
    if (!targetId || isSubmitting) return;
    if (!password) {
      errorMessage = 'Please enter password.';
      return;
    }

    isSubmitting = true;
    errorMessage = '';
    try {
      await appState.unlockNote(targetId, password);
      if (appState.targetNoteForPassword?.id === targetId) {
        appState.closePasswordModal();
      }
      resetForm();
    } catch (e) {
      errorMessage = formatPasswordError(e, 'unlock');
    } finally {
      isSubmitting = false;
    }
  }

  async function handleRemoveLockSubmit() {
    if (!appState.targetNoteForPassword || isSubmitting) return;
    if (!password) {
      errorMessage = 'Please enter password.';
      return;
    }

    isSubmitting = true;
    errorMessage = '';
    try {
      await appState.removeNoteLock(appState.targetNoteForPassword.id, password);
      appState.closePasswordModal();
      resetForm();
      appState.pushToast({ type: 'success', message: 'Password lock removed.' });
    } catch (e) {
      errorMessage = formatPasswordError(e, 'remove_lock');
    } finally {
      isSubmitting = false;
    }
  }

  function handleFormSubmit(e: SubmitEvent) {
    e.preventDefault();
    if (appState.passwordModalMode === 'lock') {
      void handleLockSubmit();
    } else if (appState.passwordModalMode === 'remove_lock') {
      void handleRemoveLockSubmit();
    } else {
      void handleUnlockSubmit();
    }
  }
</script>

<svelte:window onkeydown={handleWindowKeydown} />

{#if appState.passwordModalOpen}
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <div
    class="fixed inset-0 z-50 flex items-center justify-center p-4 bg-black/45 backdrop-blur-sm select-none"
    onclick={closeModal}
    onkeydown={handleDialogKeydown}
    role="dialog"
    aria-modal="true"
    aria-labelledby="password-modal-title"
    tabindex="-1"
  >
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div
      bind:this={dialogRef}
      class="w-full max-w-sm rounded-[16px] border shadow-2xl p-5 space-y-4"
      style="background-color: var(--bg-modal); border-color: var(--border);"
      onclick={(e) => e.stopPropagation()}
    >
      <!-- Header -->
      <div class="flex items-center justify-between">
        <div class="flex items-center gap-2">
          {#if appState.passwordModalMode === 'lock'}
            <Lock size={16} style="color: var(--accent);" />
            <h3 id="password-modal-title" class="font-semibold text-sm" style="color: var(--text-primary);">Lock Note</h3>
          {:else if appState.passwordModalMode === 'remove_lock'}
            <Unlock size={16} style="color: var(--accent);" />
            <h3 id="password-modal-title" class="font-semibold text-sm" style="color: var(--text-primary);">Remove Password Lock</h3>
          {:else}
            <Unlock size={16} style="color: var(--accent);" />
            <h3 id="password-modal-title" class="font-semibold text-sm" style="color: var(--text-primary);">Unlock Note</h3>
          {/if}
        </div>
        <button
          type="button"
          disabled={isSubmitting}
          onclick={closeModal}
          class="p-1 rounded-lg hover:opacity-75 cursor-pointer disabled:opacity-40 disabled:cursor-not-allowed"
          aria-label="Close dialog"
          title="Close"
        >
          <X size={15} style="color: var(--text-tertiary);" />
        </button>
      </div>

      <!-- Description -->
      <p class="text-xs" style="color: var(--text-secondary);">
        {#if appState.passwordModalMode === 'lock'}
          Protect "{appState.targetNoteForPassword?.title || 'Untitled Note'}" with AES-256 encryption.
        {:else if appState.passwordModalMode === 'remove_lock'}
          Enter current password to remove encryption lock from "{appState.targetNoteForPassword?.title || 'Untitled Note'}".
        {:else}
          Enter password to unlock and view "{appState.targetNoteForPassword?.title || 'Untitled Note'}".
        {/if}
      </p>

      <!-- Input Form -->
      <form onsubmit={handleFormSubmit} class="space-y-4" novalidate>
        <div class="space-y-3">
          <div>
            <label for="note-password-input" class="text-[11px] font-medium" style="color: var(--text-primary);">Password</label>
            <div class="relative mt-1">
              <input
                bind:this={passwordInputRef}
                id="note-password-input"
                type={showPassword ? 'text' : 'password'}
                bind:value={password}
                disabled={isSubmitting}
                placeholder="Enter password..."
                aria-invalid={Boolean(errorMessage)}
                aria-describedby={errorMessage ? 'password-modal-error' : undefined}
                class="w-full pl-3 pr-9 py-2 rounded-xl border text-xs outline-none disabled:opacity-60"
                style="background-color: var(--bg-input); border-color: var(--border); color: var(--text-primary);"
              />
              <button
                type="button"
                onclick={() => (showPassword = !showPassword)}
                disabled={isSubmitting}
                class="absolute right-2 top-1/2 -translate-y-1/2 p-1 rounded-md hover:bg-black/5 dark:hover:bg-white/10 cursor-pointer disabled:opacity-40"
                style="color: var(--text-tertiary);"
                aria-label={showPassword ? 'Hide password' : 'Show password'}
                aria-pressed={showPassword}
                title={showPassword ? 'Hide password' : 'Show password'}
              >
                {#if showPassword}
                  <EyeOff size={14} />
                {:else}
                  <Eye size={14} />
                {/if}
              </button>
            </div>
          </div>

          {#if appState.passwordModalMode === 'lock'}
            <div>
              <label for="note-confirm-password-input" class="text-[11px] font-medium" style="color: var(--text-primary);">Confirm Password</label>
              <input
                id="note-confirm-password-input"
                type={showPassword ? 'text' : 'password'}
                bind:value={confirmPassword}
                disabled={isSubmitting}
                placeholder="Confirm password..."
                aria-invalid={Boolean(errorMessage)}
                aria-describedby={errorMessage ? 'password-modal-error' : undefined}
                class="w-full px-3 py-2 mt-1 rounded-xl border text-xs outline-none disabled:opacity-60"
                style="background-color: var(--bg-input); border-color: var(--border); color: var(--text-primary);"
              />
            </div>
          {/if}

          {#if errorMessage}
            <div id="password-modal-error" role="alert" class="flex items-center gap-1.5 text-xs text-red-500">
              <AlertCircle size={13} class="shrink-0" />
              <span>{errorMessage}</span>
            </div>
          {/if}
        </div>

        <!-- Footer Buttons -->
        <div class="flex items-center justify-end gap-2 pt-2 border-t" style="border-color: var(--border-subtle);">
          <button
            type="button"
            disabled={isSubmitting}
            onclick={closeModal}
            class="px-3.5 py-1.5 rounded-xl border text-xs font-medium hover:opacity-80 transition cursor-pointer disabled:opacity-40 disabled:cursor-not-allowed"
            style="border-color: var(--border); color: var(--text-secondary);"
          >
            Cancel
          </button>

          <button
            type="submit"
            disabled={isSubmitting}
            class="px-3.5 py-1.5 rounded-xl text-xs font-medium hover:opacity-90 transition cursor-pointer shadow-xs disabled:opacity-60 disabled:cursor-not-allowed"
            style="background-color: var(--accent); color: var(--accent-contrast, #ffffff);"
          >
            {#if isSubmitting}
              {appState.passwordModalMode === 'lock'
                ? 'Locking...'
                : appState.passwordModalMode === 'remove_lock'
                  ? 'Removing Lock...'
                  : 'Unlocking...'}
            {:else}
              {appState.passwordModalMode === 'lock'
                ? 'Lock Note'
                : appState.passwordModalMode === 'remove_lock'
                  ? 'Remove Lock'
                  : 'Unlock Note'}
            {/if}
          </button>
        </div>
      </form>
    </div>
  </div>
{/if}
