# sofuu-ui

Pure Rust, GPU-native UI components and visual effects library for the **Sofuu** runtime ecosystem.

Repository: [https://github.com/sofuu-runtime/sofuu-ui](https://github.com/sofuu-runtime/sofuu-ui)

---

## 🏛 Core Architectural Rules

1. **Pure GPU Rendering with Necessary CPU Compute Only:**
   - **GPU Backends:** All pixels, SDF shapes, glyphs, anti-aliasing, and visual effects execute entirely in native GPU hardware backends (**Metal**, **Vulkan**, **OpenGL ES 3.0**, **Direct3D/Win32**, **Wayland**, **Android EGL**).
   - **Shading Languages:** Written in native **MSL (Metal Shading Language)**, **GLSL / SPIR-V**, and **HLSL**.
   - **CPU Responsibility:** Limited strictly to necessary non-pixel compute: Scene IR compilation, flexbox layout solving, spring physics, hit-testing, accessibility/audit, and packing flat `#[repr(C)]` `DrawList` instance buffers.

2. **100% Pure Rust:**
   - Every component, kit widget, effect choreographer, layout calculator, and emulator pipeline is authored **exclusively in pure Rust**.
   - Zero framework overhead, zero virtual DOM, zero WebView.

3. **Minimal JS / TS Execution Layer:**
   - JavaScript and TypeScript exist **strictly as an execution/scripting surface** (`bindings/js/`) for user agent scripts.
   - `bindings/js/ui_kit.js` is a thin wrapper over the Rust `__sofuu_ui_kit_build` entry point: it forwards props, adopts the returned Scene IR node, and wires callbacks. It contains no layout, token, or composition logic.
   - Core layout, components, and rendering logic are **never** implemented in JavaScript.

4. **Rust-Owned Widget State:**
   - `Checkbox`, `Radio`, `Disclosure`, and `Select` keep their state in the scene IR (`NodeKind`), and the Rust compiler/hit-tester toggles it and emits typed `UIEvent`s. No JS closure owns component state.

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

## 🧩 Composable App Kit (`src/kit/`)

Tier-2 widgets built entirely in Rust from the primitives above:

- `Card`, `ListTile`, `Badge`, `Chip`, `Avatar`
- `Dialog`, `Toast`, `Sheet`, `Accordion`
- `BottomNav`, `Sidebar`, `AppBar`, `AdaptiveShell`
- `Checkbox`, `Radio`, `Select`, `Slider`, `RangeSlider`, `Progress`, `Spinner`
- `Skeleton` (shimmer effect attached in Rust)

Optional Wave R2 AI/desktop widgets (`src/kit/r2.rs`, enabled via `--features kit-r2-ai-desktop`) add **119** components (`72` R1 + `119` R2 = `191` registered components; default `kit-r1` remains `72`).

Each builder validates its props (`E_KIT_PROPS`), clamps non-finite numbers, and returns the child ids that need a JS callback (`handles`).

---

## ✨ Available GPU Shader Effects (`src/fx.rs` + `shaders/`)

- `aurora` — Multi-spectral organic shimmering light field
- `shimmer` — Metallic highlight sweep
- `border_beam` — Travelling laser accent tracing perimeter
- `touch_ripple` — Physically modeled radial touch/click wave
- `cursor_glow` — Proximity-based radial pointer glow
- `pulse_ring` — Sonar beacon pulse for notifications
- `voice_orb` — Sound-reactive pulsating orb
- `particles` — GPU particle sparks and ribbons
- `backdrop_blur` — Half-resolution Kawase frosted glass
- `text_shimmer` / `text_scramble` / `typewriter` — text choreography

---

## 🧭 Emulator Design Mode (D0–D5)

`src/design/` is the emulator-only authoring layer: non-destructive document
and projection (`doc`, `key`, `project`, `session`), overlay and strip routes,
the component/effect/icon catalog and `sofuu-library` protocol, D4 build export
(`export`), and the D5 GPU panel (`panel`).

- The design document is a sidecar diff; overlay and panel commands are a
  separate `DrawList` and never enter the app draw list, audits or default
  captures.
- `DesignExport` resolves overrides against the projected scene and emits
  id-addressed `.js` modules (self-installing on `sofuu.ui.surface`) or `.json`
  build input with final frames. Missing or unstable ids are warnings.
- `DesignPanel` is an ordinary `UiEngine` scene rendered into the emulator
  strip; ids such as `panel:save`, `panel:prune` and `panel:layer:<key>` map to
  the same `design:*` routes as the driver.
- `cargo test --lib design::` covers document/projection, alignment/spacing,
  export and panel route parity; the host gate is `make ui-design-journeys`.

## 🔌 Host Integration

The Sofuu host consumes this repository as a sibling path dependency:

```toml
[workspace.dependencies]
sofuu-ui = { path = "sofuu-ui" }
```

`src/js/` in the host is generated from `bindings/js/` by `make sync-ui-js`;
`make ui-gates` runs the JS drift gate, the shader gate, and this crate's
tests (`ui-lib-test`). A fresh host clone needs this repository next to it (or
`SOFUU_UI_DIR` pointing at a checkout).

---

## 📄 License

MIT © haruhito
