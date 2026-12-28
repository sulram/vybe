//! What a window is in a browser: a canvas that fills its page.

use std::sync::Arc;

use wasm_bindgen::JsCast;
use wasm_bindgen::closure::Closure;
use winit::platform::web::WindowAttributesExtWebSys;
use winit::window::{Window, WindowAttributes};

/// A canvas the page's style gives a size to, put in the page.
pub fn filling(mut window: WindowAttributes) -> WindowAttributes {
    window.inner_size = None;
    window.min_inner_size = None;
    window.with_append(true)
}

/// Draws the window again when the page's address changes, for as long as the
/// page is there.
pub fn follow_address(window: Arc<Window>) {
    let changed = Closure::<dyn FnMut()>::new(move || window.request_redraw());
    if let Some(page) = web_sys::window() {
        let _ =
            page.add_event_listener_with_callback("hashchange", changed.as_ref().unchecked_ref());
    }
    changed.forget();
}

/// Says in the page's console what `run` has nobody to return to.
pub fn tell(why: &crate::Error) {
    web_sys::console::error_1(&why.to_string().into());
}
