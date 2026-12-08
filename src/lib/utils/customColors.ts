export type BaseThemeId =
  | 'warm-paper'
  | 'midnight'
  | 'forest'
  | 'ocean'
  | 'lavender'
  | 'sunset';

export type CustomColorMode = 'simple' | 'advanced';

export type CustomColorTokenKey =
  | 'accent'
  | 'bgPrimary'
  | 'bgSecondary'
  | 'surface'
  | 'textPrimary'
  | 'textSecondary'
  | 'border'
  | 'hover'
  | 'selected';

export interface CustomColorTokenMeta {
  key: CustomColorTokenKey;
  label: string;
  purpose: string;
}

export interface ThemeColorCustomization {
  enabled: boolean;
  mode: CustomColorMode;
  simpleAccent?: string;
  tokens: Partial<Record<CustomColorTokenKey, string>>;
}

export interface CustomUiColorsSettings {
  activeOverrideTheme: BaseThemeId | null;
  perTheme: Partial<Record<BaseThemeId, ThemeColorCustomization>>;
}

export interface RgbColor {
  r: number;
  g: number;
  b: number;
}

export interface PaletteContrastSummary {
  textOnBgRatio: number;
  textOnSurfaceRatio: number;
  secondaryOnBgRatio: number;
  accentOnSurfaceRatio: number;
  warnings: string[];
}

export const BASE_THEME_IDS: readonly BaseThemeId[] = [
  'warm-paper',
  'midnight',
  'forest',
  'ocean',
  'lavender',
  'sunset',
] as const;

export const CUSTOM_COLOR_TOKEN_METADATA: readonly CustomColorTokenMeta[] = [
  { key: 'accent', label: 'Accent', purpose: 'Primary interactive and highlight color' },
  { key: 'bgPrimary', label: 'Primary Background', purpose: 'Main application and editor background' },
  { key: 'bgSecondary', label: 'Secondary Background', purpose: 'Secondary panels and sidebars' },
  { key: 'surface', label: 'Surface', purpose: 'Cards, dialogs, inputs, and active tab' },
  { key: 'textPrimary', label: 'Primary Text', purpose: 'Main readable headings and body copy' },
  { key: 'textSecondary', label: 'Secondary Text', purpose: 'Supporting text, labels, and descriptions' },
  { key: 'border', label: 'Border', purpose: 'Dividers, inputs, and component boundaries' },
  { key: 'hover', label: 'Hover', purpose: 'Hover interaction state across lists and tabs' },
  { key: 'selected', label: 'Selected', purpose: 'Selected tabs, items, and active controls' },
] as const;

/**
 * Exact baseline hex values matching the 6 predefined themes in src/app.css.
 * Pre-mixed hex values are used for borders/hovers so <input type="color"> and
 * HEX/RGB controls always display valid #RRGGBB defaults.
 */
export const BASE_THEME_TOKEN_DEFAULTS: Record<BaseThemeId, Record<CustomColorTokenKey, string>> = {
  'warm-paper': {
    accent: '#C48137',
    bgPrimary: '#EDE5D8',
    bgSecondary: '#F3EDE2',
    surface: '#FFFFFF',
    textPrimary: '#2C221E',
    textSecondary: '#5C4C44',
    border: '#D6CEC2',
    hover: '#EADECB',
    selected: '#FAEED9',
  },
  midnight: {
    accent: '#38BDF8',
    bgPrimary: '#0D1218',
    bgSecondary: '#141B24',
    surface: '#1F2A38',
    textPrimary: '#F1F5F9',
    textSecondary: '#94A3B8',
    border: '#2B3541',
    hover: '#273647',
    selected: '#1D3652',
  },
  forest: {
    accent: '#10B981',
    bgPrimary: '#0B1510',
    bgSecondary: '#13221B',
    surface: '#1D3328',
    textPrimary: '#ECFDF5',
    textSecondary: '#A7F3D0',
    border: '#273830',
    hover: '#254233',
    selected: '#1E4D36',
  },
  ocean: {
    accent: '#0284C7',
    bgPrimary: '#DCE7F2',
    bgSecondary: '#E2ECF5',
    surface: '#FFFFFF',
    textPrimary: '#0C2338',
    textSecondary: '#335372',
    border: '#C6D4E1',
    hover: '#D5E4EF',
    selected: '#CBE1F2',
  },
  lavender: {
    accent: '#8A4EF5',
    bgPrimary: '#FAF5FB',
    bgSecondary: '#F5EFFD',
    surface: '#FFFFFF',
    textPrimary: '#1E1233',
    textSecondary: '#5A4B70',
    border: '#DDD3EE',
    hover: '#EEE6FB',
    selected: '#E4D1FA',
  },
  sunset: {
    accent: '#F97316',
    bgPrimary: '#1A1215',
    bgSecondary: '#271C21',
    surface: '#3A2730',
    textPrimary: '#FDF2F4',
    textSecondary: '#D6A8B4',
    border: '#382B30',
    hover: '#48313C',
    selected: '#4D2737',
  },
};

export const ACCENT_PRESET_COLORS: readonly string[] = [
  '#8B5CF6',
  '#38BDF8',
  '#10B981',
  '#F97316',
  '#C48137',
  '#EC4899',
  '#EF4444',
  '#14B8A6',
] as const;

export const SURFACE_PRESET_COLORS: {
  light: readonly string[];
  dark: readonly string[];
} = {
  light: ['#FAF5FB', '#F5EFFD', '#EDE5D8', '#FFFFFF', '#DCE7F2', '#EEF2FF'],
  dark: ['#0D1218', '#121820', '#1A1215', '#101C16', '#18181B', '#1F2937'],
};

export const ALL_CUSTOMIZABLE_CSS_VARS: readonly string[] = [
  '--bg-titlebar',
  '--bg-window',
  '--bg-canvas',
  '--bg-sidebar',
  '--bg-sidebar-hover',
  '--bg-sidebar-active',
  '--bg-notelist',
  '--bg-notelist-card',
  '--bg-card',
  '--bg-card-hover',
  '--bg-card-active',
  '--bg-notelist-hover',
  '--bg-notelist-active',
  '--border-card-active',
  '--bg-editor',
  '--bg-toolbar',
  '--bg-tabbar',
  '--bg-tab-active',
  '--border-tab-active',
  '--bg-tab-hover',
  '--bg-statusbar',
  '--bg-modal',
  '--bg-input',
  '--text-primary',
  '--text-secondary',
  '--text-tertiary',
  '--text-muted',
  '--accent',
  '--accent-hover',
  '--accent-light',
  '--accent-text',
  '--accent-contrast',
  '--border',
  '--border-subtle',
  '--border-focus',
  '--callout-bg',
  '--callout-border',
  '--scrollbar-thumb',
  '--scrollbar-thumb-hover',
] as const;

export function isBaseThemeId(value: unknown): value is BaseThemeId {
  return typeof value === 'string' && (BASE_THEME_IDS as readonly string[]).includes(value);
}

export function normalizeBaseThemeId(theme: string | null | undefined): BaseThemeId {
  if (theme === 'dark') return 'midnight';
  if (theme === 'light' || theme === 'system') return 'lavender';
  if (isBaseThemeId(theme)) return theme;
  return 'lavender';
}

export function isDarkBaseTheme(theme: BaseThemeId): boolean {
  return theme === 'midnight' || theme === 'forest' || theme === 'sunset';
}

/**
 * Parse a user-entered HEX string (#RGB or #RRGGBB, with or without '#').
 * Returns canonical uppercase '#RRGGBB' or null when invalid.
 */
export function parseHexColor(input: string): string | null {
  if (typeof input !== 'string') return null;
  let cleaned = input.trim();
  if (cleaned.startsWith('#')) {
    cleaned = cleaned.slice(1);
  }
  if (/^[0-9a-fA-F]{3}$/.test(cleaned)) {
    const [r, g, b] = cleaned;
    return `#${r}${r}${g}${g}${b}${b}`.toUpperCase();
  }
  if (/^[0-9a-fA-F]{6}$/.test(cleaned)) {
    return `#${cleaned.toUpperCase()}`;
  }
  return null;
}

export function hexToRgb(hex: string): RgbColor | null {
  const norm = parseHexColor(hex);
  if (!norm) return null;
  return {
    r: parseInt(norm.slice(1, 3), 16),
    g: parseInt(norm.slice(3, 5), 16),
    b: parseInt(norm.slice(5, 7), 16),
  };
}

export function rgbToHex(r: number, g: number, b: number): string | null {
  return parseRgbColor(r, g, b);
}

export function parseRgbColor(r: unknown, g: unknown, b: unknown): string | null {
  const nums = [r, g, b].map((v) =>
    typeof v === 'number' ? v : typeof v === 'string' && v.trim() !== '' ? Number(v) : NaN,
  );
  if (nums.some((n) => !Number.isInteger(n) || n < 0 || n > 255)) {
    return null;
  }
  const toHex = (n: number) => n.toString(16).padStart(2, '0').toUpperCase();
  return `#${toHex(nums[0])}${toHex(nums[1])}${toHex(nums[2])}`;
}

export function mixHex(hexA: string, hexB: string, weightB: number): string {
  const a = hexToRgb(hexA) ?? { r: 0, g: 0, b: 0 };
  const b = hexToRgb(hexB) ?? { r: 255, g: 255, b: 255 };
  const t = Math.max(0, Math.min(1, weightB));
  const r = Math.round(a.r + (b.r - a.r) * t);
  const g = Math.round(a.g + (b.g - a.g) * t);
  const bl = Math.round(a.b + (b.b - a.b) * t);
  return parseRgbColor(r, g, bl) ?? '#000000';
}

export function hexToRgba(hex: string, alpha: number): string {
  const rgb = hexToRgb(hex) ?? { r: 0, g: 0, b: 0 };
  const a = Math.max(0, Math.min(1, alpha));
  return `rgba(${rgb.r}, ${rgb.g}, ${rgb.b}, ${Number(a.toFixed(3))})`;
}

export function relativeLuminance(hex: string): number {
  const rgb = hexToRgb(hex) ?? { r: 0, g: 0, b: 0 };
  const linear = [rgb.r, rgb.g, rgb.b].map((channel) => {
    const s = channel / 255;
    return s <= 0.03928 ? s / 12.92 : Math.pow((s + 0.055) / 1.055, 2.4);
  });
  return 0.2126 * linear[0] + 0.7152 * linear[1] + 0.0722 * linear[2];
}

export function contrastRatio(fgHex: string, bgHex: string): number {
  const l1 = relativeLuminance(fgHex);
  const l2 = relativeLuminance(bgHex);
  const lighter = Math.max(l1, l2);
  const darker = Math.min(l1, l2);
  return (lighter + 0.05) / (darker + 0.05);
}

export function pickAccessibleContrast(bgHex: string): '#FFFFFF' | '#090E13' {
  const whiteRatio = contrastRatio('#FFFFFF', bgHex);
  const darkRatio = contrastRatio('#090E13', bgHex);
  return whiteRatio >= darkRatio ? '#FFFFFF' : '#090E13';
}

export function ensureAccessibleFgForBg(
  preferredHex: string,
  bgHex: string,
  minRatio = 4.5,
): string {
  if (contrastRatio(preferredHex, bgHex) >= minRatio) {
    return preferredHex;
  }
  const bgLum = relativeLuminance(bgHex);
  const targetAnchor = bgLum > 0.35 ? '#090E13' : '#FFFFFF';
  for (let step = 1; step <= 16; step++) {
    const candidate = mixHex(preferredHex, targetAnchor, step / 16);
    if (contrastRatio(candidate, bgHex) >= minRatio) {
      return candidate;
    }
  }
  return pickAccessibleContrast(bgHex);
}

export function createEmptyCustomUiColors(): CustomUiColorsSettings {
  return { activeOverrideTheme: null, perTheme: {} };
}

export function sanitizeThemeCustomization(raw: unknown): ThemeColorCustomization | null {
  if (!raw || typeof raw !== 'object') return null;
  const obj = raw as Record<string, unknown>;
  const mode: CustomColorMode = obj.mode === 'simple' ? 'simple' : 'advanced';
  const enabled = Boolean(obj.enabled);

  const simpleAccent =
    typeof obj.simpleAccent === 'string' ? parseHexColor(obj.simpleAccent) ?? undefined : undefined;

  const tokens: Partial<Record<CustomColorTokenKey, string>> = {};
  if (obj.tokens && typeof obj.tokens === 'object') {
    const rawTokens = obj.tokens as Record<string, unknown>;
    for (const meta of CUSTOM_COLOR_TOKEN_METADATA) {
      const val = rawTokens[meta.key];
      if (typeof val === 'string') {
        const parsed = parseHexColor(val);
        if (parsed) {
          tokens[meta.key] = parsed;
        }
      }
    }
  }

  const hasContent = Boolean(simpleAccent) || Object.keys(tokens).length > 0;
  if (!hasContent && !enabled) {
    return null;
  }

  return {
    enabled: enabled && hasContent,
    mode,
    ...(simpleAccent ? { simpleAccent } : {}),
    tokens,
  };
}

export function sanitizeCustomUiColors(raw: unknown): CustomUiColorsSettings {
  if (!raw || typeof raw !== 'object') {
    return createEmptyCustomUiColors();
  }
  const obj = raw as Record<string, unknown>;
  const perTheme: Partial<Record<BaseThemeId, ThemeColorCustomization>> = {};

  if (obj.perTheme && typeof obj.perTheme === 'object') {
    const rawPerTheme = obj.perTheme as Record<string, unknown>;
    for (const themeId of BASE_THEME_IDS) {
      const sanitized = sanitizeThemeCustomization(rawPerTheme[themeId]);
      if (sanitized) {
        perTheme[themeId] = sanitized;
      }
    }
  }

  const candidateActive = isBaseThemeId(obj.activeOverrideTheme) ? obj.activeOverrideTheme : null;
  const activeOverrideTheme =
    candidateActive && perTheme[candidateActive]?.enabled ? candidateActive : null;

  return {
    activeOverrideTheme,
    perTheme,
  };
}

export function resolveEffectiveTokens(
  baseTheme: BaseThemeId,
  custom: ThemeColorCustomization | null | undefined,
): Record<CustomColorTokenKey, string> {
  const base = { ...BASE_THEME_TOKEN_DEFAULTS[baseTheme] };
  if (!custom || !custom.enabled) {
    return base;
  }

  if (custom.mode === 'simple') {
    const accent = parseHexColor(custom.simpleAccent ?? '') ?? base.accent;
    const bgDark = relativeLuminance(base.bgPrimary) < 0.35;
    return {
      ...base,
      accent,
      hover: mixHex(base.bgSecondary, accent, bgDark ? 0.16 : 0.1),
      selected: mixHex(base.surface, accent, bgDark ? 0.24 : 0.16),
      border: mixHex(base.border, accent, 0.14),
    };
  }

  for (const meta of CUSTOM_COLOR_TOKEN_METADATA) {
    const override = custom.tokens[meta.key];
    if (override) {
      const parsed = parseHexColor(override);
      if (parsed) {
        base[meta.key] = parsed;
      }
    }
  }
  return base;
}

/**
 * Compute all CSS custom properties needed to apply the active custom palette cleanly
 * without modifying or duplicating base theme definitions.
 */
export function buildCustomCssVars(
  baseTheme: BaseThemeId,
  custom: ThemeColorCustomization | null | undefined,
): Record<string, string> {
  if (!custom || !custom.enabled) {
    return {};
  }

  const baseDefaults = BASE_THEME_TOKEN_DEFAULTS[baseTheme];
  const effective = resolveEffectiveTokens(baseTheme, custom);
  const surfaceIsDark = relativeLuminance(effective.surface) < 0.35;
  const bgIsDark = relativeLuminance(effective.bgPrimary) < 0.35;
  const vars: Record<string, string> = {};

  const applyAccent = (accentHex: string) => {
    const anchor = surfaceIsDark ? '#000000' : '#090E13';
    vars['--accent'] = accentHex;
    vars['--accent-hover'] = mixHex(accentHex, anchor, surfaceIsDark ? 0.16 : 0.14);
    vars['--accent-light'] = hexToRgba(accentHex, surfaceIsDark ? 0.18 : 0.15);
    vars['--accent-text'] = ensureAccessibleFgForBg(accentHex, effective.surface, 4.5);
    vars['--accent-contrast'] = pickAccessibleContrast(accentHex);
    vars['--border-focus'] = accentHex;
    vars['--border-card-active'] = accentHex;
  };

  if (custom.mode === 'simple') {
    const accentHex = parseHexColor(custom.simpleAccent ?? '') ?? baseDefaults.accent;
    applyAccent(accentHex);
    vars['--bg-sidebar-active'] = hexToRgba(accentHex, bgIsDark ? 0.18 : 0.14);
    vars['--bg-card-active'] = mixHex(effective.surface, accentHex, bgIsDark ? 0.24 : 0.14);
    vars['--bg-notelist-active'] = vars['--bg-card-active'];
    vars['--bg-sidebar-hover'] = mixHex(effective.bgSecondary, accentHex, bgIsDark ? 0.12 : 0.08);
    vars['--bg-card-hover'] = mixHex(effective.surface, accentHex, bgIsDark ? 0.14 : 0.08);
    vars['--bg-notelist-hover'] = vars['--bg-card-hover'];
    vars['--bg-tab-hover'] = mixHex(effective.bgPrimary, accentHex, bgIsDark ? 0.14 : 0.09);
    vars['--callout-bg'] = mixHex(effective.surface, accentHex, 0.09);
    vars['--callout-border'] = mixHex(effective.border, accentHex, 0.28);
    return vars;
  }

  const t = custom.tokens;

  if (t.bgPrimary || t.surface) {
    // Re-derive accent contrast/text whenever bg/surface changes even if accent is default
    applyAccent(effective.accent);
  } else if (t.accent) {
    applyAccent(effective.accent);
  }

  if (t.bgPrimary) {
    const bg = effective.bgPrimary;
    const editorBg = t.surface ? mixHex(bg, effective.surface, 0.35) : bg;
    vars['--bg-window'] = bg;
    vars['--bg-titlebar'] = bg;
    vars['--bg-canvas'] = mixHex(bg, bgIsDark ? '#000000' : '#D8D8E0', bgIsDark ? 0.22 : 0.08);
    vars['--bg-tabbar'] = bg;
    vars['--bg-statusbar'] = t.bgSecondary ? effective.bgSecondary : bg;
    vars['--bg-editor'] = editorBg;
    vars['--bg-toolbar'] = editorBg;
  }

  if (t.bgSecondary) {
    const sec = effective.bgSecondary;
    vars['--bg-sidebar'] = sec;
    vars['--bg-notelist'] = sec;
    if (!t.bgPrimary) {
      vars['--bg-statusbar'] = sec;
    }
    vars['--scrollbar-thumb'] = mixHex(sec, bgIsDark ? '#FFFFFF' : '#000000', 0.14);
    vars['--scrollbar-thumb-hover'] = mixHex(sec, bgIsDark ? '#FFFFFF' : '#000000', 0.24);
  }

  if (t.surface) {
    const surf = effective.surface;
    vars['--bg-card'] = surf;
    vars['--bg-notelist-card'] = surf;
    vars['--bg-modal'] = surf;
    vars['--bg-input'] = surf;
    vars['--bg-tab-active'] = surf;
    vars['--callout-bg'] = mixHex(surf, effective.accent, 0.08);
    if (!t.bgPrimary) {
      const editorSurf = mixHex(effective.bgPrimary, surf, 0.55);
      vars['--bg-editor'] = editorSurf;
      vars['--bg-toolbar'] = editorSurf;
    }
  }

  if (t.textPrimary) {
    vars['--text-primary'] = effective.textPrimary;
  }

  if (t.textSecondary) {
    const secText = effective.textSecondary;
    vars['--text-secondary'] = secText;
    vars['--text-tertiary'] = mixHex(secText, effective.bgPrimary, 0.14);
    vars['--text-muted'] = mixHex(secText, effective.bgPrimary, 0.22);
  }

  if (t.border) {
    const bdr = effective.border;
    vars['--border'] = bdr;
    vars['--border-subtle'] = mixHex(bdr, effective.bgPrimary, 0.35);
    vars['--border-tab-active'] = bdr;
    vars['--callout-border'] = bdr;
  }

  if (t.hover) {
    const hov = effective.hover;
    vars['--bg-sidebar-hover'] = hov;
    vars['--bg-card-hover'] = hov;
    vars['--bg-notelist-hover'] = hov;
    vars['--bg-tab-hover'] = hov;
  }

  if (t.selected) {
    const sel = effective.selected;
    vars['--bg-sidebar-active'] = sel;
    vars['--bg-card-active'] = sel;
    vars['--bg-notelist-active'] = sel;
  }

  return vars;
}

export function evaluatePaletteContrast(
  tokens: Record<CustomColorTokenKey, string>,
): PaletteContrastSummary {
  const textOnBgRatio = Number(contrastRatio(tokens.textPrimary, tokens.bgPrimary).toFixed(2));
  const textOnSurfaceRatio = Number(contrastRatio(tokens.textPrimary, tokens.surface).toFixed(2));
  const secondaryOnBgRatio = Number(
    contrastRatio(tokens.textSecondary, tokens.bgPrimary).toFixed(2),
  );
  const accentOnSurfaceRatio = Number(
    contrastRatio(ensureAccessibleFgForBg(tokens.accent, tokens.surface, 4.5), tokens.surface).toFixed(
      2,
    ),
  );

  const warnings: string[] = [];
  if (textOnBgRatio < 4.5) {
    warnings.push(`Primary text on background contrast is ${textOnBgRatio}:1 (recommended >= 4.5:1).`);
  }
  if (textOnSurfaceRatio < 4.5) {
    warnings.push(`Primary text on surface contrast is ${textOnSurfaceRatio}:1 (recommended >= 4.5:1).`);
  }
  if (secondaryOnBgRatio < 3.0) {
    warnings.push(
      `Secondary text on background contrast is ${secondaryOnBgRatio}:1 (recommended >= 3.0:1).`,
    );
  }

  return {
    textOnBgRatio,
    textOnSurfaceRatio,
    secondaryOnBgRatio,
    accentOnSurfaceRatio,
    warnings,
  };
}
