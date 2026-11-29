//! Toplevel capture source manager (`ext_foreign_toplevel_image_capture_source_manager_v1`).
//!
//! Smithay's [`ToplevelCaptureSourceState`] cannot be used here: nori runs a
//! custom foreign-toplevel implementation whose `ExtForeignToplevelHandleV1`
//! resources are created directly (not via smithay `ForeignToplevelHandle`),
//! so smithay's `from_resource` lookup always returns `None` and the source
//! would stay untagged (session stopped). Instead this manager resolves the
//! handle resource back to our toplevel data by resource identity and tags
//! the [`ImageCaptureSource`] with the toplevel's output (so the existing
//! output capture constraints / frame scheduling keep working) plus the
//! window surface for the toplevel render branch.

use std::sync::Arc;

use smithay::output::{Output, WeakOutput};
use smithay::reexports::wayland_protocols::ext::image_capture_source::v1::server::{
    ext_foreign_toplevel_image_capture_source_manager_v1::{
        self, ExtForeignToplevelImageCaptureSourceManagerV1,
    },
    ext_image_capture_source_v1::ExtImageCaptureSourceV1,
};
use smithay::reexports::wayland_protocols::ext::foreign_toplevel_list::v1::server::ext_foreign_toplevel_handle_v1::ExtForeignToplevelHandleV1;
use smithay::reexports::wayland_server::protocol::wl_surface::WlSurface;
use smithay::reexports::wayland_server::{Client, DataInit, Dispatch, DisplayHandle, GlobalDispatch, New, Resource};
use smithay::wayland::image_capture_source::{
    ImageCaptureSource, ImageCaptureSourceData, ImageCaptureSourceHandler,
};
use smithay::wayland::{Dispatch2, GlobalDispatch2};

use crate::protocols::EmptyData;

pub struct ToplevelCaptureSourceManagerState {
    display: DisplayHandle,
}

#[derive(Clone)]
pub struct ToplevelCaptureSourceGlobalData {
    filter: Arc<dyn for<'c> Fn(&'c Client) -> bool + Send + Sync>,
}

impl ToplevelCaptureSourceManagerState {
    pub fn new<D, F>(display: &DisplayHandle, filter: F) -> Self
    where
        D: GlobalDispatch<
            ExtForeignToplevelImageCaptureSourceManagerV1,
            ToplevelCaptureSourceGlobalData,
        >,
        D: Dispatch<ExtForeignToplevelImageCaptureSourceManagerV1, EmptyData>,
        D: ToplevelCaptureSourceHandler,
        D: 'static,
        F: for<'c> Fn(&'c Client) -> bool + Send + Sync + 'static,
    {
        let global_data = ToplevelCaptureSourceGlobalData {
            filter: Arc::new(filter),
        };
        display.create_global::<D, ExtForeignToplevelImageCaptureSourceManagerV1, _>(1, global_data);

        Self {
            display: display.clone(),
        }
    }
}

pub trait ToplevelCaptureSourceHandler: ImageCaptureSourceHandler {
    fn toplevel_capture_source_manager_state(&mut self) -> &mut ToplevelCaptureSourceManagerState;
    /// Resolve a toplevel handle resource to its (surface, output).
    fn resolve_toplevel_source(
        &mut self,
        handle: &ExtForeignToplevelHandleV1,
    ) -> Option<(WlSurface, Output)>;
}

impl<D> GlobalDispatch2<ExtForeignToplevelImageCaptureSourceManagerV1, D>
    for ToplevelCaptureSourceGlobalData
where
    D: Dispatch<ExtForeignToplevelImageCaptureSourceManagerV1, EmptyData>,
    D: ToplevelCaptureSourceHandler,
{
    fn bind(
        &self,
        _state: &mut D,
        handle: &DisplayHandle,
        _client: &Client,
        resource: New<ExtForeignToplevelImageCaptureSourceManagerV1>,
        data_init: &mut DataInit<'_, D>,
    ) {
        data_init.init(resource, EmptyData);
        let _ = handle;
    }

    fn can_view(&self, client: &Client) -> bool {
        (self.filter)(client)
    }
}

impl<D> Dispatch2<ExtForeignToplevelImageCaptureSourceManagerV1, D> for EmptyData
where
    D: ToplevelCaptureSourceHandler,
{
    fn request(
        &self,
        state: &mut D,
        _client: &Client,
        _resource: &ExtForeignToplevelImageCaptureSourceManagerV1,
        request: ext_foreign_toplevel_image_capture_source_manager_v1::Request,
        _dh: &DisplayHandle,
        data_init: &mut DataInit<'_, D>,
    ) {
        match request {
            ext_foreign_toplevel_image_capture_source_manager_v1::Request::CreateSource {
                source,
                toplevel_handle,
            } => {
                let resolved = state.resolve_toplevel_source(&toplevel_handle);
                let capture_source = ImageCaptureSource::new();
                let source_resource = data_init.init(
                    source,
                    ImageCaptureSourceData {
                        source: capture_source.clone(),
                    },
                );
                capture_source.add_instance(&source_resource);
                // Tag with the toplevel's output so the existing output
                // capture path (constraints, frame scheduling, full-output
                // render) keeps working; plus the surface for the toplevel
                // render branch which crops to the window.
                if let Some((surface, output)) = resolved {
                    capture_source
                        .user_data()
                        .insert_if_missing(|| output.downgrade());
                    capture_source
                        .user_data()
                        .insert_if_missing(|| ToplevelCaptureSurface(surface));
                }
            }
            ext_foreign_toplevel_image_capture_source_manager_v1::Request::Destroy => {}
            _ => unreachable!(),
        }
    }
}

/// Marker in [`ImageCaptureSource`] user data: the captured toplevel's surface.
/// Presence selects the toplevel render branch (crop to window); absence
/// means plain output capture.
#[derive(Clone)]
pub struct ToplevelCaptureSurface(pub WlSurface);

/// The output a toplevel capture source falls back to (its window's output).
pub fn toplevel_source_output(source: &ImageCaptureSource) -> Option<Output> {
    source.user_data().get::<WeakOutput>()?.upgrade()
}

/// The captured toplevel's surface, if this is a toplevel source.
pub fn toplevel_source_surface(source: &ImageCaptureSource) -> Option<WlSurface> {
    source
        .user_data()
        .get::<ToplevelCaptureSurface>()
        .map(|s| s.0.clone())
}
