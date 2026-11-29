# Wacom Tablet Mapping: span fix + 1:1 accuracy defect (`nori` dev log, 2026-11-18)

## What was done outside `nori` (context for this log)

The Wacom stack lives outside this crate and was fixed without touching
`nori` source:

1. `wacom-remap.service` was never installed — only the overlay daemon
   autostarted, so stylus/middle-hold triggers died on reboot.
   Fixed by enabling the unit (now converged by `hydrate --tier wacom`).
2. `~/Work/wacom-radial-menu` centralized to
   `/pixos/desktop/wacom-radial-menu`; `~/Work/...` is a transition
   symlink. Hardcoded `~/Work` paths rewritten, units + `~/.local/bin`
   links repointed.
3. Pen spanned onto `Virtual-1` because the local niri `tablet { }`
   block had no `map-to-output`. Added `map-to-output "eDP-1"` to
   `~/.config/niri/hardware-tp.kdl` (local config, not in `/pixos`).
4. Bottom hot corner confirmed firing on pen-stylus hover.

Tracked in `/pixos/PROGRESS.md` ("Wacom Radial Triggers", 2026-11-18).

## OPEN defect: pen position is not 1:1 with the digitizer

The pen stays on `eDP-1` but the cursor diverges from the pen tip.

### Mechanism (read from this tree, not fixed)

- The remapper grabs the physical pen (axes 0–28604 × 0–17878,
  ratio 1.6) and re-emits through a virtual tablet advertising
  **square** 0–30000 × 0–30000 axes (`VIRTUAL_MAX_X/Y`), while the
  motion path writes raw physical coordinates into that square range.
- `nori` reads the tablet's libinput size at `DeviceAdded`
  (`src/input/mod.rs`, `process_libinput_event` → `TabletData {
  aspect_ratio }`) and `compute_tablet_position` applies a mutter-style
  "keep aspect ratio" correction (`ratio = device_aspect /
  output_aspect`, stretching the long axis).
- With a square advertised range the correction is bogus, so the
  cursor lands off the pen tip. Unmapped tablets (`None` output) are
  unaffected — that path passes `keep_ratio = false`, matching
  OpenTabletDriver expectations.

### Candidate fixes (untouched, needs owner decision)

1. **Remapper-side (no `nori` change):** advertise physical-range
   axes (28604×17878) on the virtual tablet, or scale raw coords to
   the virtual range before writing. Keeps the fix with the component
   that created the mismatch.
2. **`nori`-side:** none identified — `compute_tablet_position` is
   correct when the device reports honest axes. Do not special-case
   the virtual tablet name here.

### Test gap

No test covers remapper-virtual-tablet geometry end to end.
Hardware-level confirmation (pen tip vs cursor at screen corners +
center) still needs a physical pass; sandboxed `niri msg` reload also
fails (HOME resolves to a temp dir), so config changes must be
reloaded from a real terminal.
