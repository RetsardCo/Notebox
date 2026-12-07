export interface RectSpan {
  left: number;
  right: number;
}

export interface AutoFollowScrollInput {
  scrollLeft: number;
  scrollWidth: number;
  clientWidth: number;
  containerRect: RectSpan;
  tabRect: RectSpan;
  isFirstTab: boolean;
  canScrollLeft: boolean;
  chevronWidth?: number;
  edgePadding?: number;
  tolerancePx?: number;
}

/**
 * Return true when the active tab is completely visible within the tab strip viewport
 * (or covers an ultra-narrow container that is narrower than the tab itself).
 */
export function isTabFullyVisible(
  containerRect: RectSpan,
  tabRect: RectSpan,
  tolerancePx = 1,
): boolean {
  const containerWidth = containerRect.right - containerRect.left;
  const tabWidth = tabRect.right - tabRect.left;
  if (tabWidth > containerWidth + tolerancePx) {
    return (
      tabRect.left <= containerRect.left + tolerancePx &&
      tabRect.right >= containerRect.right - tolerancePx
    );
  }
  return (
    tabRect.left >= containerRect.left - tolerancePx &&
    tabRect.right <= containerRect.right + tolerancePx
  );
}

/**
 * Compute the minimal horizontal scrollLeft target needed to keep a tab visible,
 * or null when the tab is already within the visible tab-strip bounds.
 */
export function computeAutoFollowScrollLeft(
  input: AutoFollowScrollInput,
): number | null {
  const {
    scrollLeft,
    scrollWidth,
    clientWidth,
    containerRect,
    tabRect,
    isFirstTab,
    canScrollLeft,
    chevronWidth = 30,
    edgePadding = 4,
    tolerancePx = 1,
  } = input;

  if (isFirstTab) {
    return scrollLeft > tolerancePx ? 0 : null;
  }

  if (isTabFullyVisible(containerRect, tabRect, tolerancePx)) {
    return null;
  }

  const containerWidth = Math.max(1, containerRect.right - containerRect.left);
  const elLeftInScroll = tabRect.left - containerRect.left + scrollLeft;
  const elRightInScroll = tabRect.right - containerRect.left + scrollLeft;
  const maxScroll = Math.max(0, scrollWidth - clientWidth);

  if (tabRect.left < containerRect.left - tolerancePx) {
    const target = Math.floor(elLeftInScroll - edgePadding);
    return Math.max(0, Math.min(maxScroll, target));
  }

  let target = Math.ceil(elRightInScroll - containerWidth + edgePadding);
  if (!canScrollLeft && target > 2) {
    // Compensate once for the Left Scroll Chevron (~24px button + 6px gap) about to mount.
    target += chevronWidth;
  }
  const effectiveMaxScroll =
    !canScrollLeft && target > 2
      ? Math.max(maxScroll, scrollWidth - Math.max(1, clientWidth - chevronWidth))
      : maxScroll;
  return Math.max(0, Math.min(effectiveMaxScroll, target));
}
