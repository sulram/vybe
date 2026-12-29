//! `vybe` — the command line of the set, for a patch and for a program in Rust.
//!
//!   vybe run                                the Rust program of this folder, in a window
//!   vybe run --web                          the same one, in a browser
//!   vybe build --web --out site             its page, in a folder for any server
//!   vybe check  face.vy                     read it for mistakes (no GPU)
//!   vybe run    face.vy --key space=/hands  preview it in a window; edit the file and it follows
//!   vybe render face.vy --at 0s,2s,4.5s --osc "/hands 1 @1s" --out frames/
//!   vybe api                                the whole vocabulary, to paste into a model's context
//!   vybe grammar                            the TextMate grammar, generated from that vocabulary
//!
//! For an author who can't look at a screen — a model — `render` and `check`
//! *are* the screen: write, render, look, correct, alone.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use program::Program;
use serve::Serve;
use vybe_sketch::input::{Key, Value, key_input};
use vybe_sketch::patch::{self, Patch, Player, Severity};
use vybe_sketch::stage::{Render, Script, Stage};

mod program;
mod serve;

#[derive(Parser)]
#[command(
    name = "vybe",
    version,
    about = "Runs a program or a .vy patch, in a window or a browser"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Run the Rust program of this folder, or preview a patch
    ///
    /// A patch reloads when the file is saved, keeping its state (hot keys stand
    /// in for sensors). The picture shows at rest: the keystone and the remote of
    /// its `out` line belong to a player.
    Run {
        /// A `.vy` patch, in place of the program
        #[arg(conflicts_with_all = [
            "package", "example", "bin", "features", "no_default_features", "release", "args",
        ])]
        patch: Option<PathBuf>,
        /// In a browser, in place of a window
        #[arg(long)]
        web: bool,
        #[command(flatten)]
        program: Program,
        #[command(flatten)]
        serve: Serve,
        /// Map a key onto an input while held: `--key space=/hands`
        #[arg(long = "key", requires = "patch", value_name = "KEY=/ADDRESS")]
        keys: Vec<String>,
        /// Open on the whole screen, borderless (Escape leaves it)
        #[arg(long, requires = "patch")]
        fullscreen: bool,
        /// What the program is given
        #[arg(last = true, conflicts_with = "web")]
        args: Vec<String>,
    },
    /// Make the page of a Rust program, in a folder for any server
    Build {
        /// For a browser: the one kind there is so far
        #[arg(long, required = true)]
        web: bool,
        #[command(flatten)]
        program: Program,
        #[arg(long, default_value = "site")]
        out: PathBuf,
    },
    /// Render a patch headless, on a fixed clock, to PNGs
    Render {
        patch: PathBuf,
        /// Moments to save: `--at 0s,2s,4.5s`
        #[arg(long, value_delimiter = ',', value_name = "TIMES")]
        at: Vec<String>,
        /// Save every frame of the first N seconds (a PNG sequence): `--seq 4s`
        #[arg(long, value_name = "DURATION")]
        seq: Option<String>,
        #[arg(long, default_value_t = 60.0)]
        fps: f32,
        /// Frame size (default: the patch's `out` size, else 800x800)
        #[arg(long, value_name = "WxH")]
        size: Option<String>,
        /// Scripted inputs: `--osc "/hands 1 @1s, /hands 0 @3s"`
        #[arg(long, value_name = "CUES")]
        osc: Option<String>,
        /// Keep transparency instead of landing on black
        #[arg(long)]
        alpha: bool,
        #[arg(long, default_value = "frames")]
        out: PathBuf,
    },
    /// Read a patch for mistakes, before any GPU work
    Check { patch: PathBuf },
    /// Print the whole patch vocabulary
    Api,
    /// Print the TextMate grammar editors highlight `.vy` with
    /// (`vybe grammar > editors/vscode/syntaxes/vy.tmLanguage.json`)
    Grammar,
}

fn main() -> ExitCode {
    let result = match Cli::parse().command {
        Command::Api => {
            print!("{}", patch::vocabulary::api());
            Ok(())
        }
        Command::Grammar => {
            print!("{}", patch::vocabulary::textmate());
            Ok(())
        }
        Command::Check { patch } => load(&patch).map(|_| println!("{}: ok", patch.display())),
        Command::Run {
            patch: Some(_),
            web: true,
            ..
        } => Err("a patch does not run in a browser yet; a Rust program does".to_string()),
        Command::Run {
            patch: Some(patch),
            keys,
            fullscreen,
            ..
        } => run(&patch, &keys, fullscreen),
        Command::Run {
            web: true,
            program,
            serve,
            ..
        } => program.page(None).and_then(|page| serve.folder(&page)),
        Command::Run { program, args, .. } => program.run(&args),
        Command::Build { program, out, .. } => program
            .page(Some(&out))
            .map(|page| println!("{}", page.join("index.html").display())),
        Command::Render {
            patch,
            at,
            seq,
            fps,
            size,
            osc,
            alpha,
            out,
        } => render(
            &patch,
            &at,
            seq.as_deref(),
            fps,
            size.as_deref(),
            osc.as_deref(),
            alpha,
            out,
        ),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}

/// Parses and checks a patch, printing every finding. `Err` when it won't run.
fn load(path: &Path) -> Result<Patch, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let (patch, found) = match patch::parse(&text) {
        Ok(patch) => {
            let found = patch::check(&patch, base_of(path));
            (Some(patch), found)
        }
        Err(errors) => (None, errors),
    };
    for finding in &found {
        eprintln!("{}: {finding}", path.display());
    }
    let errors = found
        .iter()
        .filter(|d| d.severity == Severity::Error)
        .count();
    match patch {
        Some(patch) if errors == 0 => Ok(patch),
        _ => Err(format!("{}: {errors} error(s) — not run", path.display())),
    }
}

/// A patch's media paths are relative to its own folder.
fn base_of(path: &Path) -> &Path {
    path.parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."))
}

/// The stage a patch previews on. `watch`: follow the file as it is edited —
/// a window does, a render is one fixed take.
fn stage(path: &Path, patch: Patch, watch: bool) -> Stage {
    let player = Player::new(patch, base_of(path)).decoder(vybe_video::GStreamer);
    let player = match watch {
        true => player.watch(path),
        false => player,
    };
    player.stage().title(&format!(
        "vybe — {}",
        path.file_name().unwrap_or_default().to_string_lossy()
    ))
}

fn run(path: &Path, keys: &[String], fullscreen: bool) -> Result<(), String> {
    let mut stage = stage(path, load(path)?, true).fullscreen(fullscreen);
    for mapping in keys {
        let bad = || format!("--key {mapping}: expected KEY=/ADDRESS, like `space=/hands`");
        let (key, address) = mapping.split_once('=').ok_or_else(bad)?;
        stage = stage.with(key_input(Key::parse(key).ok_or_else(bad)?, address));
    }
    stage.show();
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn render(
    path: &Path,
    at: &[String],
    seq: Option<&str>,
    fps: f32,
    size: Option<&str>,
    osc: Option<&str>,
    alpha: bool,
    out: PathBuf,
) -> Result<(), String> {
    let patch = load(path)?;
    let [width, height] = match size {
        Some(size) => size
            .split_once('x')
            .and_then(|(w, h)| Some([w.parse().ok()?, h.parse().ok()?]))
            .ok_or(format!("--size {size}: expected WxH, like 1200x1200"))?,
        None => patch
            .out
            .as_ref()
            .and_then(|o| o.size)
            .unwrap_or([800, 800]),
    };
    let mut times = Vec::new();
    for t in at {
        times.push(seconds(t)?);
    }
    let seq = seq.map(seconds).transpose()?;
    if times.is_empty() && seq.is_none() {
        times.push(0.0);
    }
    let render = Render {
        width,
        height,
        fps,
        at: times,
        seq,
        alpha,
        out,
    };
    // Headless, the network stays out of it: inputs are the script's alone, so
    // the same command always renders the same pixels.
    let cues = osc.map(cues).transpose()?.unwrap_or_default();
    let stage = stage(path, patch, false).with(Script::new(cues));
    for frame in stage.render(&render)? {
        println!("{}", frame.display());
    }
    Ok(())
}

/// `2s`, `4.5s`, `2` — seconds.
fn seconds(text: &str) -> Result<f32, String> {
    let number = text.trim().trim_end_matches('s');
    number
        .parse()
        .map_err(|_| format!("`{text}` is not a time — write `2s` or `4.5s`"))
}

/// `/hands 1 @1s, /hands 0 @3s` — scripted inputs.
fn cues(text: &str) -> Result<Vec<(f32, String, Value)>, String> {
    text.split(',')
        .map(str::trim)
        .filter(|cue| !cue.is_empty())
        .map(|cue| {
            let bad =
                || format!("--osc `{cue}`: expected `/address value @time`, like `/hands 1 @1s`");
            let words: Vec<&str> = cue.split_whitespace().collect();
            let [address, value, at] = words.as_slice() else {
                return Err(bad());
            };
            let at = seconds(at.strip_prefix('@').ok_or_else(bad)?)?;
            Ok((at, (*address).to_owned(), Value::parse(value)))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use clap::Parser;

    /// What a way of running does not hear is refused, never let by.
    #[test]
    fn a_flag_is_heard_or_refused() {
        let heard = |line: &str| super::Cli::try_parse_from(line.split(' ')).is_ok();
        assert!(heard("vybe run"));
        assert!(heard("vybe run -p one --release -- --its own"));
        assert!(heard("vybe run --web --lan --port 8000 --quiet"));
        assert!(heard("vybe run face.vy --key space=/hands --fullscreen"));
        assert!(heard("vybe build --web -p one --release"));
        assert!(!heard("vybe run --lan"));
        assert!(!heard("vybe run --port 8000"));
        assert!(!heard("vybe run --fullscreen"));
        assert!(!heard("vybe run --key space=/hands"));
        assert!(!heard("vybe run face.vy --release"));
        assert!(!heard("vybe run --web -- --its own"));
    }

    /// The checked-in grammar is generated, never edited: a new word in the
    /// vocabulary must reach the editors in the same change.
    #[test]
    fn the_editor_grammar_is_up_to_date() {
        let checked_in = include_str!("../../../editors/vscode/syntaxes/vy.tmLanguage.json");
        assert!(
            checked_in == vybe_sketch::patch::vocabulary::textmate(),
            "stale grammar — regenerate it:\n    cargo run -p vybe-cli -- grammar > editors/vscode/syntaxes/vy.tmLanguage.json"
        );
    }
}
