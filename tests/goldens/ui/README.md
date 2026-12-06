# UI state-matrix goldens

Per-state visual regression for `sofuu-ui`, run by `make ui-goldens`
(part of `make ui-gates`).

## Matrix

| Axis | Values |
|---|---|
| State | `rest`, `hover`, `pressed`, `focused`, `disabled` |
| Theme | `light`, `dark` |
| DPI | `1x`, `2x` (720x1280 physical) |
| Profile | Android `budget-small` (360x640 pt, 2x device scale) |

The specimen is [`examples/ui_golden_states.js`](../../../../examples/ui_golden_states.js).
Every cell renders the same tree; the state is applied with a real event:

- `hover` — pointer move over `golden_target`
- `pressed` — pointer down on `golden_target`, held
- `focused` — pointer down/up on `golden_input`
- `disabled` — `props.state = "disabled"` disables the Target button and checkbox

## Commands

```sh
make ui-goldens            # capture + diff against these baselines
make ui-goldens-update     # rewrite baselines (review the contact sheet first)
make ui-contact-sheet      # rebuild target/ui-goldens/contact-sheet.png only
```

`make ui-goldens` fails when a state does not move at least 200 pixels away
from `rest`, so a control that silently stops reacting cannot pass. It also
fails the capture when the audit reports any error or warning.

## Tolerance

Each baseline is compared channel-wise with `max(|dR|,|dG|,|dB|)`:

- **MAE <= 1.0 LSB** across the app viewport
- **0 changed pixels** above 1 LSB

The status bar and home bar are excluded because the emulator clock is
wall-clock based. The app viewport itself is deterministic: the CPU
rasterizer produces identical bytes across runs on the same host.

## Files

`<theme>-<dpi>/<state>.png` are the baselines. `manifest.json` pins the
matrix, tolerance and a SHA-256 for every file. Captures, journeys, reports
and the review contact sheet go to `target/ui-goldens/` (untracked).

These goldens verify layout, paint order, token colours and state animation at
logical and physical DPI. They are not a GPU-driver parity test; Metal/Vulkan/
GLES parity is covered by `make ui-emu-renderers` and the platform gates.
