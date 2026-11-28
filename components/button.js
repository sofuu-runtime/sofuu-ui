import { tone, color, ink, RADIUS, TOUCH_TARGET } from '../tokens/index.js';

/**
 * Interactive GPU Button with solid, outline, and ghost variants.
 */
export function Button(id, label, opts = {}) {
  const u = (typeof sofuu !== 'undefined') ? sofuu.ui : null;
  if (!u) throw new Error('sofuu-ui requires the sofuu runtime environment');

  const variant = opts.variant || 'solid';
  const t = opts.tone || 'accent';

  let bg = 0;
  let fg = color(0xffffff);
  let borderWidth = 0;
  let borderColor = 0;

  if (variant === 'solid') {
    bg = tone(t, 255);
    fg = color(0xffffff);
  } else if (variant === 'outline') {
    bg = 0;
    borderWidth = 1;
    borderColor = tone(t, 200);
    fg = ink(t);
  } else if (variant === 'ghost') {
    bg = 0;
    fg = ink(t);
  }

  const items = [];
  if (opts.icon) {
    items.push(u.icon(`${id}-icon`, opts.icon, { size: 18, color: fg }));
  }
  if (label) {
    items.push(u.text(`${id}-label`, label, { size: 14, weight: 'semibold', color: fg }));
  }

  return u.box(id, {
    bg: bg,
    borderColor: borderColor,
    borderWidth: borderWidth,
    radius: opts.radius !== undefined ? opts.radius : RADIUS.md,
    padding: { top: 10, bottom: 10, left: 16, right: 16 },
    minHeight: TOUCH_TARGET,
    direction: 'row',
    align: 'center',
    gap: 8,
    children: items,
    onClick: opts.onClick,
    effect: opts.effect || null
  });
}
