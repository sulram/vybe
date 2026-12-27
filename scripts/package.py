#!/usr/bin/env python3
"""Makes the application of a program: a bundle of cargo-packager's on macOS,
a folder on Windows.

    scripts/package.py [crate folder] [--no-gstreamer] [--features "a b"] [--no-default-features] [--out <folder>]

The folder is the one it is called from, when left out. The guide is
docs/PACKAGING.md. What the application is stands in the program's Cargo.toml:

    [package.metadata.packager]     cargo-packager's own keys: name, icon...
    [package.metadata.application]  this script's:
    features = ["syphon"]           what to build with
    gstreamer = true                GStreamer goes inside
    licences = [{ of, file }]       of what it carries that is not a crate

cargo-packager takes what it is given, signs it and wraps it. This gives it
the program, the licence texts and, when asked, GStreamer: the plugins the
videos use and every library they need, with their paths turned to the copy
inside. In the program, `vybe_video::use_bundled` points GStreamer there.
"""

import argparse
import json
import re
import shutil
import subprocess
import sys
import tomllib
from pathlib import Path

# What plays H.264, HEVC, AAC and ProRes from MP4 and MOV with the system's own
# decoders. Another format may ask for one more. `libav` stays out: Homebrew's
# brings ffmpeg, x264 and x265, under the GPL.
PLUGINS = """
app applemedia audioconvert audioparsers audioresample autodetect coreelements
deinterlace isomp4 osxaudio playback typefindfunctions videoconvertscale
videofilter videoparsersbad volume
""".split()
GPL = re.compile(r"lib(x264|x265|avcodec|avformat|avfilter|avutil|postproc|swscale)\b")

ask = argparse.ArgumentParser()
ask.add_argument("folder", type=Path, nargs="?", default=Path())
ask.add_argument("--no-gstreamer", action="store_true")
ask.add_argument("--features")
ask.add_argument("--no-default-features", action="store_true")
ask.add_argument("--out", type=Path, help="a folder to put the application in")
ask = ask.parse_args()

here = Path(__file__).resolve().parent
folder = ask.folder.resolve()


def run(*command, **more):
    done = subprocess.run([str(c) for c in command], capture_output=True, text=True, **more)
    if done.returncode:
        sys.exit(f"{' '.join(map(str, command))}\n{done.stdout}{done.stderr}")
    return done.stdout


package = tomllib.loads((folder / "Cargo.toml").read_text())["package"]
metadata = package.get("metadata", {})
ours = metadata.get("application", {})
config = dict(metadata.get("packager") or sys.exit(f"{folder}: no [package.metadata.packager]"))
name = package["name"]
features = ask.features.split() if ask.features is not None else ours.get("features", [])
flags = [f"--features={','.join(features)}"] if features else []
if ask.no_default_features:
    flags.append("--no-default-features")
gstreamer = ours.get("gstreamer", False) and not ask.no_gstreamer
if gstreamer and sys.platform != "darwin":
    sys.exit("GStreamer goes inside on macOS alone so far: pass --no-gstreamer")

target = Path(
    json.loads(run("cargo", "metadata", "--no-deps", "--format-version=1", cwd=folder))["target_directory"]
)
subprocess.run(["cargo", "build", "--release", *flags, "--target-dir", target], cwd=folder, check=True)

# Everything is gathered here: cargo's own copy of the program stays as built.
stage = target / "package" / name
shutil.rmtree(stage, ignore_errors=True)
stage.mkdir(parents=True)
binary = name + (".exe" if sys.platform == "win32" else "")
program = stage / binary
shutil.copy2(target / "release" / binary, program)
licences = stage / "Licences.txt"
run(sys.executable, here / "licences.py", folder, licences, *flags)
resources = [{"src": str(licences), "target": "Licences.txt"}]


def needs(file):
    """What a library or a program asks for, as written in it."""
    return [l.split(" (")[0].strip() for l in run("otool", "-L", file).splitlines()[1:]]


def bundle_gstreamer():
    """Copies GStreamer to the stage. Returns the oldest macOS it runs on."""
    brew = Path(run("brew", "--prefix").strip())
    libraries, plugins = stage / "gstreamer/lib", stage / "gstreamer/plugins"
    libraries.mkdir(parents=True)
    plugins.mkdir()

    def real(asked, origin):
        """The file behind a name, or None for the system's."""
        if asked.startswith(("/usr/lib/", "/System/")):
            return None
        last = asked.rsplit("/", 1)[-1]
        places = [origin.parent / last, brew / "lib" / last] if asked[0] == "@" else [Path(asked)]
        for place in places:
            if place.exists():
                return place.resolve()
        sys.exit(f"{origin}: {asked} not found")

    # Each copy, with the file it came from.
    queue, origins, system = [(program, program)], {}, (0, 0)
    for plugin in PLUGINS:
        origin = (brew / f"lib/gstreamer-1.0/libgst{plugin}.dylib").resolve(strict=True)
        copy = plugins / f"libgst{plugin}.dylib"
        shutil.copyfile(origin, copy)
        queue.append((copy, origin))
    done = []
    while queue:
        copy, origin = queue.pop()
        copy.chmod(0o755)
        changes = []
        for asked in needs(origin):
            file = real(asked, origin)
            if file is None or file == origin:
                continue
            if GPL.search(file.name):
                sys.exit(f"{origin.name} asks for {file.name}, which is under the GPL")
            if origins.setdefault(file.name, file) != file:
                sys.exit(f"two libraries named {file.name}")
            if not (libraries / file.name).exists():
                shutil.copyfile(file, libraries / file.name)
                queue.append((libraries / file.name, file))
            changes += ["-change", asked, f"@executable_path/../Resources/gstreamer/lib/{file.name}"]
        if copy != program:
            changes += ["-id", f"@rpath/{copy.name}"]
        lines = run("otool", "-l", copy).splitlines()
        for i, line in enumerate(lines):
            if "cmd LC_RPATH" in line:
                changes += ["-delete_rpath", lines[i + 2].split("path ", 1)[1].split(" (")[0]]
            if found := re.search(r"\bminos (\d+)\.(\d+)", line):
                system = max(system, (int(found[1]), int(found[2])))
        if changes:
            run("install_name_tool", *changes, copy)
        done.append((copy, origin))

    for copy, _ in done:
        if left := [n for n in needs(copy)[copy != program :] if str(brew) in n]:
            sys.exit(f"{copy.name} still asks Homebrew for {left}")
        # Changing the paths broke the signature, and an unsigned one is not
        # loaded: signed for this machine, until the packager signs it.
        run("codesign", "--force", "--sign", "-", copy)

    # The licences of what was copied, from the folder Homebrew keeps each in.
    kegs = sorted({o.relative_to(brew / "Cellar").parts[:2] for c, o in done if c != program})
    with licences.open("a") as out:
        for keg in kegs:
            texts = [f for f in sorted((brew / "Cellar" / Path(*keg)).iterdir())
                     if f.is_file() and re.match(r"(licen[cs]e|copying|copyright|l?gpl|mit|bsd)\b", f.name, re.I)]
            if not texts:
                sys.exit(f"{keg[0]} ships no licence text")
            for text in texts:
                out.write(f"\n{'=' * 78}\n{keg[0]} {keg[1]}: {text.name}\n{'=' * 78}\n\n")
                out.write(text.read_text(errors="replace"))
    size = sum(c.stat().st_size for c, _ in done if c != program) / 1e6
    print(f"GStreamer inside: {len(done) - 1} files, {size:.0f} MB, macOS {system[0]}.{system[1]} or later")
    return system


macos = dict(config.get("macos", {}))
if gstreamer:
    system = bundle_gstreamer()
    resources.append({"src": str(stage / "gstreamer"), "target": "gstreamer"})
    # Homebrew builds for the system it is on, so the application asks for it.
    asked = tuple(int(n) for n in macos.get("minimumSystemVersion", "0.0").split("."))
    macos["minimumSystemVersion"] = "{}.{}".format(*max(asked, system))

if gstreamer and "entitlements" not in macos:
    # What the hardened runtime refuses and GStreamer uses: orc writes the
    # code that converts pictures as it runs.
    keys = ["com.apple.security.cs.allow-jit"]
    if macos.get("signingIdentity") == "-":
        # With no team in the signature, the program is refused its own
        # libraries too. A Developer ID needs none of this one.
        keys.append("com.apple.security.cs.disable-library-validation")
    macos["entitlements"] = str(stage / "entitlements.plist")
    Path(macos["entitlements"]).write_text(
        '<?xml version="1.0" encoding="UTF-8"?>\n<plist version="1.0"><dict>'
        + "".join(f"<key>{key}</key><true/>" for key in keys)
        + "</dict></plist>\n"
    )

icons = [folder / i for i in config.get("icons", [])]
if sys.platform == "darwin" and len(icons) == 1 and icons[0].suffix == ".png":
    # Every size the system asks for, from the one square of 1024 pixels.
    sizes = stage / "icon.iconset"
    sizes.mkdir()
    for size in 16, 32, 128, 256, 512:
        for pixels, tail in (size, ""), (size * 2, "@2x"):
            run("sips", "-z", pixels, pixels, icons[0], "--out", sizes / f"icon_{size}x{size}{tail}.png")
    icons = [stage / "icon.icns"]
    run("iconutil", "--convert", "icns", sizes, "--output", icons[0])

# The packager reads paths from the stage; they are written from the program's
# folder. Each lands in the application under its own name, or its `target`.
for extra in config.get("resources", []):
    source, place = (extra["src"], extra["target"]) if isinstance(extra, dict) else (extra, Path(extra).name)
    if not (folder / source).exists():
        sys.exit(f"resources: {folder / source} does not exist")
    resources.append({"src": str(folder / source), "target": place})

if sys.platform == "win32":
    # On Windows the application is a folder: the program, and beside it
    # what it carries. It is copied over what the folder holds, file by
    # file, so a person's settings and media beside the program stay.
    app = (ask.out or target / "package") / config["productName"]
    app.mkdir(parents=True, exist_ok=True)
    shutil.copy2(program, app / binary)
    for extra in resources:
        source, place = Path(extra["src"]), app / extra["target"]
        if source.is_dir():
            shutil.copytree(source, place, dirs_exist_ok=True)
        else:
            place.parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(source, place)
    print(app / binary)
    sys.exit()

config |= {
    "name": name,
    "version": package["version"],
    "description": config.get("description", package.get("description", "")),
    "authors": config.get("authors", package.get("authors", [])),
    "binaries": [{"path": binary, "main": True}],
    "binariesDir": str(stage),
    "outDir": str(target / "package"),
    "icons": [str(i) for i in icons],
    "resources": resources,
    "macos": macos,
}
file = stage / "packager.json"
file.write_text(json.dumps(config, indent=2))
if subprocess.run(["cargo", "packager", "--release", "--config", file], cwd=folder).returncode:
    sys.exit(1)
if ask.out:
    app = f"{config['productName']}.app"
    ask.out.mkdir(parents=True, exist_ok=True)
    shutil.rmtree(ask.out / app, ignore_errors=True)
    shutil.copytree(target / "package" / app, ask.out / app, symlinks=True)
    print(ask.out / app)
