import { tone, color, RADIUS } from '../tokens/index.js';
import { Card } from './card.js';
import { Button } from './button.js';

/**
 * Modal Dialog dialog overlay with backdrop and action buttons.
 */
export function Dialog(id, opts = {}) {
  const u = (typeof sofuu !== 'undefined') ? sofuu.ui : null;
  if (!u) throw new Error('sofuu-ui requires the sofuu runtime environment');

  const content = [];
  if (opts.title) {
    content.push(u.text(`${id}-title`, opts.title, { size: 18, weight: 'bold' }));
  }
  if (opts.description) {
    content.push(u.text(`${id}-desc`, opts.description, { size: 14, color: tone('neutral', 180) }));
  }
  if (opts.body) {
    content.push(opts.body);
  }

  const actions = [];
  if (opts.cancelText) {
    actions.push(Button(`${id}-cancel`, opts.cancelText, { variant: 'ghost', onClick: opts.onCancel }));
  }
  if (opts.confirmText) {
    actions.push(Button(`${id}-confirm`, opts.confirmText, { variant: 'solid', tone: opts.tone || 'accent', onClick: opts.onConfirm }));
  }

  if (actions.length > 0) {
    content.push(u.row(`${id}-actions`, actions, { align: 'center', gap: 8, justify: 'end' }));
  }

  const card = Card(`${id}-card`, content, {
    width: opts.width || 380,
    radius: RADIUS.xl,
    padding: 24,
    outlined: true
  });

  return u.box(id, {
    bg: color(0x000000, 160),
    align: 'center',
    justify: 'center',
    width: '100%',
    height: '100%',
    children: [card]
  });
}
