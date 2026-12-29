//! What a window is in a browser: a canvas that fills its page.

use std::sync::Arc;

use wasm_bindgen::JsCast;
use wasm_bindgen::closure::Closure;
use winit::platform::web::WindowAttributesExtWebSys;
use winit::window::{Window, WindowAttributes};

/// A canvas the page's style gives a size to, put in the page. From here on the
/// page says it when the program stops.
pub fn filling(mut window: WindowAttributes) -> WindowAttributes {
    tell_panics();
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

/// Says on the page, and in its console, what `run` has nobody to return to.
pub fn tell(why: &crate::Error) {
    web_sys::console::error_1(&why.to_string().into());
    // One the person can do something about.
    let help = match why {
        crate::Error::Device(_) if !has_webgpu() => {
            "\n\nThis browser has no WebGPU here. Try a recent Chrome or Edge, with \
             hardware acceleration on, at an https address or on this same machine."
        }
        _ => "",
    };
    stop(&format!("{why}{help}"));
}

/// Says that the picture is drawn by the processor, which no fault shows and is
/// slow. A click takes it away.
pub fn tell_slow() {
    note(
        "This machine draws without a graphics card, so it will be slow.",
        "bottom: 0; padding: 12px 16px; cursor: pointer;",
        "this.remove()",
    );
}

/// A panic stops the program and leaves its last picture: the page says why, and
/// the console where.
fn tell_panics() {
    std::panic::set_hook(Box::new(|panic| {
        web_sys::console::error_1(&panic.to_string().into());
        stop(panic.payload_as_str().unwrap_or("the program stopped"));
    }));
}

/// Takes away `#vybe-loading`, what a page may show until the first picture.
pub fn drawn() {
    thread_local!(static SEEN: std::cell::Cell<bool> = const { std::cell::Cell::new(false) });
    if SEEN.replace(true) {
        return;
    }
    let document = web_sys::window().and_then(|page| page.document());
    if let Some(shown) = document.and_then(|page| page.get_element_by_id("vybe-loading")) {
        shown.remove();
    }
}

fn stop(why: &str) {
    drawn();
    let style = "inset: 0; display: grid; place-content: center; padding: 32px;";
    note(why, style, "");
}

fn has_webgpu() -> bool {
    let gpu = web_sys::window()
        .and_then(|page| js_sys::Reflect::get(&page.navigator(), &"gpu".into()).ok());
    gpu.is_some_and(|gpu| gpu.is_truthy())
}

/// Words over the canvas, which a page may style by `#vybe-note`. The first one
/// stays: what comes after it is mostly its consequence.
fn note(says: &str, style: &str, click: &str) {
    let Some(document) = web_sys::window().and_then(|page| page.document()) else {
        return;
    };
    if document.get_element_by_id("vybe-note").is_some() {
        return;
    }
    let (Some(body), Ok(note)) = (document.body(), document.create_element("div")) else {
        return;
    };
    note.set_text_content(Some(says));
    let style = format!(
        "position: fixed; left: 0; right: 0; {style} background: #111d; color: #ddd; \
         font: 15px/1.5 system-ui, sans-serif; white-space: pre-line;"
    );
    for (name, value) in [
        ("id", "vybe-note"),
        ("role", "alert"),
        ("style", &style),
        ("onclick", click),
    ] {
        let _ = note.set_attribute(name, value);
    }
    let _ = body.append_child(&note);
}
