/**
 * Aurora shader effect — multi-spectral undulating light field on the GPU.
 */
export function aurora(opts = {}) {
  return {
    kind: 'aurora',
    speed: opts.speed !== undefined ? opts.speed : 1.0,
    intensity: opts.intensity !== undefined ? opts.intensity : 0.8,
    colors: opts.colors || ['#3b82f6', '#8b5cf6', '#10b981'],
    frequency: opts.frequency || 2.5
  };
}
