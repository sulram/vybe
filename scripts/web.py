#!/usr/bin/env python3
"""Runs a program in a browser. `cargo web` calls it with what it compiled:

    cargo web -p vybe-egui --example gallery
    cargo web -p vybe-egui --example gallery --release -- --lan
    cargo web -p vybe-egui --example gallery --release -- --out site

It makes the page of the program, serves it on this machine and opens it, until
Ctrl+C. `--lan` lets a phone on the same network open it too; `--out` leaves the
page in a folder, for any server, and serves nothing; `--quiet` opens no browser.

It needs `rustup target add wasm32-unknown-unknown` and `wasm-bindgen`, whose
version is the one of Cargo.lock.
"""
import argparse
import functools
import http.server
import pathlib
import shutil
import socket
import subprocess
import sys
import webbrowser

PAGE = """<!doctype html>
<html lang="en">
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1, viewport-fit=cover">
<title>{name}</title>
<style>
  html, body {{ margin: 0; height: 100%; overflow: hidden; background: #111; }}
  /* The program takes every touch: the page neither scrolls nor zooms. */
  canvas {{ display: block; width: 100%; height: 100%; outline: none; touch-action: none; }}
</style>
<body>
<script type="module">
  import start from "./{name}.js";
  // The loop leaves the first call by an exception, and goes on by the page's frames.
  start().catch((e) => {{
    if (!String(e).includes("Using exceptions for control flow")) throw e;
  }});
</script>
"""


def page(wasm: pathlib.Path, out: pathlib.Path) -> None:
    if not shutil.which("wasm-bindgen"):
        sys.exit("wasm-bindgen is missing: cargo install wasm-bindgen-cli, at the version of Cargo.lock")
    done = subprocess.run(
        ["wasm-bindgen", "--target", "web", "--no-typescript", "--out-dir", out, wasm]
    )
    if done.returncode:
        sys.exit(done.returncode)
    (out / "index.html").write_text(PAGE.format(name=wasm.stem))


class Server(http.server.SimpleHTTPRequestHandler):
    extensions_map = {
        **http.server.SimpleHTTPRequestHandler.extensions_map,
        ".wasm": "application/wasm",
        ".js": "text/javascript",
    }

    def end_headers(self) -> None:
        # What was just compiled, and not what the browser kept.
        self.send_header("Cache-Control", "no-store")
        super().end_headers()

    def log_message(self, *_) -> None:
        pass


def on_the_network() -> str:
    """The address of this machine on its network. Nothing is sent."""
    with socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as s:
        s.connect(("192.0.2.1", 9))
        return s.getsockname()[0]


def main() -> None:
    ask = argparse.ArgumentParser(prog="cargo web … --")
    ask.add_argument("wasm", type=pathlib.Path, help=argparse.SUPPRESS)
    ask.add_argument("--lan", action="store_true", help="let the network open it, as a phone")
    ask.add_argument("--out", type=pathlib.Path, help="leave the page in this folder")
    ask.add_argument("--port", type=int, default=0, help="any free one, unless said")
    ask.add_argument("--quiet", action="store_true", help="open no browser")
    asked = ask.parse_args()

    out = asked.out or asked.wasm.parent / "web" / asked.wasm.stem
    page(asked.wasm, out)
    if asked.out:
        print(out / "index.html")
        return
    serve = functools.partial(Server, directory=out)
    host = "0.0.0.0" if asked.lan else "127.0.0.1"
    with http.server.ThreadingHTTPServer((host, asked.port), serve) as server:
        here = f"http://localhost:{server.server_port}"
        print(here, flush=True)
        if asked.lan:
            print(f"http://{on_the_network()}:{server.server_port}  on the network", flush=True)
        if not asked.quiet:
            webbrowser.open(here)
        try:
            server.serve_forever()
        except KeyboardInterrupt:
            pass


if __name__ == "__main__":
    main()
