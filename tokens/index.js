/**
 * Core design tokens: colors, dark/light theme detection, spacing, radii.
 */

export const TONES = {
  neutral: 0x64748b,
  info: 0x3b82f6,
  ok: 0x22c55e,
  warn: 0xf59e0b,
  danger: 0xef4444,
  accent: 0x3b82f6,
  violet: 0x8b5cf6,
};

export const DEEP = {
  neutral: 0x334155,
  info: 0x1d4ed8,
  ok: 0x15803d,
  warn: 0xb45309,
  danger: 0xb91c1c,
  accent: 0x1d4ed8,
  violet: 0x6d28d9,
};

export const BRIGHT = {
  neutral: 0xcbd5e1,
  info: 0x93c5fd,
  ok: 0x86efac,
  warn: 0xfcd34d,
  danger: 0xfca5a5,
  accent: 0x93c5fd,
  violet: 0xc4b5fd,
};

export const RADIUS = {
  none: 0,
  sm: 4,
  md: 8,
  lg: 12,
  xl: 16,
  full: 9999,
};

export const TOUCH_TARGET = 48; // Android 48dp / iOS 44pt accessible touch target

export function color(rgb, alpha = 255) {
  return (((rgb & 0xff) << 16) | (rgb & 0xff00) | ((rgb >> 16) & 0xff) |
    ((alpha & 0xff) << 24)) >>> 0;
}

export function tone(name, alpha = 255) {
  return color(TONES[name] || TONES.neutral, alpha);
}

export function isDark() {
  if (typeof sofuu !== 'undefined' && sofuu.ui && typeof sofuu.ui.theme === 'function') {
    return sofuu.ui.theme() === 'dark';
  }
  return false;
}

export function ink(name) {
  const k = TONES[name] ? name : 'neutral';
  return color(isDark() ? BRIGHT[k] : DEEP[k], 255);
}

export function deep(name) {
  const k = TONES[name] ? name : 'neutral';
  return color(DEEP[k], 255);
}

export function onFill() {
  return color(0x0b1220, 255);
}
