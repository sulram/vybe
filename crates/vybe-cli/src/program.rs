//! A Rust program: cargo builds it, and this runs it in a window or a browser.

use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use clap::Args;
use wasm_bindgen_cli_support::Bindgen;

const WEB: &str = "wasm32-unknown-unknown";

/// Which program of the folder, in cargo's own words.
#[derive(Args)]
pub struct Program {
    /// The package, where the folder has more than one
    #[arg(short, long)]
    package: Option<String>,
    /// An example of it, in place of the program
    #[arg(long)]
    example: Option<String>,
    /// One of its programs, where it has more than one
    #[arg(long, conflicts_with = "example")]
    bin: Option<String>,
    /// Features to build with
    #[arg(short = 'F', long)]
    features: Option<String>,
    /// Without the features it has by default
    #[arg(long)]
    no_default_features: bool,
    /// Optimised: slower to build, faster to run
    #[arg(short, long)]
    release: bool,
}

impl Program {
    fn cargo(&self, verb: &str) -> Command {
        let mut cargo = Command::new(std::env::var_os("CARGO").unwrap_or("cargo".into()));
        cargo.arg(verb);
        for (name, value) in [
            ("--package", &self.package),
            ("--example", &self.example),
            ("--bin", &self.bin),
            ("--features", &self.features),
        ] {
            if let Some(value) = value {
                cargo.args([name, value]);
            }
        }
        for (name, on) in [
            ("--no-default-features", self.no_default_features),
            ("--release", self.release),
        ] {
            if on {
                cargo.arg(name);
            }
        }
        cargo
    }

    /// In a window, with what follows `--` handed to it.
    pub fn run(&self, args: &[String]) -> Result<(), String> {
        let status = self.cargo("run").arg("--").args(args).status();
        ended(status.map_err(no_cargo)?)
    }

    /// Its page, in a folder: `into`, or one beside what cargo built.
    pub fn page(&self, into: Option<&Path>) -> Result<PathBuf, String> {
        let mut cargo = self.cargo("build");
        cargo.args([
            "--target",
            WEB,
            "--message-format",
            "json-render-diagnostics",
        ]);
        let built = cargo.stdout(Stdio::piped()).spawn().map_err(no_cargo)?;
        let built = built.wait_with_output().map_err(no_cargo)?;
        if !built.status.success() {
            return Err(format!(
                "the program was not built for a browser\n    \
                 help: the first time asks for `rustup target add {WEB}`"
            ));
        }
        let (wasm, manifest) = one_program(&String::from_utf8_lossy(&built.stdout))?;
        let name = wasm.file_stem().unwrap_or_default().to_string_lossy();
        let folder = match into {
            Some(folder) => folder.to_owned(),
            None => wasm.with_file_name("web").join(&*name),
        };
        let page = for_a_page(Bindgen::new().input_path(&wasm)).generate(&folder);
        // Its text says which version each side has, and is long.
        page.map_err(|e| {
            format!(
                "{e:#}\n    help: this command and the program have to be of the same version of \
                 vybe: `cargo install vybe-cli`, or `cargo update -p vybe-window`"
            )
        })?;
        let said = Said::of(&manifest);
        let title = said.title.unwrap_or_else(|| name.to_string());
        let made = [format!("{name}_bg.wasm"), format!("{name}.js")];
        let made = made.map(|file| std::fs::read(folder.join(file)));
        let [program, script] = made.map(|file| file.map_err(|e| e.to_string()));
        let loading = match &said.loading {
            Some(own) => {
                std::fs::read_to_string(own).map_err(|e| format!("{}: {e}", own.display()))?
            }
            None => include_str!("loading.html").to_owned(),
        };
        let html = page_of(&title, &name, &loading, &program?, &script?);
        let written = std::fs::write(folder.join("index.html"), html).and_then(|()| {
            let icon = folder.join("icon.png");
            match said.icon {
                Some(own) => std::fs::copy(own, icon).map(drop),
                None => std::fs::write(icon, include_bytes!("icon.png")),
            }
        });
        written.map_err(|e| format!("{}: {e}", folder.display()))?;
        Ok(folder)
    }
}

/// The page, which knows how long the program is and which build of it this is.
fn page_of(title: &str, name: &str, loading: &str, program: &[u8], script: &[u8]) -> String {
    let mut build = std::hash::DefaultHasher::new();
    (program, script).hash(&mut build);
    include_str!("page.html")
        .replace("{title}", &escaped(title))
        .replace("{name}", name)
        .replace("{bytes}", &program.len().to_string())
        .replace("{build}", &format!("{:016x}", build.finish()))
        // The last, so nothing in it is taken for one of these.
        .replace("{loading}", loading)
}

/// The script knows where its program is: as a library, wasm-bindgen leaves that
/// to the page unless told.
fn for_a_page(bindgen: &mut Bindgen) -> &mut Bindgen {
    let bindgen = bindgen.web(true).expect("a page is the one kind asked for");
    bindgen.typescript(false).omit_default_module_path(false)
}

/// What the program's `Cargo.toml` says of its application, which its page takes
/// too: `productName` and `icons` of `[package.metadata.packager]`, and `loading` of
/// `[package.metadata.application]`, what is seen while the program comes.
#[derive(Default)]
struct Said {
    title: Option<String>,
    icon: Option<PathBuf>,
    loading: Option<PathBuf>,
}

impl Said {
    /// Nothing, where cargo does not answer: a page needs neither.
    fn of(manifest: &Path) -> Self {
        let mut cargo = Command::new(std::env::var_os("CARGO").unwrap_or("cargo".into()));
        cargo.args(["metadata", "--no-deps", "--format-version", "1"]);
        let said = cargo.arg("--manifest-path").arg(manifest).output();
        let said = said
            .ok()
            .and_then(|said| serde_json::from_slice(&said.stdout).ok());
        said.map_or_else(Self::default, |said| Self::read(&said, manifest))
    }

    fn read(said: &serde_json::Value, manifest: &Path) -> Self {
        let packages = said["packages"].as_array().into_iter().flatten();
        let own = |package: &&serde_json::Value| {
            package["manifest_path"].as_str().map(Path::new) == Some(manifest)
        };
        let Some(package) = packages.into_iter().find(own) else {
            return Self::default();
        };
        let packager = &package["metadata"]["packager"];
        let icons = packager["icons"].as_array().into_iter().flatten();
        let mut icons = icons.filter_map(|icon| icon.as_str());
        let icon = icons.find(|icon| icon.ends_with(".png"));
        let beside = |file: &str| Some(manifest.parent()?.join(file));
        let loading = &package["metadata"]["application"]["loading"];
        Self {
            title: packager["productName"].as_str().map(str::to_owned),
            icon: icon.and_then(beside),
            loading: loading.as_str().and_then(beside),
        }
    }
}

fn escaped(text: &str) -> String {
    let text = text.replace('&', "&amp;").replace('<', "&lt;");
    text.replace('"', "&quot;")
}

/// The one program among what cargo says it built, and its `Cargo.toml`.
fn one_program(said: &str) -> Result<(PathBuf, PathBuf), String> {
    let programs: Vec<(PathBuf, PathBuf)> = said
        .lines()
        .filter_map(|line| serde_json::from_str::<serde_json::Value>(line).ok())
        .filter_map(|line| {
            let path = |name: &str| line[name].as_str().map(PathBuf::from);
            Some((path("executable")?, path("manifest_path")?))
        })
        .collect();
    match &programs[..] {
        [one] => Ok(one.clone()),
        [] => Err("there is no program here: say an `--example`, or a `--package`".to_string()),
        many => {
            let names = many
                .iter()
                .filter_map(|(program, _)| program.file_stem()?.to_str());
            let names = names.collect::<Vec<_>>().join(", ");
            Err(format!("which of them? say `--bin`: {names}"))
        }
    }
}

fn no_cargo(e: std::io::Error) -> String {
    format!("cargo did not run: {e}\n    help: a Rust program needs https://rustup.rs")
}

fn ended(status: std::process::ExitStatus) -> Result<(), String> {
    match status.success() {
        true => Ok(()),
        false => Err(format!("the program ended with {status}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_program_is_the_one_cargo_names() {
        let library = r#"{"reason":"compiler-artifact","executable":null}"#;
        let one = r#"{"reason":"compiler-artifact","executable":"/t/river.wasm","manifest_path":"/r/Cargo.toml"}"#;
        let two = r#"{"reason":"compiler-artifact","executable":"/t/sea.wasm","manifest_path":"/s/Cargo.toml"}"#;
        let found = one_program(&format!("{library}\n{one}\nnot json"));
        assert_eq!(found, Ok(("/t/river.wasm".into(), "/r/Cargo.toml".into())));
        assert!(one_program(library).is_err());
        let which = one_program(&format!("{one}\n{two}")).unwrap_err();
        assert!(which.contains("river, sea"), "{which}");
    }

    #[test]
    fn the_script_of_a_page_fetches_its_program() {
        let empty = b"\0asm\x01\0\0\0".to_vec();
        let mut bindgen = Bindgen::new();
        let page = for_a_page(bindgen.input_bytes("river", empty));
        let made = page.generate_output().unwrap();
        assert!(made.js().contains("river_bg.wasm"), "{}", made.js());
    }

    #[test]
    fn a_page_says_how_long_its_program_is_and_which_build() {
        let page = page_of("River", "river", "<b>{name}</b>", &[0; 300], b"one");
        assert!(page.contains("came / 300") && page.contains("<b>{name}</b>"));
        let build = |page: &str| {
            let (_, after) = page.split_once("./river_bg.wasm?").unwrap();
            after[..16].to_owned()
        };
        assert!(page.contains(&format!("./river.js?{}", build(&page))));
        let next = page_of("River", "river", "", &[0; 300], b"two");
        assert_ne!(build(&page), build(&next));
    }

    #[test]
    fn a_page_takes_the_name_and_the_icon_of_the_application() {
        let said = serde_json::json!({ "packages": [
            { "manifest_path": "/other/Cargo.toml", "metadata": null },
            { "manifest_path": "/r/Cargo.toml", "metadata": { "packager": {
                "productName": "River & Sea", "icons": ["tools/icon.png"],
            }, "application": { "loading": "loading.html" } } },
        ] });
        let river = Said::read(&said, Path::new("/r/Cargo.toml"));
        assert_eq!(river.title.as_deref(), Some("River & Sea"));
        assert_eq!(river.icon, Some("/r/tools/icon.png".into()));
        assert_eq!(river.loading, Some("/r/loading.html".into()));
        assert!(
            Said::read(&said, Path::new("/other/Cargo.toml"))
                .title
                .is_none()
        );
        assert_eq!(escaped("River & <Sea"), "River &amp; &lt;Sea");
    }
}
