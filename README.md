# sofuu-ui

A modular, composable, GPU-native UI components and visual effects library for the **Sofuu** runtime.

Designed so **anyone can install and use it**, picking and importing only the specific components and visual effects their application requires — just like modern component systems (shadcn/ui, Radix, Magic UI).

---

## 🏛 Clean Boundary Architecture

- **`sofuu` (Core Runtime Repository):**
  - Owns all native GPU device drivers & surfaces (Metal, Vulkan, OpenGL ES 3, Direct3D, Wayland, Android EGL).
  - Owns the 120 FPS Scene IR compiler, spring physics bank, SDF typography engine, hit-testing, and raw shader pipelines.
  - Exposes the domain-agnostic `sofuu.ui` low-level primitives (`u.box`, `u.text`, `u.icon`, `u.row`, `u.column`, `u.plot`, `u.table`, etc.).

- **`sofuu-ui` (This Repository):**
  - Lives in its own separate repository and directory, standalone and decoupled from runtime internals.
  - Provides composable high-level UI components: **Cards, Dialogs, Buttons, Form Controls, Navigation bars, Sliders, Pickers, BottomNav, Sheets, Avatars, Badges, Chips**.
  - Provides GPU-accelerated visual effects & choreography: **Aurora, Shimmer, BorderBeam, TouchRipple, PulseRing, CursorGlow, VoiceOrb, Particle Bursts**.
  - Provides the CLI (`sofuu-ui add <component>`) to copy-paste or install individual components directly into user projects without pulling unused code.

---

## 📦 Installation & Usage

### 1. Install via npm / package manager
```bash
npm install sofuu-ui
```

### 2. Pick & Add Only What You Need (shadcn-style)
```bash
npx sofuu-ui add card button aurora
```

### 3. Usage in a Sofuu App (`agent.js` / `app.js`)
```javascript
import { Card } from 'sofuu-ui/components/card.js';
import { Button } from 'sofuu-ui/components/button.js';
import { aurora } from 'sofuu-ui/effects/aurora.js';

const ui = sofuu.ui;

export function buildScene() {
  return ui.column('root', [
    Card('welcome-card', [
      ui.text('title', 'Welcome to Sofuu UI', { size: 22, weight: 'bold' }),
      ui.text('desc', 'Hardware accelerated GPU widgets at 120 FPS.'),
      Button('cta-btn', 'Launch Dashboard', { variant: 'solid', tone: 'accent' })
    ], {
      effect: aurora({ speed: 1.0, intensity: 0.8 }),
      padding: 20
    })
  ]);
}
```

---

## 🎨 Available Components (`sofuu-ui/components/`)

- `card.js` — Surface container with elevation, borders, padding, and effect slot
- `button.js` — Interactive GPU button with solid, outline, and ghost variants
- `dialog.js` — Modal dialog with backdrop dimming, title, content, and actions
- `controls.js` — Form inputs: Checkbox, Radio, Slider, RangeSlider, Progress, Spinner
- `chip.js` — Compact chips, badges, and tag elements
- `nav.js` — AppBar, BottomNav, Sidebar, and Tabs

---

## ✨ Available Effects (`sofuu-ui/effects/`)

- `aurora.js` — Multi-spectral organic shimmering light field
- `shimmer.js` — Metallic sweep for skeletons, buttons, and badges
- `border_beam.js` — Dynamic accent light tracing the perimeter of any container
- `touch_ripple.js` — Physically modeled radial touch/click wave
- `pulse_ring.js` — Radar-like pulse ring for live indicators and notifications
- `cursor_glow.js` — Radial cursor-tracking proximity glow
- `voice_orb.js` — Audio/voice amplitude reactive pulsating orb

---

## 📄 License

MIT © Priyanshu Boruah
