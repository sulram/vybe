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
import os
import re
import shutil
import struct
import subprocess
import sys
import tomllib
from pathlib import Path

# What plays H.264, HEVC, AAC and ProRes from MP4 and MOV, with the system's
# own decoders where it has them. Another format may ask for one more.
PLUGINS = """
app audioconvert audioparsers audioresample autodetect coreelements deinterlace
isomp4 playback typefindfunctions videoconvertscale videofilter videoparsersbad
volume
""".split()
SYSTEM_PLUGINS = {
    # VideoToolbox and AudioToolbox decode everything. `libav` stays out:
    # Homebrew's brings ffmpeg, x264 and x265, under the GPL.
    "darwin": ["applemedia", "osxaudio"],
    # Direct3D 11 decodes the video; `libav`, of an ffmpeg under the LGPL in
    # GStreamer's own build, decodes AAC and ProRes, which Windows does not.
    "win32": ["d3d11", "wasapi2", "libav"],
}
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


def imports(file, delayed=True):
    """The libraries a Windows program or library asks for, by name: its
    import table and, unless told not to, its delayed one."""
    data = Path(file).read_bytes()
    pe = struct.unpack_from("<I", data, 0x3C)[0]
    count, optional_size = struct.unpack_from("<2xH12xH", data, pe + 4)
    optional = pe + 24
    directories = optional + (112 if struct.unpack_from("<H", data, optional)[0] == 0x20B else 96)
    sections = [struct.unpack_from("<8xIIII", data, optional + optional_size + 40 * i) for i in range(count)]

    def offset(rva):
        for size, address, raw_size, raw in sections:
            if address <= rva < address + max(size, raw_size):
                return rva - address + raw
        sys.exit(f"{file}: an address outside its sections")

    names = []
    # The import directory, of entries of 20 bytes with the name at 12; the
    # delayed one, of 32 with the name at 4.
    for directory, step, at_name in [(1, 20, 12), (13, 32, 4)][: 1 + delayed]:
        rva = struct.unpack_from("<I", data, directories + 8 * directory)[0]
        at = offset(rva) if rva else None
        while at is not None and any(data[at : at + step]):
            start = offset(struct.unpack_from("<I", data, at + at_name)[0])
            names.append(data[start : data.index(b"\0", start)].decode())
            at += step
    return names


# The runtime of Visual C++, which the program and GStreamer ask for and a
# fresh Windows lacks: Microsoft lets an application carry it beside itself.
RUNTIME = re.compile(r"(vcruntime140(_1)?|msvcp140(_\w+)?|concrt140)\.dll", re.I)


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


def gstreamer_root():
    """Where GStreamer's own installer for Windows put it, for this user or
    for all, or None."""
    places = [
        os.environ.get("GSTREAMER_1_0_ROOT_MSVC_X86_64"),
        Path(os.environ.get("LOCALAPPDATA", "")) / "Programs/gstreamer/1.0/msvc_x86_64",
        Path(os.environ.get("ProgramFiles", "")) / "gstreamer/1.0/msvc_x86_64",
        "C:/gstreamer/1.0/msvc_x86_64",
    ]
    return next((Path(p) for p in places if p and (Path(p) / "bin/gstreamer-1.0-0.dll").exists()), None)


build = dict(os.environ)
root = gstreamer_root() if sys.platform == "win32" else None
if root:
    # The build finds GStreamer through its pkg-config, which the installer
    # carries, and the program finds its libraries on the path.
    build["PATH"] = f"{root / 'bin'}{os.pathsep}{build.get('PATH', '')}"
    build["PKG_CONFIG_PATH"] = str(root / "lib/pkgconfig")
if gstreamer and sys.platform == "win32" and not root:
    sys.exit("GStreamer is not installed: winget install gstreamerproject.gstreamer, or pass --no-gstreamer")

target = Path(
    json.loads(run("cargo", "metadata", "--no-deps", "--format-version=1", cwd=folder))["target_directory"]
)
subprocess.run(["cargo", "build", "--release", *flags, "--target-dir", target], cwd=folder, check=True, env=build)
binary = name + (".exe" if sys.platform == "win32" else "")


def libraries_apart():
    """Whether the program's vybe-video points Windows at gstreamer/bin as it
    starts, as its releases after 0.0.5 do. With an older one, or none, the
    libraries go beside the program, where Windows finds them alone."""
    found = json.loads(run("cargo", "metadata", "--format-version=1", *flags, cwd=folder, env=build))["packages"]
    video = [Path(p["manifest_path"]).parent / "src/lib.rs" for p in found if p["name"] == "vybe-video"]
    return any("gstreamer/bin" in source.read_text() for source in video if source.exists())


apart = gstreamer and sys.platform == "win32" and libraries_apart()
if gstreamer and sys.platform == "win32" and not apart:
    print("GStreamer's libraries go beside the program: its vybe-video is from before gstreamer/bin")
if apart:
    # Windows loads what a program asks for before it starts, from beside it
    # or the path. The program is linked again to load GStreamer's libraries
    # at their first use instead, by which time `vybe_video::use_bundled` has
    # pointed the system at gstreamer/bin: they leave the program's side.
    later = [d for d in imports(target / "release" / binary, delayed=False) if (root / "bin" / d).exists()]
    links = [w for d in later for w in ("-C", f"link-arg=/DELAYLOAD:{d}")] + ["-C", "link-arg=delayimp.lib"]
    if later:
        subprocess.run(["cargo", "rustc", "--release", "--bin", name, *flags, "--target-dir", target, "--", *links],
                       cwd=folder, check=True, env=build)
    if left :=[d for d in imports(target / "release" / binary, delayed=False) if (root / "bin" / d).exists()]:
        sys.exit(f"{binary} still asks for {left} as it starts")

# Everything is gathered here: cargo's own copy of the program stays as built.
stage = target / "package" / name
shutil.rmtree(stage, ignore_errors=True)
stage.mkdir(parents=True)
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
    for plugin in PLUGINS + SYSTEM_PLUGINS["darwin"]:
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


# The folder of share/licenses each library comes from, by the start of its
# name: the first that matches.
RECIPES = [
    (r"gst(reamer|base|controller|net)-", "gstreamer-1.0"),
    (r"gst(app|audio|video|pbutils|tag|riff|rtp|rtsp|sdp|fft|allocators|gl)-", "gst-plugins-base-1.0"),
    (r"gst", "gst-plugins-bad-1.0"),
    (r"(glib|gobject|gmodule|gio|gthread)-", "glib"),
    (r"intl-", "proxy-libintl"),
    (r"ffi-", "libffi"),
    (r"pcre2-", "pcre2"),
    (r"z-", "zlib"),
    (r"orc-", "orc"),
    (r"(av|sw)\w+-", "ffmpeg"),
    (r"bz2", "bzip2"),
    (r"iconv", "libiconv"),
]
# The module each plugin comes from, when the installer keeps no folder of
# its own for it: all are under the LGPL, whose text is the core's.
MODULES = {
    "gstreamer-1.0": ["coreelements"],
    "gst-plugins-base-1.0": "app audioconvert audioresample playback typefindfunctions videoconvertscale volume".split(),
    "gst-plugins-good-1.0": "audioparsers autodetect deinterlace isomp4 videofilter".split(),
    "gst-plugins-bad-1.0": "videoparsersbad d3d11 wasapi2".split(),
    "gst-libav-1.0": ["libav"],
}


def gstreamer_licences(copies):
    """Adds to the licences the texts of what was copied, from the folder
    GStreamer's installer keeps each in."""
    kept = root / "share/licenses"
    whose = {}
    for origin in copies:
        if RUNTIME.fullmatch(origin.name):
            continue
        if origin.parent.name == "gstreamer-1.0":
            plugin = origin.stem.removeprefix("gst")
            recipe = next((m for m, ps in MODULES.items() if plugin in ps), None)
        else:
            recipe = next((r for start, r in RECIPES if re.match(start, origin.name, re.I)), None)
        if recipe is None:
            sys.exit(f"{origin.name}: say in RECIPES or MODULES which licence it comes under")
        whose.setdefault(recipe, []).append(origin.name)
    with licences.open("a", encoding="utf-8") as out:
        for recipe, files in sorted(whose.items()):
            texts = sorted((kept / recipe).glob("*")) or sorted((kept / "gstreamer-1.0").glob("LGPL*"))
            if not texts:
                sys.exit(f"{recipe} ships no licence text")
            for text in texts:
                line = "=" * 78
                out.write(f"\n{line}\n{recipe} ({', '.join(sorted(files))}): {text.name}\n{line}\n\n")
                out.write(text.read_text(errors="replace"))


def bundle_gstreamer_windows():
    """Copies GStreamer to the stage: the libraries in gstreamer/bin, or
    beside the program when its vybe-video is older, the plugins in
    gstreamer/plugins, and the runtime of Visual C++ beside the program.
    Returns the copies, by the file each came from."""
    libraries, plugins = stage / ("gstreamer/bin" if apart else ""), stage / "gstreamer/plugins"
    plugins.mkdir(parents=True)
    libraries.mkdir(exist_ok=True)
    queue, copies = [program], {}
    for plugin in PLUGINS + SYSTEM_PLUGINS["win32"]:
        origin = root / f"lib/gstreamer-1.0/gst{plugin}.dll"
        if not origin.exists():
            sys.exit(f"{origin} is not installed")
        copies[origin] = plugins / origin.name
        queue.append(origin)
    system = Path(os.environ.get("SystemRoot", "C:/Windows")) / "System32"
    while queue:
        for asked in imports(queue.pop()):
            origin = root / "bin" / asked
            if not origin.exists():
                origin = system / asked
                if not RUNTIME.fullmatch(asked) or not origin.exists():
                    continue  # the system's own
            if origin in copies:
                continue
            # The runtime is asked for as the program starts; GStreamer's
            # libraries, at their first use.
            copies[origin] = (stage if RUNTIME.fullmatch(asked) else libraries) / origin.name
            queue.append(origin)
    for origin, copy in copies.items():
        name = origin.name.lower()
        if re.match(r"(lib)?(x264|x265|postproc)", name):
            sys.exit(f"{origin.name} is under the GPL")
        # GStreamer's ffmpeg is built under the LGPL; one that is not says
        # so in the configuration each of its libraries carries.
        if re.match(r"(av|sw)\w+-\d+\.dll", name) and re.search(rb"--enable-(gpl|nonfree)", origin.read_bytes()):
            sys.exit(f"{origin.name} is of an ffmpeg built under the GPL")
        shutil.copyfile(origin, copy)
    size = sum(c.stat().st_size for c in copies.values()) / 1e6
    gstreamer_licences(copies)
    print(f"GStreamer inside: {len(copies)} files, {size:.0f} MB")
    return copies


macos = dict(config.get("macos", {}))
if gstreamer and sys.platform == "win32":
    bundle_gstreamer_windows()
elif gstreamer:
    system = bundle_gstreamer()
    resources.append({"src": str(stage / "gstreamer"), "target": "gstreamer"})
    # Homebrew builds for the system it is on, so the application asks for it.
    asked = tuple(int(n) for n in macos.get("minimumSystemVersion", "0.0").split("."))
    macos["minimumSystemVersion"] = "{}.{}".format(*max(asked, system))

if gstreamer and sys.platform == "darwin" and "entitlements" not in macos:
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

# With no icon of its own, the application wears vybe's, as its page does.
icons = [folder / i for i in config.get("icons", [])] or [here.parent / "crates/vybe-cli/src/icon.png"]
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
    # The runtime of Visual C++ the program asks for, which a fresh Windows
    # lacks, goes beside it whether GStreamer does or not.
    system = Path(os.environ.get("SystemRoot", "C:/Windows")) / "System32"
    for asked in imports(program):
        if RUNTIME.fullmatch(asked) and (system / asked).exists() and not (stage / asked).exists():
            shutil.copyfile(system / asked, stage / asked)
    shutil.copytree(stage, app, dirs_exist_ok=True)
    for extra in resources:
        source, place = Path(extra["src"]), app / extra["target"]
        if source.is_dir():
            shutil.copytree(source, place, dirs_exist_ok=True)
        elif not source.is_relative_to(stage):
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
