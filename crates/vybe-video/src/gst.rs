//! What this crate asks of GStreamer, found as the program runs: a program
//! with video builds on any machine, and starts on one that has none.
//!
//! Everything unsafe of the crate is here. The few C structures whose fields
//! are read are written out as far as the last of those fields, which
//! GStreamer keeps as they are through every 1.x.

use std::ffi::{CStr, CString, c_char, c_void};
use std::path::PathBuf;
use std::ptr::{null, null_mut};
use std::sync::OnceLock;
use std::time::Duration;

use libloading::Library;

type Object = *mut c_void;

#[repr(C)]
struct GError {
    domain: u32,
    code: i32,
    message: *const c_char,
}

#[repr(C)]
struct MiniObject {
    kind: usize,
    refcount: i32,
    lockstate: i32,
    flags: u32,
    copy: Object,
    dispose: Object,
    free: Object,
    priv_uint: u32,
    priv_pointer: Object,
}

#[repr(C)]
struct Message {
    object: MiniObject,
    kind: u32,
}

#[repr(C)]
struct Buffer {
    object: MiniObject,
    pool: Object,
    pts: u64,
    dts: u64,
    duration: u64,
}

#[repr(C)]
struct MapInfo {
    memory: Object,
    flags: u32,
    data: *mut u8,
    size: usize,
    maxsize: usize,
    user_data: [Object; 4],
    reserved: [Object; 4],
}

const EOS: u32 = 1;
const ERROR: u32 = 2;
const FORMAT_TIME: i32 = 3;
const SEEK_FLUSH_TO_KEY: u32 = 1 | 4;
const MAP_READ: u32 = 1;
/// No time, or one without an end.
const NONE: u64 = u64::MAX;
const SECOND: u64 = 1_000_000_000;

/// The functions of GStreamer in use, each by the name it has there, and the
/// library that has it.
macro_rules! api {
    ($($library:ident { $($name:ident: $kind:ty;)* })*) => {
        struct Api {
            $($($name: $kind,)*)*
            /// Never closed: GStreamer's threads run in them.
            _libraries: Libraries,
        }

        impl Api {
            fn of(libraries: Libraries) -> Result<Self, libloading::Error> {
                Ok(Self {
                    // SAFETY: the types below are those of GStreamer's headers.
                    $($($name: *unsafe {
                        libraries.$library.get::<$kind>(concat!(stringify!($name), "\0").as_bytes())
                    }?,)*)*
                    _libraries: libraries,
                })
            }
        }
    };
}

api! {
    glib {
        g_free: unsafe extern "C" fn(Object);
        g_error_free: unsafe extern "C" fn(*mut GError);
    }
    gobject {
        g_object_set: unsafe extern "C" fn(Object, *const c_char, ...);
    }
    gstreamer {
        gst_init_check: unsafe extern "C" fn(Object, Object, *mut *mut GError) -> i32;
        gst_element_factory_make: unsafe extern "C" fn(*const c_char, *const c_char) -> Object;
        gst_parse_launch: unsafe extern "C" fn(*const c_char, *mut *mut GError) -> Object;
        gst_bin_get_by_name: unsafe extern "C" fn(Object, *const c_char) -> Object;
        gst_object_ref_sink: unsafe extern "C" fn(Object) -> Object;
        gst_object_unref: unsafe extern "C" fn(Object);
        gst_mini_object_unref: unsafe extern "C" fn(Object);
        gst_util_set_object_arg: unsafe extern "C" fn(Object, *const c_char, *const c_char);
        gst_filename_to_uri: unsafe extern "C" fn(*const c_char, *mut *mut GError) -> *mut c_char;
        gst_element_set_state: unsafe extern "C" fn(Object, i32) -> i32;
        gst_element_seek_simple: unsafe extern "C" fn(Object, i32, u32, i64) -> i32;
        gst_element_query_duration: unsafe extern "C" fn(Object, i32, *mut i64) -> i32;
        gst_element_get_bus: unsafe extern "C" fn(Object) -> Object;
        gst_bus_timed_pop_filtered: unsafe extern "C" fn(Object, u64, u32) -> *mut Message;
        gst_message_parse_error: unsafe extern "C" fn(*mut Message, *mut *mut GError, *mut *mut c_char);
        gst_sample_get_caps: unsafe extern "C" fn(Object) -> Object;
        gst_sample_get_buffer: unsafe extern "C" fn(Object) -> *mut Buffer;
        gst_caps_get_structure: unsafe extern "C" fn(Object, u32) -> Object;
        gst_structure_get_int: unsafe extern "C" fn(Object, *const c_char, *mut i32) -> i32;
        gst_buffer_map: unsafe extern "C" fn(*mut Buffer, *mut MapInfo, u32) -> i32;
        gst_buffer_unmap: unsafe extern "C" fn(*mut Buffer, *mut MapInfo);
        gst_buffer_new_wrapped_full: unsafe extern "C" fn(
            u32, *mut u8, usize, usize, usize, Object, unsafe extern "C" fn(Object),
        ) -> *mut Buffer;
    }
    app {
        gst_app_sink_pull_sample: unsafe extern "C" fn(Object) -> Object;
        gst_app_sink_try_pull_sample: unsafe extern "C" fn(Object, u64) -> Object;
        gst_app_src_push_buffer: unsafe extern "C" fn(Object, *mut Buffer) -> i32;
        gst_app_src_end_of_stream: unsafe extern "C" fn(Object) -> i32;
    }
}

struct Libraries {
    glib: Library,
    gobject: Library,
    gstreamer: Library,
    app: Library,
}

impl Libraries {
    /// Those of a folder, or, with none, where the system looks by itself.
    fn within(folder: Option<&PathBuf>) -> Result<Self, libloading::Error> {
        #[cfg(windows)]
        if let Some(folder) = folder {
            look_in(folder);
        }
        let open = |name: &str| {
            let file = if cfg!(target_os = "macos") {
                format!("lib{name}.0.dylib")
            } else if cfg!(windows) {
                format!("{name}-0.dll")
            } else {
                format!("lib{name}.so.0")
            };
            let file = folder.map_or_else(|| PathBuf::from(&file), |folder| folder.join(&file));
            // SAFETY: GStreamer's libraries, which any program may load.
            unsafe { Library::new(file) }
        };
        Ok(Self {
            glib: open("glib-2.0")?,
            gobject: open("gobject-2.0")?,
            gstreamer: open("gstreamer-1.0")?,
            app: open("gstapp-1.0")?,
        })
    }
}

/// Windows finds there what a library asks for, and each plugin after it.
#[cfg(windows)]
fn look_in(folder: &std::path::Path) {
    use std::os::windows::ffi::OsStrExt;
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn SetDllDirectoryW(path: *const u16) -> i32;
    }
    let wide: Vec<u16> = folder.as_os_str().encode_wide().chain([0]).collect();
    // SAFETY: a path the system copies, ending in zero.
    unsafe { SetDllDirectoryW(wide.as_ptr()) };
}

/// Where the libraries may be: the copy an application carries first, then
/// where each system's installer puts them.
fn folders() -> Vec<PathBuf> {
    let program = std::env::current_exe().unwrap_or_default();
    let beside = program.parent().map(PathBuf::from).unwrap_or_default();
    let from = |variable: &str, rest: &str| {
        let root = std::env::var_os(variable).filter(|root| !root.is_empty())?;
        Some(PathBuf::from(root).join(rest))
    };
    let places = if cfg!(target_os = "macos") {
        let framework = "Library/Frameworks/GStreamer.framework/Versions/1.0/lib";
        vec![
            Some(beside.join("../Resources/gstreamer/lib")),
            Some("/opt/homebrew/lib".into()),
            Some("/usr/local/lib".into()),
            Some("/opt/local/lib".into()),
            from("HOME", framework),
            Some(PathBuf::from("/").join(framework)),
        ]
    } else if cfg!(windows) {
        let installed = "gstreamer/1.0/msvc_x86_64/bin";
        vec![
            Some(beside.join("gstreamer/bin")),
            from("GSTREAMER_1_0_ROOT_MSVC_X86_64", "bin"),
            from("LOCALAPPDATA", &format!("Programs/{installed}")),
            from("ProgramFiles", installed),
            Some(PathBuf::from("C:/").join(installed)),
        ]
    } else {
        Vec::new()
    };
    places
        .into_iter()
        .flatten()
        .filter(|p| p.is_dir())
        .collect()
}

static API: OnceLock<Result<Api, String>> = OnceLock::new();

/// Finds GStreamer and starts it, once. The error says how to install it.
pub fn start() -> Result<(), String> {
    let api = API.get_or_init(|| {
        let install = "help: install it —  macOS: brew install gstreamer   \
             Windows: winget install gstreamerproject.gstreamer   \
             Debian/Pi: apt install gstreamer1.0-plugins-base gstreamer1.0-plugins-good \
             gstreamer1.0-plugins-bad gstreamer1.0-libav";
        // One that is there and does not load says why; the last place, where
        // the system looks, only that there is none.
        let mut refused = None;
        let places = folders().into_iter().map(Some).chain([None]);
        let libraries = places.into_iter().find_map(|folder| {
            let there = folder.as_ref().is_some_and(|folder| {
                std::fs::read_dir(folder).is_ok_and(|files| {
                    let names = files.flatten().map(|file| file.file_name());
                    names
                        .into_iter()
                        .any(|name| name.to_string_lossy().contains("gstreamer-1.0"))
                })
            });
            match Libraries::within(folder.as_ref()) {
                Ok(libraries) => Some(libraries),
                Err(e) => {
                    refused = refused.take().or(there.then_some(e));
                    None
                }
            }
        });
        let libraries = libraries.ok_or_else(|| match &refused {
            Some(e) => format!("GStreamer did not load: {e}\n    {install}"),
            None => format!("a video needs GStreamer, which is not on this machine\n    {install}"),
        })?;
        let api =
            Api::of(libraries).map_err(|e| format!("GStreamer is too old: {e}\n    {install}"))?;
        let mut error = null_mut();
        // SAFETY: no arguments, and a place for the error.
        if unsafe { (api.gst_init_check)(null_mut(), null_mut(), &mut error) } == 0 {
            return Err(format!("GStreamer did not start: {}", api.said(error)));
        }
        Ok(api)
    });
    api.as_ref().map(drop).map_err(Clone::clone)
}

/// GStreamer, for what only exists once it has started.
fn api() -> &'static Api {
    let started = API.get().and_then(|api| api.as_ref().ok());
    started.expect("`start` comes first")
}

impl Api {
    /// The words of an error, which it takes.
    fn said(&self, error: *mut GError) -> String {
        if error.is_null() {
            return "it did not say why".to_owned();
        }
        // SAFETY: an error of GLib has a message ending in zero, and is freed once.
        unsafe {
            let said = CStr::from_ptr((*error).message)
                .to_string_lossy()
                .into_owned();
            (self.g_error_free)(error);
            said
        }
    }
}

/// Text for C, which ends at a zero: one inside it has no meaning there.
fn text(rust: &str) -> CString {
    CString::new(rust.replace('\0', "")).expect("no zero is left")
}

/// The address of a file, as `playbin` takes it.
pub fn uri(path: &str) -> Result<String, String> {
    let (api, mut error) = (api(), null_mut());
    // SAFETY: the answer is a text of its own, or none and an error.
    unsafe {
        let uri = (api.gst_filename_to_uri)(text(path).as_ptr(), &mut error);
        if uri.is_null() {
            return Err(api.said(error));
        }
        let said = CStr::from_ptr(uri).to_string_lossy().into_owned();
        (api.g_free)(uri.cast());
        Ok(said)
    }
}

#[derive(Clone, Copy)]
pub enum State {
    Null = 1,
    Paused = 3,
    Playing = 4,
}

/// What a pipeline says while it runs.
pub enum Said {
    End,
    Error(String),
}

/// An element, or a pipeline of them, held until it is dropped.
pub struct Element(Object);

// SAFETY: an element has a lock of its own, and GStreamer uses it from
// threads of its own already.
unsafe impl Send for Element {}
unsafe impl Sync for Element {}

impl Drop for Element {
    fn drop(&mut self) {
        // SAFETY: the reference this one holds, given back once.
        unsafe { (api().gst_object_unref)(self.0) };
    }
}

impl Element {
    /// The one of this name, or `None` where no plugin has it.
    pub fn make(name: &str) -> Option<Self> {
        // SAFETY: a new element belongs to nobody, and `ref_sink` takes it.
        unsafe {
            let made = (api().gst_element_factory_make)(text(name).as_ptr(), null());
            (!made.is_null()).then(|| Self((api().gst_object_ref_sink)(made)))
        }
    }

    /// Elements linked as `gst-launch-1.0` writes them.
    pub fn launch(line: &str) -> Result<Self, String> {
        let (api, mut error) = (api(), null_mut());
        // SAFETY: as in `make`. It may answer both, with a part missing.
        unsafe {
            let made = (api.gst_parse_launch)(text(line).as_ptr(), &mut error);
            let made = (!made.is_null()).then(|| Self((api.gst_object_ref_sink)(made)));
            match made {
                Some(made) if error.is_null() => Ok(made),
                _ => Err(api.said(error)),
            }
        }
    }

    /// One of a pipeline, by the `name` it has there.
    pub fn named(&self, name: &str) -> Option<Self> {
        // SAFETY: the answer is a reference of our own, or none.
        let found = unsafe { (api().gst_bin_get_by_name)(self.0, text(name).as_ptr()) };
        (!found.is_null()).then_some(Self(found))
    }

    /// Sets a property from its value in text, whatever its type. One the
    /// element does not have is left alone.
    pub fn set(&self, property: &str, value: &str) {
        let (property, value) = (text(property), text(value));
        // SAFETY: both are read before it returns.
        unsafe { (api().gst_util_set_object_arg)(self.0, property.as_ptr(), value.as_ptr()) };
    }

    /// Sets a property of text as it is, a quote included.
    pub fn set_text(&self, property: &str, value: &str) {
        let (property, value) = (text(property), text(value));
        // SAFETY: a list of one name and its value, ending in a null.
        unsafe {
            (api().g_object_set)(self.0, property.as_ptr(), value.as_ptr(), null::<c_char>());
        }
    }

    /// Sets a property that is an element, which takes a reference of its own.
    pub fn set_element(&self, property: &str, value: &Element) {
        let property = text(property);
        // SAFETY: as above.
        unsafe { (api().g_object_set)(self.0, property.as_ptr(), value.0, null::<c_char>()) };
    }

    /// False when it cannot go there.
    pub fn state(&self, state: State) -> bool {
        // SAFETY: an element of ours, as in every call below.
        unsafe { (api().gst_element_set_state)(self.0, state as i32) != 0 }
    }

    pub fn rewind(&self) {
        unsafe { (api().gst_element_seek_simple)(self.0, FORMAT_TIME, SEEK_FLUSH_TO_KEY, 0) };
    }

    /// How long what plays is, in seconds.
    pub fn seconds(&self) -> Option<f32> {
        let mut time = 0;
        let known = unsafe { (api().gst_element_query_duration)(self.0, FORMAT_TIME, &mut time) };
        (known != 0 && time >= 0).then_some((time as f64 / SECOND as f64) as f32)
    }

    /// The next end or error, waiting for as long as it takes when `within`
    /// is `None`.
    pub fn said(&self, within: Option<Duration>) -> Option<Said> {
        self.pop(within, EOS | ERROR)
    }

    /// The next error alone.
    pub fn error(&self, within: Duration) -> Option<String> {
        match self.pop(Some(within), ERROR)? {
            Said::Error(error) => Some(error),
            Said::End => None,
        }
    }

    fn pop(&self, within: Option<Duration>, kinds: u32) -> Option<Said> {
        let api = api();
        let within = within.map_or(NONE, |time| time.as_nanos() as u64);
        // SAFETY: the bus and the message are references of our own, given
        // back here.
        unsafe {
            let bus = (api.gst_element_get_bus)(self.0);
            if bus.is_null() {
                return None;
            }
            let message = (api.gst_bus_timed_pop_filtered)(bus, within, kinds);
            (api.gst_object_unref)(bus);
            if message.is_null() {
                return None;
            }
            let said = if (*message).kind == ERROR {
                let mut error = null_mut();
                (api.gst_message_parse_error)(message, &mut error, null_mut());
                Said::Error(api.said(error))
            } else {
                Said::End
            };
            (api.gst_mini_object_unref)(message.cast());
            Some(said)
        }
    }

    /// Of an `appsink`: the next sample, or `None` at the end.
    pub fn pull(&self) -> Option<Sample> {
        Sample::of(unsafe { (api().gst_app_sink_pull_sample)(self.0) })
    }

    /// Of an `appsink`: the sample it has now.
    pub fn try_pull(&self) -> Option<Sample> {
        Sample::of(unsafe { (api().gst_app_sink_try_pull_sample)(self.0, 0) })
    }

    /// Of an `appsrc`: what goes next, from one time to another in
    /// nanoseconds. False when the pipeline has stopped.
    pub fn push(&self, bytes: Vec<u8>, from: u64, to: u64) -> bool {
        unsafe extern "C" fn free(bytes: Object) {
            // SAFETY: the box given below, which comes back once.
            drop(unsafe { Box::from_raw(bytes.cast::<Vec<u8>>()) });
        }
        let api = api();
        let mut bytes = Box::new(bytes);
        let (data, size) = (bytes.as_mut_ptr(), bytes.len());
        // SAFETY: the buffer reads the bytes where they are and frees them
        // with itself; no one else has it while its times are written, and
        // `push_buffer` takes it.
        unsafe {
            let bytes = Box::into_raw(bytes).cast();
            let buffer = (api.gst_buffer_new_wrapped_full)(0, data, size, 0, size, bytes, free);
            (*buffer).pts = from;
            (*buffer).duration = to - from;
            (api.gst_app_src_push_buffer)(self.0, buffer) == 0
        }
    }

    /// Of an `appsrc`: nothing more comes.
    pub fn end(&self) -> bool {
        unsafe { (api().gst_app_src_end_of_stream)(self.0) == 0 }
    }
}

/// `count` of `rate` in a second, in nanoseconds.
pub fn time(count: u64, rate: u32) -> u64 {
    let rate = u128::from(rate);
    ((u128::from(count) * u128::from(SECOND) + rate / 2) / rate) as u64
}

/// A picture or a piece of sound that came out of a pipeline.
pub struct Sample(Object);

impl Drop for Sample {
    fn drop(&mut self) {
        // SAFETY: the reference this one holds, given back once.
        unsafe { (api().gst_mini_object_unref)(self.0) };
    }
}

impl Sample {
    fn of(sample: Object) -> Option<Self> {
        (!sample.is_null()).then_some(Self(sample))
    }

    /// The width and the height of a picture.
    pub fn size(&self) -> Option<[u32; 2]> {
        let api = api();
        // SAFETY: the caps and their structure belong to the sample.
        let structure = unsafe {
            let caps = (api.gst_sample_get_caps)(self.0);
            if caps.is_null() {
                return None;
            }
            (api.gst_caps_get_structure)(caps, 0)
        };
        let side = |name: &CStr| {
            let mut side = 0;
            let known = unsafe { (api.gst_structure_get_int)(structure, name.as_ptr(), &mut side) };
            u32::try_from(side).ok().filter(|_| known != 0)
        };
        Some([side(c"width")?, side(c"height")?])
    }

    /// When it comes, in seconds.
    pub fn seconds(&self) -> Option<f32> {
        // SAFETY: the buffer belongs to the sample.
        unsafe {
            let buffer = (api().gst_sample_get_buffer)(self.0);
            let pts = (!buffer.is_null()).then(|| (*buffer).pts)?;
            (pts != NONE).then_some((pts as f64 / SECOND as f64) as f32)
        }
    }

    /// Reads its bytes where they are.
    pub fn read<T>(&self, with: impl FnOnce(&[u8]) -> T) -> Option<T> {
        let api = api();
        // SAFETY: the bytes stay while the buffer is mapped, and the slice
        // ends before that does.
        unsafe {
            let buffer = (api.gst_sample_get_buffer)(self.0);
            let mut map: MapInfo = std::mem::zeroed();
            if buffer.is_null() || (api.gst_buffer_map)(buffer, &mut map, MAP_READ) == 0 {
                return None;
            }
            let bytes = match map.size {
                0 => &[][..],
                size => std::slice::from_raw_parts(map.data, size),
            };
            let read = with(bytes);
            (api.gst_buffer_unmap)(buffer, &mut map);
            Some(read)
        }
    }
}
