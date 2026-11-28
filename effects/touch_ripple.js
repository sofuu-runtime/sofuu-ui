/**
 * Touch Ripple effect — radial pointer click / touch dispersion wave.
 */
export function touchRipple(opts = {}) {
  return {
    kind: 'touch_ripple',
    duration: opts.duration !== undefined ? opts.duration : 0.45,
    color: opts.color || 'rgba(255, 255, 255, 0.35)',
    easing: 'ease-out'
  };
}
