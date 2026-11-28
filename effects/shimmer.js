/**
 * Shimmer sweep effect for cards, skeletons, and buttons.
 */
export function shimmer(opts = {}) {
  return {
    kind: 'shimmer',
    duration: opts.duration !== undefined ? opts.duration : 1.5,
    angle: opts.angle !== undefined ? opts.angle : 45,
    intensity: opts.intensity !== undefined ? opts.intensity : 0.6,
    color: opts.color || '#ffffff'
  };
}
