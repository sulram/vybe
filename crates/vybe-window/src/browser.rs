//! What a window is in a browser: a canvas that fills its page.

use winit::platform::web::WindowAttributesExtWebSys;
use winit::window::WindowAttributes;

/// A canvas the page's style gives a size to, put in the page.
pub fn filling(mut window: WindowAttributes) -> WindowAttributes {
    window.inner_size = None;
    window.min_inner_size = None;
    window.with_append(true)
}

/// Says in the page's console what `run` has nobody to return to.
pub fn tell(why: &crate::Error) {
    web_sys::console::error_1(&why.to_string().into());
}
