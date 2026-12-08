<script lang="ts">
  import { appState } from '$lib/stores/appState.svelte';
  import { FileDown, Printer, FileText, Code, Globe, X, Loader2 } from '@lucide/svelte';

  interface Props {
    open?: boolean;
    onClose?: () => void;
  }

  let { open = false, onClose = () => {} }: Props = $props();

  let isExporting = $state(false);
  let dialogRef = $state<HTMLDivElement | null>(null);
  let closeButtonRef = $state<HTMLButtonElement | null>(null);

  const canExport = $derived(
    Boolean(appState.activeTab) &&
      !appState.isTabLockedAndUnauthenticated(appState.activeTab) &&
      !isExporting,
  );

  function closeModal() {
    onClose();
    appState.setExportModalOpen(false);
  }

  function escapeHtml(text: string): string {
    return text
      .replace(/&/g, '&amp;')
      .replace(/</g, '&lt;')
      .replace(/>/g, '&gt;')
      .replace(/"/g, '&quot;')
      .replace(/'/g, '&#39;');
  }

  function sanitizeFilename(rawTitle: string): string {
    const cleaned = (rawTitle || 'Note')
      .replace(/[<>:"/\\|?*\x00-\x1F]/g, '_')
      .replace(/\s+/g, ' ')
      .trim()
      .replace(/\.+$/, '');
    return cleaned || 'Note';
  }

  function downloadFile(content: string, filename: string, mime: string) {
    const blob = new Blob([content], { type: mime });
    const url = URL.createObjectURL(blob);
    const a = document.createElement('a');
    a.href = url;
    a.download = filename;
    document.body.appendChild(a);
    a.click();
    document.body.removeChild(a);
    setTimeout(() => URL.revokeObjectURL(url), 1000);
  }

  async function exportAsMarkdown() {
    const tab = appState.activeTab;
    if (!tab || isExporting || appState.isTabLockedAndUnauthenticated(tab)) return;
    isExporting = true;
    try {
      const filename = `${sanitizeFilename(tab.title)}.md`;
      downloadFile(tab.content, filename, 'text/markdown');
      appState.pushToast({ type: 'success', message: `Exported ${filename}` });
      closeModal();
    } catch (err: any) {
      appState.pushToast({
        type: 'error',
        message: 'Failed to export Markdown.',
        detail: err?.message || String(err),
      });
    } finally {
      isExporting = false;
    }
  }

  async function exportAsText() {
    const tab = appState.activeTab;
    if (!tab || isExporting || appState.isTabLockedAndUnauthenticated(tab)) return;
    isExporting = true;
    try {
      const plain = tab.content
        .split('\n')
        .map((l) => l.replace(/^#+\s*/, '').trim())
        .join('\n');
      const filename = `${sanitizeFilename(tab.title)}.txt`;
      downloadFile(plain, filename, 'text/plain');
      appState.pushToast({ type: 'success', message: `Exported ${filename}` });
      closeModal();
    } catch (err: any) {
      appState.pushToast({
        type: 'error',
        message: 'Failed to export plain text.',
        detail: err?.message || String(err),
      });
    } finally {
      isExporting = false;
    }
  }

  async function exportAsHtml() {
    const tab = appState.activeTab;
    if (!tab || isExporting || appState.isTabLockedAndUnauthenticated(tab)) return;
    isExporting = true;
    try {
      const { markdownToHtml } = await import('$lib/utils/markdown');
      const bodyHtml = markdownToHtml(tab.content);
      const safeTitle = escapeHtml(tab.title || 'Note');
      const fullHtml = `<!DOCTYPE html>
<html lang="en">
<head>
  <meta charset="UTF-8">
  <title>${safeTitle}</title>
  <style>
    body { font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, sans-serif; max-width: 800px; margin: 40px auto; padding: 0 20px; line-height: 1.6; color: #1a1a1a; }
    h1, h2, h3 { color: #111; }
    table { border-collapse: collapse; width: 100%; margin: 1em 0; }
    th, td { border: 1px solid #ddd; padding: 8px 12px; text-align: left; }
    th { background-color: #f5f5f5; }
    code { font-family: monospace; background: #eee; padding: 2px 4px; border-radius: 3px; }
    pre { background: #f8f8f8; border: 1px solid #eee; padding: 12px; border-radius: 6px; overflow-x: auto; }
  </style>
</head>
<body>
  ${bodyHtml}
</body>
</html>`;
      const filename = `${sanitizeFilename(tab.title)}.html`;
      downloadFile(fullHtml, filename, 'text/html');
      appState.pushToast({ type: 'success', message: `Exported ${filename}` });
      closeModal();
    } catch (err: any) {
      appState.pushToast({
        type: 'error',
        message: 'Failed to export HTML document.',
        detail: err?.message || String(err),
      });
    } finally {
      isExporting = false;
    }
  }

  function handlePrint() {
    if (!appState.activeTab || isExporting || appState.isTabLockedAndUnauthenticated(appState.activeTab)) return;
    isExporting = true;
    try {
      window.print();
      closeModal();
    } catch (err: any) {
      appState.pushToast({
        type: 'error',
        message: 'Failed to open print dialog.',
        detail: err?.message || String(err),
      });
    } finally {
      isExporting = false;
    }
  }

  function handleWindowKeydown(e: KeyboardEvent) {
    if (!open) return;
    if (e.key === 'Escape') {
      e.preventDefault();
      e.stopPropagation();
      if (!isExporting) closeModal();
      return;
    }
    if (e.key === 'Tab' && dialogRef) {
      const focusable = dialogRef.querySelectorAll<HTMLElement>(
        'button:not([disabled]), [href], input:not([disabled]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex="-1"])'
      );
      if (focusable.length === 0) return;
      const first = focusable[0];
      const last = focusable[focusable.length - 1];
      if (!dialogRef.contains(document.activeElement)) {
        e.preventDefault();
        first.focus();
      } else if (e.shiftKey && document.activeElement === first) {
        e.preventDefault();
        last.focus();
      } else if (!e.shiftKey && document.activeElement === last) {
        e.preventDefault();
        first.focus();
      }
    }
  }

  $effect(() => {
    if (open) {
      const timer = setTimeout(() => {
        const firstEnabled = dialogRef?.querySelector<HTMLElement>('button:not([disabled])') ?? closeButtonRef;
        firstEnabled?.focus();
      }, 40);
      return () => clearTimeout(timer);
    }
  });
</script>

<svelte:window onkeydown={handleWindowKeydown} />

{#if open}
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <div
    class="fixed inset-0 z-50 flex items-center justify-center p-4 bg-black/45 backdrop-blur-sm select-none"
    onclick={() => { if (!isExporting) closeModal(); }}
    role="dialog"
    aria-modal="true"
    aria-labelledby="export-modal-title"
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
          <FileDown size={16} style="color: var(--accent);" />
          <h3 id="export-modal-title" class="font-semibold text-sm" style="color: var(--text-primary);">Share & Export Note</h3>
        </div>
        <button
          bind:this={closeButtonRef}
          type="button"
          onclick={closeModal}
          disabled={isExporting}
          aria-label="Close Export Modal"
          class="p-1 rounded-lg hover:opacity-75 cursor-pointer disabled:opacity-45"
        >
          <X size={15} style="color: var(--text-tertiary);" />
        </button>
      </div>

      {#if appState.activeTab}
        <p class="text-xs truncate" style="color: var(--text-secondary);">
          Export "{appState.activeTab.title || 'Note'}" into your format of choice:
        </p>
      {:else}
        <p class="text-xs" style="color: var(--text-tertiary);">
          Open a note tab to export or print.
        </p>
      {/if}

      <!-- Options -->
      <div class="space-y-2">
        <button
          type="button"
          onclick={exportAsMarkdown}
          disabled={!canExport}
          class="w-full p-2.5 rounded-xl border flex items-center gap-3 text-xs font-medium hover:opacity-85 transition cursor-pointer text-left shadow-2xs disabled:opacity-45 disabled:cursor-not-allowed"
          style="background-color: var(--bg-card); border-color: var(--border-subtle); color: var(--text-primary);"
        >
          {#if isExporting}
            <Loader2 size={16} class="animate-spin" style="color: var(--accent);" />
          {:else}
            <Code size={16} style="color: var(--accent);" />
          {/if}
          <div>
            <div class="font-semibold">Markdown (.md)</div>
            <div class="text-[10px]" style="color: var(--text-tertiary);">Original plain text format</div>
          </div>
        </button>

        <button
          type="button"
          onclick={exportAsText}
          disabled={!canExport}
          class="w-full p-2.5 rounded-xl border flex items-center gap-3 text-xs font-medium hover:opacity-85 transition cursor-pointer text-left shadow-2xs disabled:opacity-45 disabled:cursor-not-allowed"
          style="background-color: var(--bg-card); border-color: var(--border-subtle); color: var(--text-primary);"
        >
          <FileText size={16} style="color: var(--accent);" />
          <div>
            <div class="font-semibold">Plain Text (.txt)</div>
            <div class="text-[10px]" style="color: var(--text-tertiary);">Clean unformatted text</div>
          </div>
        </button>

        <button
          type="button"
          onclick={exportAsHtml}
          disabled={!canExport}
          class="w-full p-2.5 rounded-xl border flex items-center gap-3 text-xs font-medium hover:opacity-85 transition cursor-pointer text-left shadow-2xs disabled:opacity-45 disabled:cursor-not-allowed"
          style="background-color: var(--bg-card); border-color: var(--border-subtle); color: var(--text-primary);"
        >
          <Globe size={16} style="color: var(--accent);" />
          <div>
            <div class="font-semibold">HTML Document (.html)</div>
            <div class="text-[10px]" style="color: var(--text-tertiary);">Web-styled formatted view</div>
          </div>
        </button>

        <button
          type="button"
          onclick={handlePrint}
          disabled={!canExport}
          class="w-full p-2.5 rounded-xl border flex items-center gap-3 text-xs font-medium hover:opacity-85 transition cursor-pointer text-left shadow-2xs disabled:opacity-45 disabled:cursor-not-allowed"
          style="background-color: var(--bg-card); border-color: var(--border-subtle); color: var(--text-primary);"
        >
          <Printer size={16} style="color: var(--accent);" />
          <div>
            <div class="font-semibold">Print / Save as PDF</div>
            <div class="text-[10px]" style="color: var(--text-tertiary);">Windows system print dialog</div>
          </div>
        </button>
      </div>
    </div>
  </div>
{/if}
