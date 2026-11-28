import { tone, color, ink, RADIUS, TOUCH_TARGET } from '../tokens/index.js';

/**
 * Checkbox input control with label and state toggle.
 */
export function Checkbox(id, label, opts = {}) {
  const u = (typeof sofuu !== 'undefined') ? sofuu.ui : null;
  if (!u) throw new Error('sofuu-ui requires the sofuu runtime environment');

  const checked = !!opts.checked;
  const t = opts.tone || 'accent';

  const box = u.box(`${id}-box`, {
    width: 20,
    height: 20,
    radius: RADIUS.sm,
    bg: checked ? tone(t, 255) : 0,
    borderWidth: checked ? 0 : 2,
    borderColor: tone(t, 200),
    align: 'center',
    justify: 'center',
    children: checked ? [u.icon(`${id}-chk`, 'check', { size: 14, color: color(0xffffff) })] : []
  });

  return u.box(id, {
    direction: 'row',
    align: 'center',
    minHeight: TOUCH_TARGET,
    gap: 10,
    children: [box, u.text(`${id}-lbl`, label, { size: 14, color: ink('neutral') })],
    onClick: opts.onChange ? () => opts.onChange(!checked) : opts.onClick
  });
}

/**
 * Continuous numeric slider.
 */
export function Slider(id, opts = {}) {
  const u = (typeof sofuu !== 'undefined') ? sofuu.ui : null;
  if (!u) throw new Error('sofuu-ui requires the sofuu runtime environment');

  const val = opts.value !== undefined ? opts.value : 0;
  const min = opts.min !== undefined ? opts.min : 0;
  const max = opts.max !== undefined ? opts.max : 100;
  const t = opts.tone || 'accent';

  const pct = Math.max(0, Math.min(1, (val - min) / (max - min || 1)));

  const track = u.box(`${id}-track`, {
    height: 4,
    radius: RADIUS.full,
    bg: tone('neutral', 40),
    width: '100%',
    children: [
      u.box(`${id}-fill`, {
        height: 4,
        radius: RADIUS.full,
        bg: tone(t, 255),
        width: `${(pct * 100).toFixed(1)}%`
      })
    ]
  });

  return u.box(id, {
    direction: 'column',
    justify: 'center',
    height: TOUCH_TARGET,
    width: opts.width || '100%',
    children: [track]
  });
}
