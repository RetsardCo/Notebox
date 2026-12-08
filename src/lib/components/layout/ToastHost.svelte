<script lang="ts">
  import { AlertCircle, AlertTriangle, CheckCircle2, Info, X } from '@lucide/svelte';

  export interface ToastItem {
    id: string;
    type: 'success' | 'error' | 'warning' | 'info';
    message: string;
    detail?: string;
    durationMs?: number;
    actionLabel?: string;
    actionPending?: boolean;
    onAction?: () => Promise<void> | void;
  }

  interface Props {
    toasts?: ToastItem[];
    onDismiss?: (id: string) => void;
    onAction?: (id: string) => Promise<void> | void;
    onPause?: (id: string) => void;
    onResume?: (id: string) => void;
  }

  let {
    toasts = [],
    onDismiss,
    onAction,
    onPause,
    onResume,
  }: Props = $props();

  async function handleAction(toast: ToastItem) {
    if (toast.actionPending) return;
    if (onAction) {
      await onAction(toast.id);
    } else if (toast.onAction) {
      await toast.onAction();
    }
  }

  function accentBorderColor(type: ToastItem['type']): string {
    switch (type) {
      case 'error':
        return '#ef4444';
      case 'warning':
        return '#f59e0b';
      case 'success':
        return '#10b981';
      default:
        return 'var(--accent)';
    }
  }
</script>

<div
  class="fixed bottom-12 right-4 z-[90] flex flex-col gap-2 max-w-[360px] w-[calc(100vw-32px)] pointer-events-none"
  aria-label="Notifications"
>
  {#each toasts as toast (toast.id)}
    {@const isError = toast.type === 'error'}
    <div
      role={isError ? 'alert' : 'status'}
      aria-live={isError ? 'assertive' : 'polite'}
      aria-atomic="true"
      onmouseenter={() => onPause?.(toast.id)}
      onmouseleave={() => onResume?.(toast.id)}
      onfocusin={() => onPause?.(toast.id)}
      onfocusout={(e) => {
        if (!e.currentTarget.contains(e.relatedTarget as Node | null)) {
          onResume?.(toast.id);
        }
      }}
      class="pointer-events-auto flex items-start gap-2.5 rounded-xl border border-l-[3px] px-3 py-2.5 shadow-lg backdrop-blur-md text-xs transition-all"
      style="background-color: var(--bg-modal); border-color: var(--border); border-left-color: {accentBorderColor(toast.type)}; color: var(--text-primary);"
    >
      <div class="mt-0.5 shrink-0" aria-hidden="true">
        {#if toast.type === 'error'}
          <AlertCircle size={15} class="text-red-500 dark:text-red-400" />
        {:else if toast.type === 'warning'}
          <AlertTriangle size={15} class="text-amber-500" />
        {:else if toast.type === 'success'}
          <CheckCircle2 size={15} class="text-emerald-500" />
        {:else}
          <Info size={15} style="color: var(--accent);" />
        {/if}
      </div>

      <div class="flex-1 min-w-0">
        <p class="font-medium leading-snug break-words" style="color: var(--text-primary);">
          {toast.message}
        </p>
        {#if toast.detail}
          <p class="mt-0.5 text-[11px] leading-snug break-words" style="color: var(--text-secondary);">
            {toast.detail}
          </p>
        {/if}
      </div>

      <div class="flex items-center gap-1 shrink-0">
        {#if toast.actionLabel}
          <button
            type="button"
            disabled={Boolean(toast.actionPending)}
            onclick={() => handleAction(toast)}
            class="min-h-6 px-2.5 py-1 rounded-lg text-[11px] font-semibold cursor-pointer hover:brightness-105 active:scale-95 transition disabled:opacity-60 disabled:cursor-not-allowed shrink-0"
            style="background-color: var(--accent); color: var(--accent-contrast, #ffffff);"
          >
            {#if toast.actionPending}
              {toast.actionLabel.toLowerCase() === 'undo' ? 'Restoring...' : 'Working...'}
            {:else}
              {toast.actionLabel}
            {/if}
          </button>
        {/if}

        <button
          type="button"
          onclick={() => onDismiss?.(toast.id)}
          class="w-6 h-6 flex items-center justify-center rounded-lg hover:bg-black/5 dark:hover:bg-white/10 transition-colors cursor-pointer shrink-0"
          style="color: var(--text-secondary);"
          title="Dismiss"
          aria-label="Dismiss notification"
        >
          <X size={13} />
        </button>
      </div>
    </div>
  {/each}
</div>
