//! Pure-Rust, GPU-native UI components and visual effects library (`sofuu-ui`).
//!
//! Architectural principles:
//! 1. **Pure GPU execution:** All rendering, SDF rasterization, and visual effects
//!    run exclusively in native GPU shader pipelines (Metal MSL, Vulkan GLSL/SPIR-V, OpenGL ES 3).
//! 2. **Pure Rust implementation:** Layout, components, effects choreography, and instance
//!    generation are authored 100% in pure Rust.
//! 3. **Pick what you need:** Fine-grained Cargo feature flags allow including only
//!    the exact components or visual effects needed by your application.
//! 4. **Minimal JS/TS execution layer:** JS/TS bindings exist strictly as a thin
//!    scripting bridge, never implementing core UI or rendering logic.

pub mod components;
pub mod effects;

pub use effects::{
    DrawMark, FxEngine, FxKind, FxSpec, FxSpring, NodeFx, EFFECT_AURORA, EFFECT_BORDER_BEAM,
    EFFECT_CURSOR_GLOW, EFFECT_PULSE_RING, EFFECT_SHIMMER, EFFECT_TOUCH_RIPPLE, EFFECT_VOICE_ORB,
    PARTICLE_CIRCLE, PARTICLE_RIBBON, PARTICLE_SPARK,
};

/// Shading language source assets bundled directly into the binary.
pub mod shaders {
    pub const METAL_SRC: &str = include_str!("../shaders/msl/ui_shaders.metal");
    pub const GLSL_330_SRC: &str = include_str!("../shaders/glsl/ui_shaders_330.glsl");
    pub const GLSL_450_SRC: &str = include_str!("../shaders/glsl/ui_shaders_450.glsl");
    pub const GLSL_ES3_SRC: &str = include_str!("../shaders/glsl/ui_shaders_es3.glsl");
}
