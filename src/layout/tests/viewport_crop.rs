use super::*;

#[test]
fn viewport_decoupled_fullscreen_skips_configure() {
    let ops = [
        Op::AddOutput(1),
        Op::AddWindow {
            params: TestWindowParams::new(1),
        },
    ];
    let mut layout = check_ops(ops);

    let ws = layout.workspaces_mut().next().unwrap();
    let tile = ws.tiles_mut().next().unwrap();
    tile.set_viewport_uv_crop(Some([0.218, 0.0, 0.562, 1.0]));
    assert_eq!(tile.viewport_uv_crop(), Some([0.218, 0.0, 0.562, 1.0]));

    // Fullscreen must not issue a new size request on the decoupled path:
    // requested_size is unchanged, i.e. no new configure was generated.
    let before = tile.requested_size();
    tile.request_fullscreen(false, None);
    assert_eq!(tile.requested_size(), before);
    assert_eq!(tile.viewport_uv_crop(), Some([0.218, 0.0, 0.562, 1.0]));
    assert!(tile.pending_sizing_mode().is_normal());

    // Restoring the normal path re-enables configure.
    tile.set_viewport_uv_crop(None);
    assert_eq!(tile.viewport_uv_crop(), None);
}

#[test]
fn viewport_decoupled_maximized_skips_configure() {
    let ops = [
        Op::AddOutput(1),
        Op::AddWindow {
            params: TestWindowParams::new(1),
        },
    ];
    let mut layout = check_ops(ops);

    let ws = layout.workspaces_mut().next().unwrap();
    let tile = ws.tiles_mut().next().unwrap();
    tile.set_viewport_uv_crop(Some([0.0, 0.0, 1.0, 1.0]));

    let before = tile.requested_size();
    tile.request_maximized(Size::from((1920., 1080.)), false, None);
    assert_eq!(tile.viewport_uv_crop(), Some([0.0, 0.0, 1.0, 1.0]));
    assert_eq!(tile.requested_size(), before);
    assert!(tile.pending_sizing_mode().is_normal());
}
