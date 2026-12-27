//! The console of a program made for windows, on Windows.

/// On Windows, a program built with `windows_subsystem = "windows"` opens no
/// console of its own: a double click shows its window alone. This attaches
/// it to the console of the terminal that started it, so what it prints
/// shows there, and says whether there was one: a program started from its
/// folder has none. Call it first in `main`.
///
/// Elsewhere it does nothing and says true: a program always has its
/// terminal there, or none to show.
pub fn attach_console() -> bool {
    #[cfg(windows)]
    {
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn AttachConsole(process: u32) -> i32;
        }
        /// The process that started this one.
        const PARENT: u32 = u32::MAX;
        // SAFETY: a call with no pointer; it fails where there is no console.
        unsafe { AttachConsole(PARENT) != 0 }
    }
    #[cfg(not(windows))]
    true
}
