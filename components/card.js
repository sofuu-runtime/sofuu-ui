import { tone, color, RADIUS, isDark } from '../tokens/index.js';

/**
 * Card surface container with elevation, optional border, padding, and effect support.
 */
export function Card(id, body, opts = {}) {
  const u = (typeof sofuu !== 'undefined') ? sofuu.ui : null;
  if (!u) throw new Error('sofuu-ui requires the sofuu runtime environment');

  const bg = opts.bg !== undefined
    ? opts.bg
    : (isDark() ? color(0x18181b) : color(0xffffff));

  const border = opts.border !== undefined
    ? opts.border
    : (opts.outlined ? tone('neutral', 60) : 0);

  const rad = opts.radius !== undefined ? opts.radius : RADIUS.lg;
  const pad = opts.padding !== undefined ? opts.padding : 16;
  const children = Array.isArray(body) ? body : [body];

  return u.box(id, {
    bg: bg,
    borderColor: border,
    borderWidth: opts.outlined ? 1 : 0,
    radius: rad,
    padding: pad,
    direction: opts.direction || 'column',
    align: opts.align || 'stretch',
    gap: opts.gap !== undefined ? opts.gap : 12,
    children: children,
    effect: opts.effect || null,
    width: opts.width || 'auto',
    height: opts.height || 'auto'
  });
}
