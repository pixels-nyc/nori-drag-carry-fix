use niri_config::Config;

use super::*;

fn add_mapped_window(f: &mut Fixture, id: super::client::ClientId) {
    let surface = f.client(id).create_window().surface.clone();
    f.client(id).window(&surface).commit();
    f.roundtrip(id);

    let window = f.client(id).window(&surface);
    window.attach_new_buffer();
    window.ack_last_and_commit();
    f.double_roundtrip(id);
}

#[test]
fn overview_selection_updates_real_window_focus() {
    let mut f = Fixture::with_config(Config::default());
    f.add_output(1, (1920, 1080));

    let id = f.add_client();
    add_mapped_window(&mut f, id);
    add_mapped_window(&mut f, id);

    // Sanity: two tiled windows, the second one focused.
    assert_eq!(f.niri().layout.active_workspace().unwrap().tiles().count(), 2);

    // Open the overview and move the selection to the other window.
    assert!(f.niri().layout.open_overview());
    f.niri().layout.focus_left();
    f.roundtrip(id);

    // The real (IPC-visible) window focus must follow the overview selection,
    // not stay stuck on the last window focused outside the overview.
    let focused_id = f.niri().layout.focus().unwrap().id().get();
    let mut focused_ids = Vec::new();
    f.niri().layout.with_windows(|mapped, _, _, _| {
        if mapped.is_focused() {
            focused_ids.push(mapped.id().get());
        }
    });

    assert_eq!(focused_ids, vec![focused_id]);
}
