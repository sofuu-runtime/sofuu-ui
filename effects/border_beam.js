/**
 * Border Beam effect — traveling accent beam following the container's perimeter.
 */
export function borderBeam(opts = {}) {
  return {
    kind: 'border_beam',
    duration: opts.duration !== undefined ? opts.duration : 4.0,
    size: opts.size !== undefined ? opts.size : 80,
    colorFrom: opts.colorFrom || '#3b82f6',
    colorTo: opts.colorTo || '#8b5cf6',
    borderWidth: opts.borderWidth || 2
  };
}
