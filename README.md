# sofuu-ui

Pure Rust, GPU-native UI components and visual effects library for the **Sofuu** runtime ecosystem.

Repository: [https://github.com/sofuu-runtime/sofuu-ui](https://github.com/sofuu-runtime/sofuu-ui)

---

## 🏛 Core Architectural Rules

1. **Pure GPU Rendering with Necessary CPU Compute Only:**
   - **GPU Backends:** All pixels, SDF shapes, glyphs, anti-aliasing, and visual effects execute entirely in native GPU hardware backends (**Metal**, **Vulkan**, **OpenGL ES 3.0**, **Direct3D/Win32**, **Wayland**, **Android EGL**).
   - **Shading Languages:** Written in native **MSL (Metal Shading Language)**, **GLSL / SPIR-V**, and **HLSL**.
   - **CPU Responsibility:** Limited strictly to necessary non-pixel compute: Scene IR compilation, flexbox layout solving, spring physics, and packing flat `#[repr(C)]` `DrawList` instance buffers.

2. **100% Pure Rust:**
   - Every single component, effect choreographer, layout calculator, and emulator pipeline is authored **exclusively in pure Rust**.
   - Zero framework overhead, zero virtual DOM, zero WebView.

3. **Install & Pick Only What You Need (Feature Flags):**
   - Fine-grained Cargo feature flags allow picking only the specific components and effects needed:
     ```toml
     [dependencies]
     sofuu-ui = { version = "0.1", default-features = false, features = ["component-controls", "component-table", "effect-aurora"] }
     ```

4. **Minimal JS / TS Execution Layer:**
   - JavaScript and TypeScript exist **strictly as an execution/scripting surface** (`bindings/js/`) for user agent scripts.
   - Core layout, components, and rendering logic are **never** implemented in JavaScript.

---

## 🎨 Available Rust Components (`src/components/`)

- `controls` — Buttons, checkboxes, radios, sliders, toggles, text inputs
- `plot` — GPU-accelerated financial candle & series line charts
- `table` — Virtualized tabular views with column sorting
- `stat` — Metric statistics with change indicators and sparklines
- `feed` — Infinite event and message streams
- `graph` — Directed node and edge relationship diagrams
- `code` — Syntax highlighted code view
- `list` — Virtualized vertical/horizontal lists
- `media` — Native images, icons, and sprite atlas renderers
- `nav` — AppBars, sidebars, tabs, and bottom navigation

---

## ✨ Available GPU Shader Effects (`src/effects/`)

- `aurora` — Multi-spectral organic shimmering light field
- `shimmer` — Metallic highlight sweep
- `border_beam` — Travelling laser accent tracing perimeter
- `touch_ripple` — Physically modeled radial touch/click wave
- `cursor_glow` — Proximity-based radial pointer glow
- `pulse_ring` — Sonar beacon pulse for notifications
- `voice_orb` — Sound-reactive pulsating orb
- `particles` — GPU particle sparks and ribbons

---

## 📄 License

MIT © haruhito2666
