// @ts-nocheck
import { describe, it, expect, beforeEach, afterEach, vi } from 'vitest';
import * as fs from 'node:fs';
import * as path from 'node:path';
import { appState } from '../stores/appState.svelte';
import { sessionService } from '../services/ipc';
import {
  createTabScrollAnimator,
  normalizeWheelDelta,
} from './tabSmoothScroll';
import {
  ALL_CUSTOMIZABLE_CSS_VARS,
  BASE_THEME_IDS,
  BASE_THEME_TOKEN_DEFAULTS,
  CUSTOM_COLOR_TOKEN_METADATA,
  buildCustomCssVars,
  contrastRatio,
  evaluatePaletteContrast,
  parseHexColor,
  parseRgbColor,
  sanitizeCustomUiColors,
} from './customColors';
import { PALETTES } from '../types';

const PROJECT_ROOT = process.cwd();

describe('Feature 1 — Smooth Note-Tab Scrolling', () => {
  it('normalizes mouse wheel lines, pages, and precision trackpad horizontal deltas', () => {
    expect(normalizeWheelDelta({ deltaX: 12, deltaY: 0, deltaMode: 0 }, 500)).toEqual({
      delta: 12,
      isPrecisionTrackpad: true,
    });
    expect(normalizeWheelDelta({ deltaX: 0, deltaY: 120, deltaMode: 0 }, 500)).toEqual({
      delta: 120,
      isPrecisionTrackpad: false,
    });
    expect(normalizeWheelDelta({ deltaX: 0, deltaY: 3, deltaMode: 1 }, 500)).toEqual({
      delta: 96,
      isPrecisionTrackpad: false,
    });
    expect(normalizeWheelDelta({ deltaX: 0, deltaY: -1, deltaMode: 2 }, 500)).toEqual({
      delta: -425,
      isPrecisionTrackpad: false,
    });
    expect(normalizeWheelDelta({ deltaX: 0, deltaY: 0, deltaMode: 0 }, 500)).toEqual({
      delta: 0,
      isPrecisionTrackpad: false,
    });
  });

  it('accumulates rapid scrolling smoothly in a single rAF loop and reverses direction mid-flight cleanly', () => {
    const queue: FrameRequestCallback[] = [];
    let nextId = 1;
    const origRaf = globalThis.requestAnimationFrame;
    const origCaf = globalThis.cancelAnimationFrame;

    globalThis.requestAnimationFrame = ((cb: FrameRequestCallback) => {
      queue.push(cb);
      return nextId++;
    }) as typeof requestAnimationFrame;
    globalThis.cancelAnimationFrame = vi.fn();

    try {
      const container = { scrollLeft: 0, scrollWidth: 2400, clientWidth: 600 };
      let frameTicks = 0;
      const animator = createTabScrollAnimator({
        getContainer: () => container,
        onFrame: () => {
          frameTicks += 1;
        },
        prefersReducedMotion: () => false,
      });

      // Rapidly trigger 3 wheel notches right (3 x 120 = 360 target)
      animator.scrollBy(120);
      animator.scrollBy(120);
      animator.scrollBy(120);

      expect(animator.isAnimating()).toBe(true);
      expect(animator.getTargetLeft()).toBe(360);
      // Must schedule ONLY one active rAF callback, never competing loops
      expect(queue.length).toBe(1);

      // Step one 16ms frame forward -> smooth partial progress (not abrupt teleport to 360)
      queue.shift()!(16);
      expect(container.scrollLeft).toBeGreaterThan(20);
      expect(container.scrollLeft).toBeLessThan(360);

      // Reverse direction immediately mid-flight (-200) -> updates target cleanly
      animator.scrollBy(-200);
      expect(animator.getTargetLeft()).toBe(160);
      expect(queue.length).toBe(1);

      // Advance frames until animation settles cleanly at 160
      let t = 32;
      while (queue.length > 0 && t < 2000) {
        queue.shift()!(t);
        t += 16;
      }
      expect(animator.isAnimating()).toBe(false);
      expect(container.scrollLeft).toBe(160);
      expect(frameTicks).toBeGreaterThan(3);
    } finally {
      globalThis.requestAnimationFrame = origRaf;
      globalThis.cancelAnimationFrame = origCaf;
    }
  });

  it('clamps bounds for few tabs, supports programmatic interruption, and honors prefers-reduced-motion', () => {
    const queue: FrameRequestCallback[] = [];
    let nextId = 1;
    const origRaf = globalThis.requestAnimationFrame;
    const origCaf = globalThis.cancelAnimationFrame;

    globalThis.requestAnimationFrame = ((cb: FrameRequestCallback) => {
      queue.push(cb);
      return nextId++;
    }) as typeof requestAnimationFrame;
    globalThis.cancelAnimationFrame = vi.fn();

    try {
      // Few tabs: scrollWidth === clientWidth -> stays 0
      const fewTabs = { scrollLeft: 0, scrollWidth: 420, clientWidth: 600 };
      const fewAnimator = createTabScrollAnimator({
        getContainer: () => fewTabs,
        prefersReducedMotion: () => false,
      });
      fewAnimator.scrollBy(200);
      expect(fewTabs.scrollLeft).toBe(0);
      expect(fewAnimator.isAnimating()).toBe(false);

      // Programmatic scrollTo interrupted by user wheel input or cancel()
      const manyTabs = { scrollLeft: 0, scrollWidth: 2000, clientWidth: 500 };
      let completedCount = 0;
      const manyAnimator = createTabScrollAnimator({
        getContainer: () => manyTabs,
        prefersReducedMotion: () => false,
      });
      manyAnimator.scrollTo(900, {
        onComplete: () => {
          completedCount += 1;
        },
      });
      queue.shift()!(16);
      expect(manyTabs.scrollLeft).toBeGreaterThan(0);

      // Wheel scroll mid-programmatic scroll clears programmatic completion and smoothly redirects
      manyAnimator.scrollBy(-80);
      expect(manyAnimator.getTargetLeft()).toBe(820);
      manyAnimator.cancel();
      expect(manyAnimator.isAnimating()).toBe(false);
      expect(completedCount).toBe(0);

      // Reduced motion snaps instantaneously
      const reducedAnimator = createTabScrollAnimator({
        getContainer: () => manyTabs,
        prefersReducedMotion: () => true,
      });
      let reducedDone = false;
      reducedAnimator.scrollTo(450, {
        onComplete: () => {
          reducedDone = true;
        },
      });
      expect(manyTabs.scrollLeft).toBe(450);
      expect(reducedDone).toBe(true);
    } finally {
      globalThis.requestAnimationFrame = origRaf;
      globalThis.cancelAnimationFrame = origCaf;
    }
  });

  it('TabBar.svelte uses single custom smooth scroll animator without CSS scroll-smooth conflict', () => {
    const src = fs.readFileSync(
      path.join(PROJECT_ROOT, 'src/lib/components/layout/TabBar.svelte'),
      'utf8',
    );
    expect(src).toMatch(/createTabScrollAnimator/);
    expect(src).toMatch(/normalizeWheelDelta/);
    expect(src).toMatch(/scrollAnimator\.scrollBy/);
    expect(src).toMatch(/scrollAnimator\.scrollTo/);
    expect(src).toMatch(/scrollAnimator\.cancel/);
    expect(src).toMatch(/!scrollAnimator\.isAnimating\(\)/);
    expect(src).toMatch(/userScrollRestoreTimer === null/);
    // Ensure CSS scroll-smooth class was removed from tablist so browser smooth CSS doesn't fight JS rAF
    expect(src).not.toMatch(/role="tablist"[\s\S]*scroll-smooth/);
  });
});

describe('Feature 2 — Custom UI Colors & Theme Integration', () => {
  const origDocument = globalThis.document;
  const origWindow = globalThis.window;

  let cssVarMap: Map<string, string>;
  let attrs: Map<string, string>;
  let storageMap: Map<string, string>;
  let saveSessionSpy: ReturnType<typeof vi.spyOn>;

  beforeEach(() => {
    cssVarMap = new Map();
    attrs = new Map();
    storageMap = new Map();

    globalThis.document = {
      documentElement: {
        setAttribute: (k: string, v: string) => attrs.set(k, v),
        removeAttribute: (k: string) => attrs.delete(k),
        style: {
          setProperty: (k: string, v: string) => cssVarMap.set(k, v),
          removeProperty: (k: string) => cssVarMap.delete(k),
        },
      },
    } as unknown as Document;

    globalThis.window = {
      localStorage: {
        getItem: (k: string) => storageMap.get(k) ?? null,
        setItem: (k: string, v: string) => storageMap.set(k, v),
        removeItem: (k: string) => storageMap.delete(k),
      },
    } as unknown as Window & typeof globalThis;

    saveSessionSpy = vi.spyOn(sessionService, 'saveSession').mockResolvedValue(undefined);
    appState.customUiColors = { activeOverrideTheme: null, perTheme: {} };
    appState.applyTheme('lavender');
  });

  afterEach(() => {
    saveSessionSpy.mockRestore();
    globalThis.document = origDocument;
    globalThis.window = origWindow;
  });

  it('preserves all 6 predefined themes intact and covers all 9 custom token categories', () => {
    expect(BASE_THEME_IDS).toEqual([
      'warm-paper',
      'midnight',
      'forest',
      'ocean',
      'lavender',
      'sunset',
    ]);
    expect(PALETTES.map((p) => p.id)).toEqual([...BASE_THEME_IDS]);
    expect(CUSTOM_COLOR_TOKEN_METADATA.map((m) => m.key)).toEqual([
      'accent',
      'bgPrimary',
      'bgSecondary',
      'surface',
      'textPrimary',
      'textSecondary',
      'border',
      'hover',
      'selected',
    ]);
    for (const id of BASE_THEME_IDS) {
      expect(BASE_THEME_TOKEN_DEFAULTS[id]).toBeDefined();
    }
  });

  it('validates HEX and RGB inputs strictly and never corrupts active state on invalid inputs', () => {
    expect(parseHexColor('#8b5cf6')).toBe('#8B5CF6');
    expect(parseHexColor('8B5CF6')).toBe('#8B5CF6');
    expect(parseHexColor('#abc')).toBe('#AABBCC');
    expect(parseHexColor('')).toBeNull();
    expect(parseHexColor('#12345')).toBeNull();
    expect(parseHexColor('#GGGGGG')).toBeNull();
    expect(parseHexColor('rgb(1,2,3)')).toBeNull();

    expect(parseRgbColor(139, 92, 246)).toBe('#8B5CF6');
    expect(parseRgbColor('0', '255', '16')).toBe('#00FF10');
    expect(parseRgbColor(-1, 0, 0)).toBeNull();
    expect(parseRgbColor(0, 256, 0)).toBeNull();
    expect(parseRgbColor(12.5, 0, 0)).toBeNull();
    expect(parseRgbColor('', 0, 0)).toBeNull();

    expect(appState.setSimpleCustomAccent('#8B5CF6')).toBe(true);
    expect(cssVarMap.get('--accent')).toBe('#8B5CF6');

    // Invalid inputs rejected without mutating applied palette
    expect(appState.setSimpleCustomAccent('not-a-hex')).toBe(false);
    expect(appState.setCustomColorToken('bgPrimary', '#1234')).toBe(false);
    expect(cssVarMap.get('--accent')).toBe('#8B5CF6');
    expect(appState.isCurrentThemeCustomized).toBe(true);
  });

  it('Simple Mode generates accessible complementary accent & contrast tokens on both light and dark themes', () => {
    for (const themeId of BASE_THEME_IDS) {
      const vars = buildCustomCssVars(themeId, {
        enabled: true,
        mode: 'simple',
        simpleAccent: '#FACC15', // very bright yellow — needs contrast adjustment on light surfaces!
        tokens: {},
      });
      expect(vars['--accent']).toBe('#FACC15');
      expect(vars['--accent-hover']).toMatch(/^#[0-9A-F]{6}$/);
      expect(vars['--accent-contrast']).toMatch(/^#(FFFFFF|090E13)$/);
      const surfaceBg = BASE_THEME_TOKEN_DEFAULTS[themeId].surface;
      expect(contrastRatio(vars['--accent-text'], surfaceBg)).toBeGreaterThanOrEqual(4.5);
      expect(contrastRatio(vars['--accent-contrast'], vars['--accent'])).toBeGreaterThanOrEqual(4.5);
    }
  });

  it('Advanced Mode overrides all 9 tokens live, evaluates low contrast, and supports individual + full reset', () => {
    appState.setTheme('midnight');
    expect(appState.setCustomColorToken('accent', '#EC4899')).toBe(true);
    expect(appState.setCustomColorToken('bgPrimary', '#141923')).toBe(true);
    expect(appState.setCustomColorToken('bgSecondary', '#1B2230')).toBe(true);
    expect(appState.setCustomColorToken('surface', '#232C3D')).toBe(true);
    expect(appState.setCustomColorToken('textPrimary', '#F8FAFC')).toBe(true);
    expect(appState.setCustomColorToken('textSecondary', '#94A3B8')).toBe(true);
    expect(appState.setCustomColorToken('border', '#334155')).toBe(true);
    expect(appState.setCustomColorToken('hover', '#2A3447')).toBe(true);
    expect(appState.setCustomColorToken('selected', '#3B2542')).toBe(true);

    expect(cssVarMap.get('--accent')).toBe('#EC4899');
    expect(cssVarMap.get('--bg-window')).toBe('#141923');
    expect(cssVarMap.get('--bg-sidebar')).toBe('#1B2230');
    expect(cssVarMap.get('--bg-modal')).toBe('#232C3D');
    expect(cssVarMap.get('--text-primary')).toBe('#F8FAFC');
    expect(cssVarMap.get('--text-secondary')).toBe('#94A3B8');
    expect(cssVarMap.get('--border')).toBe('#334155');
    expect(cssVarMap.get('--bg-card-hover')).toBe('#2A3447');
    expect(cssVarMap.get('--bg-sidebar-active')).toBe('#3B2542');

    // Individual color reset removes only that token's override
    appState.resetCustomColorToken('bgPrimary');
    expect(cssVarMap.has('--bg-window')).toBe(false);
    expect(cssVarMap.get('--bg-modal')).toBe('#232C3D');
    expect(appState.isCurrentThemeCustomized).toBe(true);

    // Low contrast warning & auto-fix helper
    appState.setCustomColorToken('bgPrimary', '#FFFFFF');
    appState.setCustomColorToken('textPrimary', '#E2E8F0');
    expect(appState.customPaletteContrast.warnings.length).toBeGreaterThan(0);
    appState.fixCustomPaletteContrast();
    expect(evaluatePaletteContrast(appState.effectiveColorTokens).textOnBgRatio).toBeGreaterThanOrEqual(4.5);

    // Full palette reset clears all inline CSS vars and saved per-theme overrides
    appState.resetCustomPaletteForCurrentTheme();
    for (const cssVar of ALL_CUSTOMIZABLE_CSS_VARS) {
      expect(cssVarMap.has(cssVar)).toBe(false);
    }
    expect(appState.isCurrentThemeCustomized).toBe(false);
    expect(appState.hasSavedCustomColorsForCurrentTheme).toBe(false);
  });

  it('maintains clear relationship between predefined themes and custom palettes + persists across restart', async () => {
    // 1. Customize Lavender in Simple Mode
    appState.setTheme('lavender');
    expect(appState.setSimpleCustomAccent('#EC4899')).toBe(true);
    expect(cssVarMap.get('--accent')).toBe('#EC4899');
    expect(attrs.get('data-theme')).toBe('lavender');
    expect(storageMap.get('notebox:custom-ui-vars')).toContain('#EC4899');

    // 2. Switching to Forest restores pure Forest defaults without erasing saved Lavender customization
    appState.setTheme('forest');
    expect(attrs.get('data-theme')).toBe('forest');
    expect(appState.isCurrentThemeCustomized).toBe(false);
    expect(cssVarMap.size).toBe(0);
    expect(storageMap.has('notebox:custom-ui-vars')).toBe(false);

    // 3. Selecting Lavender again restores Lavender's pure default palette, with saved custom colors available for 1-click re-apply
    appState.setTheme('lavender');
    expect(attrs.get('data-theme')).toBe('lavender');
    expect(appState.isCurrentThemeCustomized).toBe(false);
    expect(appState.hasSavedCustomColorsForCurrentTheme).toBe(true);
    expect(cssVarMap.size).toBe(0);

    // 4. Re-apply saved Lavender customization & restore defaults check
    appState.applySavedCustomColorsForCurrentTheme();
    expect(appState.isCurrentThemeCustomized).toBe(true);
    expect(cssVarMap.get('--accent')).toBe('#EC4899');

    // 5. Persist via persistSession -> sanitizeCustomUiColors -> verify restart fidelity
    await appState.persistSession();
    const persisted = saveSessionSpy.mock.calls.at(-1)?.[0];
    expect(persisted.theme).toBe('lavender');
    expect(persisted.custom_ui_colors?.activeOverrideTheme).toBe('lavender');
    expect(persisted.custom_ui_colors?.perTheme?.lavender?.simpleAccent).toBe('#EC4899');

    const restoredSettings = sanitizeCustomUiColors(persisted.custom_ui_colors);
    expect(restoredSettings).toEqual(persisted.custom_ui_colors);

    appState.restoreThemeDefaults();
    expect(appState.isCurrentThemeCustomized).toBe(false);
    expect(cssVarMap.size).toBe(0);
    expect(appState.hasSavedCustomColorsForCurrentTheme).toBe(true);
  });

  it('rejects malformed persisted custom_ui_colors safely during sanitizeCustomUiColors', () => {
    const clean = sanitizeCustomUiColors({
      activeOverrideTheme: 'unknown-theme',
      perTheme: {
        midnight: {
          enabled: true,
          mode: 'advanced',
          simpleAccent: 'bad',
          tokens: { accent: '#10B981', bgPrimary: 'javascript:alert(1)' },
        },
      },
    });
    expect(clean.activeOverrideTheme).toBeNull();
    expect(clean.perTheme.midnight?.tokens.accent).toBe('#10B981');
    expect(clean.perTheme.midnight?.tokens.bgPrimary).toBeUndefined();
  });

  it('does not alter the 6 existing theme definitions in src/app.css', () => {
    const css = fs.readFileSync(path.join(PROJECT_ROOT, 'src/app.css'), 'utf8');
    for (const id of BASE_THEME_IDS) {
      expect(css).toMatch(new RegExp(`:root\\[data-theme="${id}"\\]`));
    }
  });
});
