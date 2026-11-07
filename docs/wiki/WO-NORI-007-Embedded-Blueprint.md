# WO-NORI-007: Embedded / Edge Architecture Blueprint (`nori-embedded`)

Status: blueprint (no code moved yet — needs owner boundary decision).

## Where we are

`desktop/nori` is a single-crate niri fork. The workspace members are
`niri` (binary: 7.3k-line `niri.rs` + `backend/` + `handlers/` + `layout/`
+ `window/` + `ui/`), `niri-config`, `niri-ipc`, `niri-visual-tests`,
`nori-view`. There are no `nori-core` / `nori-desktop` / `nori-embedded`
crates today and no `docs/architecture/` directory (docs live in
`docs/wiki/`).

Backends (`src/backend/`): `tty.rs` (3.8k lines — DRM/KMS + udev + libseat
+ GBM), `winit.rs` (405 lines), `headless.rs` (1.2k lines — surfaceless EGL
+ GBM dmabuf, `NORI_HEADS` env, `/sys/class/drm` connector scan). The
`Backend` enum dispatches Tty/Winit/Headless; `--headless` flag in main.

## Proposed crate boundaries

- **`nori-core`**: pure logic with no GL/dbus/pango deps — spring animation
  (`src/animation/`), config/IPC types (`niri-config`, `niri-ipc` as they
  stand). This is the only crate that can plausibly target `<15MB RSS`.
- **`nori-desktop`**: today's full compositor — `layout/`, `window/`,
  `render_helpers/`, `tty.rs` + `winit.rs` backends, screencasting, a11y.
- **`nori-embedded`**: `headless.rs`-derived minimal backend (surfaceless
  EGL frame pump, no pango/cairo text, no dbus/systemd/portal features, no
  pipewire) plus direct DRM/KMS dumb-framebuffer output for small displays
  (round watches, HUD glasses). Frame pump only — no shell chrome.

## Feature-strip path (mechanical, no redesign)

`Cargo.toml [features]`: dropping `default = ["dbus", "systemd",
"xdp-gnome-screencast"]` removes zbus, accesskit, pipewire, portal
bridges. Next: gate `tty.rs`/`winit.rs` modules behind features so a
`--no-default-features` embedded build compiles `headless.rs` only.
Pango/cairo text rendering (window titles, UI) is the last heavy dep to
gate or replace with a bitmap fallback.

## RSS budget verdict

`<15MB RSS` is **not feasible for the full compositor** (GLES/EGL/GBM,
pango, pipewire, zbus, smithay desktop stack; release uses LTO). It is
plausible only for `nori-core` (config + IPC types) or a stripped
headless frame-pump without GL/pango/dbus. No binary has been built or
profiled yet — the verdict is by dependency inspection. First step when
funded: `cargo build --release` the feature-stripped pump and measure.

## Owner decisions needed

1. What moves into `nori-core`: config/IPC types only, or also
   `layout/` + `window/` (pulls in smithay)?
2. Whether `nori-embedded` keeps EGL (glasses HUD) or goes full
   software/dumb-buffer (watches).
