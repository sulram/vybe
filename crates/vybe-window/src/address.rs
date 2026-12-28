//! Where in the program the person is: a page, or what it shows.
//!
//! In a browser it is what follows the `#` of the page's address, so a link opens
//! the program there, and the browser's back and forward move through it.
//! Elsewhere it is a word the program keeps for itself, empty at the start.
//!
//! The text is the program's own: `cycle`, or `cycle?sectors=4`. A browser may
//! write a space or an accent in it as `%20`: name places in plain letters.

/// The address now. Ask at each frame: a window is drawn again when the person
/// goes back, forward, or writes another.
pub fn address() -> String {
    #[cfg(target_arch = "wasm32")]
    {
        let hash = web_sys::window().and_then(|page| page.location().hash().ok());
        let hash = hash.unwrap_or_default();
        hash.strip_prefix('#').unwrap_or(&hash).to_string()
    }
    #[cfg(not(target_arch = "wasm32"))]
    KEPT.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// Goes to another address, a step the browser's back undoes. The one it is at
/// changes nothing. For a setting, call it as its control is let go: each call is
/// a step.
pub fn go_to(address: &str) {
    #[cfg(target_arch = "wasm32")]
    if let Some(page) = web_sys::window() {
        // A page that may not change its address goes on without one.
        let _ = page.location().set_hash(address);
    }
    #[cfg(not(target_arch = "wasm32"))]
    address.clone_into(&mut KEPT.lock().unwrap_or_else(|e| e.into_inner()));
}

/// Says the same place in other words, with no step: what the browser's back would
/// only repeat. Not all along a drag, which a browser may refuse.
pub fn restate(address: &str) {
    #[cfg(target_arch = "wasm32")]
    if let Some(history) = web_sys::window().and_then(|page| page.history().ok()) {
        let (state, url) = (wasm_bindgen::JsValue::NULL, format!("#{address}"));
        let _ = history.replace_state_with_url(&state, "", Some(&url));
    }
    #[cfg(not(target_arch = "wasm32"))]
    go_to(address);
}

/// The names and values after the `?` of an address, as they are written:
/// `river?wind=0.6&lines=84` gives `wind` and `lines`.
pub fn params(address: &str) -> impl Iterator<Item = (&str, &str)> {
    let said = address.split_once('?').map_or("", |(_, said)| said);
    said.split('&')
        .filter(|pair| !pair.is_empty())
        .map(|pair| pair.split_once('=').unwrap_or((pair, "")))
}

#[cfg(not(target_arch = "wasm32"))]
static KEPT: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn params_are_what_follows_the_question_mark() {
        let read = |address| params(address).collect::<Vec<_>>();
        assert_eq!(read("river"), []);
        assert_eq!(read("river?"), []);
        assert_eq!(
            read("river?wind=0.6&still"),
            [("wind", "0.6"), ("still", "")]
        );
    }
}
