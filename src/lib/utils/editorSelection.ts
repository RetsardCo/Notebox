export interface RectLike {
  left: number;
  right: number;
  top: number;
  bottom: number;
}

export type EditorPointerHitKind =
  | 'text'
  | 'empty-block'
  | 'outer-whitespace'
  | 'below-content'
  | 'inner-whitespace';

export interface EditorPointerClassificationInput {
  clientX: number;
  clientY: number;
  pmRect: RectLike;
  firstBlockRect: RectLike | null;
  lastBlockRect: RectLike | null;
  textLineRects: RectLike[];
  isEmptyBlockAtPoint: boolean;
  isAtomicBlockHit: boolean;
  verticalTolerancePx?: number;
}

const VERTICAL_TEXT_TOLERANCE_PX = 3;
const MAX_HALF_LEADING_PX = 20;
const HORIZONTAL_LEFT_TOLERANCE_PX = 3;
const HORIZONTAL_RIGHT_TOLERANCE_PX = 5;
const BLOCK_VERTICAL_BOUNDARY_PX = 2;

export function classifyEditorPointerHit(
  input: EditorPointerClassificationInput,
): EditorPointerHitKind {
  const {
    clientX,
    clientY,
    pmRect,
    firstBlockRect,
    lastBlockRect,
    textLineRects,
    isEmptyBlockAtPoint,
    isAtomicBlockHit,
    verticalTolerancePx = VERTICAL_TEXT_TOLERANCE_PX,
  } = input;

  if (lastBlockRect && clientY > lastBlockRect.bottom + BLOCK_VERTICAL_BOUNDARY_PX) {
    return 'below-content';
  }
  if (clientY > pmRect.bottom) {
    return 'below-content';
  }
  if (clientX < pmRect.left || clientX > pmRect.right) {
    return 'outer-whitespace';
  }
  if (firstBlockRect && clientY < firstBlockRect.top - BLOCK_VERTICAL_BOUNDARY_PX) {
    return 'outer-whitespace';
  }
  if (isAtomicBlockHit) {
    return 'text';
  }

  for (const rect of textLineRects) {
    if (rect.right <= rect.left && rect.bottom <= rect.top) continue;
    if (
      clientY >= rect.top - verticalTolerancePx &&
      clientY <= rect.bottom + verticalTolerancePx &&
      clientX >= rect.left - HORIZONTAL_LEFT_TOLERANCE_PX &&
      clientX <= rect.right + HORIZONTAL_RIGHT_TOLERANCE_PX
    ) {
      return 'text';
    }
  }

  if (isEmptyBlockAtPoint) {
    return 'empty-block';
  }

  return 'inner-whitespace';
}

export function shouldPreventEditorMouseDown(
  hitKind: EditorPointerHitKind,
  hasSelection: boolean,
): boolean {
  switch (hitKind) {
    case 'outer-whitespace':
    case 'below-content':
      return true;
    case 'inner-whitespace':
    case 'empty-block':
      return hasSelection;
    case 'text':
      return false;
  }
}

export function isScrollbarPointerEvent(
  container: HTMLElement,
  clientX: number,
  clientY: number,
): boolean {
  const rect = container.getBoundingClientRect();
  const hasVerticalScrollbar = container.scrollHeight > container.clientHeight;
  const hasHorizontalScrollbar = container.scrollWidth > container.clientWidth;
  const contentRight = rect.left + container.clientLeft + container.clientWidth;
  const contentBottom = rect.top + container.clientTop + container.clientHeight;

  return (
    (hasVerticalScrollbar && clientX >= contentRight) ||
    (hasHorizontalScrollbar && clientY >= contentBottom)
  );
}

export function parseCssZoom(value: string | null | undefined): number {
  if (!value) return 1;
  const trimmed = value.trim().toLowerCase();
  if (!trimmed || trimmed === 'normal' || trimmed === 'reset') return 1;
  if (trimmed.endsWith('%')) {
    const pct = parseFloat(trimmed.slice(0, -1));
    return Number.isFinite(pct) && pct > 0 ? pct / 100 : 1;
  }
  const num = parseFloat(trimmed);
  return Number.isFinite(num) && num > 0 ? num : 1;
}

export function getEffectiveZoomScale(
  el: Element,
  pmEl?: HTMLElement | null,
  pmRect?: RectLike | null,
): number {
  if (pmEl && pmEl.offsetWidth > 10) {
    const rectWidth = pmRect ? pmRect.right - pmRect.left : pmEl.getBoundingClientRect().width;
    if (rectWidth > 0) {
      const ratio = rectWidth / pmEl.offsetWidth;
      if (Number.isFinite(ratio) && ratio >= 0.25 && ratio <= 4) {
        return ratio;
      }
    }
  }

  const win = el.ownerDocument?.defaultView;
  let scale = 1;
  let cur: Element | null = el;
  while (cur) {
    const computedZoom =
      win && typeof win.getComputedStyle === 'function'
        ? win.getComputedStyle(cur).zoom
        : undefined;
    const inlineZoom = (cur as HTMLElement).style?.zoom;
    const factor =
      computedZoom && computedZoom !== 'normal'
        ? parseCssZoom(computedZoom)
        : parseCssZoom(inlineZoom);
    if (factor !== 1) {
      scale *= factor;
    }
    cur = cur.parentElement;
  }
  return Number.isFinite(scale) && scale > 0 ? Math.min(4, Math.max(0.25, scale)) : 1;
}

export function computeLineHalfLeadingPx(
  computedLineHeightPx: number,
  glyphHeightPx: number,
  zoomScale: number = 1,
): number {
  const safeZoom = Number.isFinite(zoomScale) && zoomScale > 0 ? zoomScale : 1;
  if (!Number.isFinite(computedLineHeightPx) || !Number.isFinite(glyphHeightPx)) return 0;
  const scaledLineHeight = computedLineHeightPx * safeZoom;
  if (scaledLineHeight <= glyphHeightPx) return 0;
  return Math.min(MAX_HALF_LEADING_PX * safeZoom, (scaledLineHeight - glyphHeightPx) / 2);
}

function getLineHalfLeadingPx(el: Element, glyphHeight: number, zoomScale: number): number {
  const win = el.ownerDocument?.defaultView;
  if (!win || typeof win.getComputedStyle !== 'function') return 0;
  const style = win.getComputedStyle(el);
  let lineHeight = parseFloat(style.lineHeight);
  if (!Number.isFinite(lineHeight)) {
    const fontSize = parseFloat(style.fontSize);
    lineHeight = Number.isFinite(fontSize) ? fontSize * 1.2 : NaN;
  }
  return computeLineHalfLeadingPx(lineHeight, glyphHeight, zoomScale);
}

function collectTextLineRectsForElement(el: Element, zoomScale: number): RectLike[] {
  const doc = el.ownerDocument;
  if (!doc || typeof doc.createTreeWalker !== 'function' || typeof doc.createRange !== 'function') {
    return [];
  }

  const blockRect = el.getBoundingClientRect();
  const rects: RectLike[] = [];
  const walker = doc.createTreeWalker(el, NodeFilter.SHOW_TEXT);
  const range = doc.createRange();
  let node: Node | null = walker.nextNode();
  while (node) {
    if (node.textContent && node.textContent.length > 0) {
      const parentEl = node.parentElement ?? el;
      range.selectNodeContents(node);
      const clientRects = range.getClientRects();
      for (let i = 0; i < clientRects.length; i++) {
        const r = clientRects[i];
        if (r.width > 0 || r.height > 0) {
          const halfLeading = getLineHalfLeadingPx(parentEl, r.height, zoomScale);
          rects.push({
            left: r.left,
            right: r.right,
            top: Math.max(blockRect.top, r.top - halfLeading),
            bottom: Math.min(blockRect.bottom, r.bottom + halfLeading),
          });
        }
      }
    }
    node = walker.nextNode();
  }
  return rects;
}

function findDirectChildOf(parent: HTMLElement, node: Node | null): Element | null {
  let current: Node | null = node;
  while (current && current !== parent) {
    if (current.parentNode === parent && current instanceof Element) {
      return current;
    }
    current = current.parentNode;
  }
  return null;
}

export function inspectEditorPointerHit(
  pmEl: HTMLElement,
  target: HTMLElement | null,
  clientX: number,
  clientY: number,
): EditorPointerHitKind {
  const pmRect = pmEl.getBoundingClientRect();
  const firstChild = pmEl.firstElementChild;
  const lastChild = pmEl.lastElementChild;
  const firstBlockRect = firstChild ? firstChild.getBoundingClientRect() : null;
  const lastBlockRect = lastChild ? lastChild.getBoundingClientRect() : null;

  // Fast-path boundary classification without walking text nodes
  if (lastBlockRect && clientY > lastBlockRect.bottom + BLOCK_VERTICAL_BOUNDARY_PX) {
    return 'below-content';
  }
  if (clientY > pmRect.bottom) {
    return 'below-content';
  }
  if (clientX < pmRect.left || clientX > pmRect.right) {
    return 'outer-whitespace';
  }
  if (firstBlockRect && clientY < firstBlockRect.top - BLOCK_VERTICAL_BOUNDARY_PX) {
    return 'outer-whitespace';
  }

  const isAtomicBlockHit = Boolean(target && pmEl.contains(target) && target.closest('img, hr'));
  if (isAtomicBlockHit) {
    return 'text';
  }

  const candidateBlocks: Element[] = [];
  const directTargetBlock = target && pmEl.contains(target) ? findDirectChildOf(pmEl, target) : null;
  if (directTargetBlock) {
    candidateBlocks.push(directTargetBlock);
  } else {
    const children = pmEl.children;
    for (let i = 0; i < children.length; i++) {
      const child = children[i];
      const rect = child.getBoundingClientRect();
      if (clientY >= rect.top - 4 && clientY <= rect.bottom + 4) {
        candidateBlocks.push(child);
      }
    }
  }

  const zoomScale = getEffectiveZoomScale(pmEl, pmEl, pmRect);
  const textLineRects: RectLike[] = [];
  for (const block of candidateBlocks) {
    textLineRects.push(...collectTextLineRectsForElement(block, zoomScale));
  }

  let isEmptyBlockAtPoint = false;
  const leafBlock =
    target && pmEl.contains(target)
      ? target.closest('p, h1, h2, h3, li, td, th, pre')
      : candidateBlocks[0] ?? null;
  if (leafBlock && pmEl.contains(leafBlock) && (leafBlock.textContent || '').length === 0) {
    const r = leafBlock.getBoundingClientRect();
    if (clientY >= r.top - 2 && clientY <= r.bottom + 2 && clientX >= r.left && clientX <= r.right) {
      isEmptyBlockAtPoint = true;
    }
  }

  return classifyEditorPointerHit({
    clientX,
    clientY,
    pmRect,
    firstBlockRect,
    lastBlockRect,
    textLineRects,
    isEmptyBlockAtPoint,
    isAtomicBlockHit,
  });
}
