export interface WheelDeltaInput {
  deltaX: number;
  deltaY: number;
  deltaMode?: number;
}

export interface NormalizedWheelResult {
  delta: number;
  isPrecisionTrackpad: boolean;
}

export interface TabScrollStartOptions {
  tauMs?: number;
  instant?: boolean;
  onComplete?: () => void;
}

export interface TabScrollContainerLike {
  scrollLeft: number;
  readonly scrollWidth: number;
  readonly clientWidth: number;
}

export interface TabScrollAnimatorOptions {
  getContainer: () => TabScrollContainerLike | null;
  onFrame?: () => void;
  prefersReducedMotion?: () => boolean;
}

const DEFAULT_WHEEL_TAU_MS = 62;
const DEFAULT_BUTTON_TAU_MS = 75;
const TRACKPAD_TAU_MS = 24;
const MAX_DT_MS = 48;
const SNAP_THRESHOLD_PX = 0.5;

/**
 * Convert mouse wheel / trackpad WheelEvent deltas into normalized CSS pixels.
 * Prefers horizontal deltaX when present; falls back to vertical deltaY for standard mice.
 */
export function normalizeWheelDelta(
  e: WheelDeltaInput,
  clientWidth: number,
): NormalizedWheelResult {
  const raw = e.deltaX !== 0 ? e.deltaX : e.deltaY;
  if (!Number.isFinite(raw) || raw === 0) {
    return { delta: 0, isPrecisionTrackpad: false };
  }

  const mode = e.deltaMode ?? 0;
  let px = raw;
  if (mode === 1) {
    // DOM_DELTA_LINE
    px = raw * 32;
  } else if (mode === 2) {
    // DOM_DELTA_PAGE
    px = raw * Math.max(120, clientWidth * 0.85);
  }

  const isPrecisionTrackpad = mode === 0 && e.deltaX !== 0 && Math.abs(e.deltaX) < 36;
  return { delta: px, isPrecisionTrackpad };
}

function defaultPrefersReducedMotion(): boolean {
  return (
    typeof window !== 'undefined' &&
    typeof window.matchMedia === 'function' &&
    window.matchMedia('(prefers-reduced-motion: reduce)').matches
  );
}

/**
 * Single-loop, interruptible horizontal scroll animator using frame-rate-independent
 * exponential smoothing so rapid wheel/button inputs accumulate cleanly and reverse
 * immediately without competing browser smooth-scroll queues.
 */
export function createTabScrollAnimator(options: TabScrollAnimatorOptions) {
  const {
    getContainer,
    onFrame,
    prefersReducedMotion = defaultPrefersReducedMotion,
  } = options;

  let rafId: number | null = null;
  let running = false;
  let currentLeft = 0;
  let targetLeft = 0;
  let tauMs = DEFAULT_WHEEL_TAU_MS;
  let lastTimestamp = 0;
  let activeOnComplete: (() => void) | undefined;

  function clampTarget(container: TabScrollContainerLike, value: number): number {
    const maxScroll = Math.max(0, container.scrollWidth - container.clientWidth);
    if (!Number.isFinite(value)) return container.scrollLeft;
    return Math.max(0, Math.min(maxScroll, value));
  }

  function stopLoopOnly() {
    if (rafId !== null && typeof cancelAnimationFrame === 'function') {
      cancelAnimationFrame(rafId);
    }
    rafId = null;
    running = false;
    lastTimestamp = 0;
  }

  function finishAnimation(container: TabScrollContainerLike) {
    const finalTarget = clampTarget(container, targetLeft);
    currentLeft = finalTarget;
    targetLeft = finalTarget;
    container.scrollLeft = finalTarget;
    stopLoopOnly();
    onFrame?.();
    const cb = activeOnComplete;
    activeOnComplete = undefined;
    cb?.();
  }

  function step(timestamp: number) {
    const container = getContainer();
    if (!container || !running) {
      stopLoopOnly();
      return;
    }

    const dt =
      lastTimestamp > 0
        ? Math.min(MAX_DT_MS, Math.max(1, timestamp - lastTimestamp))
        : 16;
    lastTimestamp = timestamp;

    targetLeft = clampTarget(container, targetLeft);
    const diff = targetLeft - currentLeft;

    if (Math.abs(diff) <= SNAP_THRESHOLD_PX) {
      finishAnimation(container);
      return;
    }

    const alpha = 1 - Math.exp(-dt / Math.max(8, tauMs));
    currentLeft += diff * alpha;
    container.scrollLeft = currentLeft;
    onFrame?.();

    if (Math.abs(targetLeft - currentLeft) <= SNAP_THRESHOLD_PX) {
      finishAnimation(container);
      return;
    }

    rafId = requestAnimationFrame(step);
  }

  function ensureRunning() {
    if (running) return;
    running = true;
    lastTimestamp = 0;
    if (typeof requestAnimationFrame === 'function') {
      rafId = requestAnimationFrame(step);
    }
  }

  function scrollTo(nextTargetLeft: number, opts: TabScrollStartOptions = {}) {
    const container = getContainer();
    if (!container) return;

    const clamped = clampTarget(container, nextTargetLeft);
    activeOnComplete = opts.onComplete;

    if (
      opts.instant ||
      prefersReducedMotion() ||
      typeof requestAnimationFrame !== 'function'
    ) {
      stopLoopOnly();
      currentLeft = clamped;
      targetLeft = clamped;
      container.scrollLeft = clamped;
      onFrame?.();
      const cb = activeOnComplete;
      activeOnComplete = undefined;
      cb?.();
      return;
    }

    if (!running) {
      currentLeft = container.scrollLeft;
    }
    targetLeft = clamped;

    if (Math.abs(targetLeft - currentLeft) <= SNAP_THRESHOLD_PX) {
      finishAnimation(container);
      return;
    }

    tauMs = opts.tauMs ?? DEFAULT_BUTTON_TAU_MS;
    ensureRunning();
  }

  function scrollBy(delta: number, opts: TabScrollStartOptions = {}) {
    const container = getContainer();
    if (!container || !Number.isFinite(delta) || delta === 0) return;

    const base = running ? targetLeft : container.scrollLeft;
    if (!running) {
      currentLeft = container.scrollLeft;
    }
    scrollTo(base + delta, {
      ...opts,
      tauMs: opts.tauMs ?? DEFAULT_WHEEL_TAU_MS,
    });
  }

  function cancel() {
    stopLoopOnly();
    activeOnComplete = undefined;
    const container = getContainer();
    if (container) {
      currentLeft = container.scrollLeft;
      targetLeft = container.scrollLeft;
    }
  }

  return {
    scrollTo,
    scrollBy,
    cancel,
    isAnimating: () => running,
    getTargetLeft: () => targetLeft,
    TRACKPAD_TAU_MS,
    DEFAULT_WHEEL_TAU_MS,
    DEFAULT_BUTTON_TAU_MS,
  };
}
