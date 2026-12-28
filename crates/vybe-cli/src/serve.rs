//! A folder served to the browser of this machine, while something is made in it.

use std::io::{BufRead, BufReader, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream, UdpSocket};
use std::path::{Component, Path, PathBuf};

use clap::Args;

#[derive(Args)]
pub struct Serve {
    /// Let the network open it too, such as a phone
    #[arg(long)]
    lan: bool,
    /// Where to serve it (default: any free port)
    #[arg(long, default_value_t = 0, value_name = "PORT")]
    port: u16,
    /// Serve it, and open no browser
    #[arg(long)]
    quiet: bool,
}

impl Serve {
    /// Until the person stops it.
    pub fn folder(&self, folder: &Path) -> Result<(), String> {
        let host = if self.lan {
            Ipv4Addr::UNSPECIFIED
        } else {
            Ipv4Addr::LOCALHOST
        };
        let server = TcpListener::bind((host, self.port));
        let server = server.map_err(|e| format!("port {}: {e}", self.port))?;
        let port = server.local_addr().map_err(|e| e.to_string())?.port();
        let here = format!("http://localhost:{port}");
        println!("{here}");
        if self.lan {
            match on_the_network() {
                Some(address) => println!("http://{address}:{port}  on the network"),
                None => println!("this machine is on no network"),
            }
        }
        if !self.quiet && !open(&here) {
            eprintln!("vybe: no browser opened; open the address above");
        }
        for asked in server.incoming().flatten() {
            let folder = folder.to_owned();
            // A browser that goes away in the middle is no fault of the page.
            std::thread::spawn(move || _ = answer(asked, &folder));
        }
        Ok(())
    }
}

fn answer(mut stream: TcpStream, folder: &Path) -> std::io::Result<()> {
    let mut lines = BufReader::new(stream.try_clone()?).lines();
    let first = lines.next().transpose()?.unwrap_or_default();
    // The rest of what it asks is read, or the answer would cut it short.
    for line in lines {
        if line?.is_empty() {
            break;
        }
    }
    let mut words = first.split(' ');
    let (verb, path) = (words.next().unwrap_or(""), words.next().unwrap_or("/"));
    let file = within(folder, path).filter(|_| matches!(verb, "GET" | "HEAD"));
    let (status, kind, body) = match file.map(|file| (std::fs::read(&file), file)) {
        Some((Ok(body), file)) => ("200 OK", kind(&file), body),
        _ => ("404 Not Found", "text/plain", b"not here".to_vec()),
    };
    // `no-store`: what was just built, and not what the browser kept.
    write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\n\
         Cache-Control: no-store\r\nConnection: close\r\n\r\n",
        body.len()
    )?;
    if verb != "HEAD" {
        stream.write_all(&body)?;
    }
    stream.flush()
}

/// The file a path of the browser names, never one outside the folder.
fn within(folder: &Path, path: &str) -> Option<PathBuf> {
    let path = path.split(['?', '#']).next()?.trim_start_matches('/');
    let path = Path::new(if path.is_empty() { "index.html" } else { path });
    let plain = |part| matches!(part, Component::Normal(_));
    path.components().all(plain).then(|| folder.join(path))
}

fn kind(file: &Path) -> &'static str {
    match file.extension().and_then(|e| e.to_str()) {
        Some("html") => "text/html; charset=utf-8",
        Some("js") => "text/javascript",
        Some("wasm") => "application/wasm",
        Some("css") => "text/css",
        Some("json") => "application/json",
        Some("png") => "image/png",
        Some("jpg" | "jpeg") => "image/jpeg",
        Some("svg") => "image/svg+xml",
        Some("mp4") => "video/mp4",
        _ => "application/octet-stream",
    }
}

/// The address of this machine on its network. Nothing is sent.
fn on_the_network() -> Option<std::net::IpAddr> {
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
    socket.connect(("192.0.2.1", 9)).ok()?;
    Some(socket.local_addr().ok()?.ip())
}

fn open(address: &str) -> bool {
    use std::process::Command;
    let mut opener = if cfg!(target_os = "macos") {
        Command::new("open")
    } else if cfg!(windows) {
        let mut explorer = Command::new("rundll32");
        explorer.arg("url.dll,FileProtocolHandler");
        explorer
    } else {
        Command::new("xdg-open")
    };
    opener.arg(address).status().is_ok_and(|s| s.success())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_stays_in_the_folder() {
        let folder = Path::new("site");
        assert_eq!(within(folder, "/"), Some(folder.join("index.html")));
        assert_eq!(within(folder, "/a/b.js?x=1"), Some(folder.join("a/b.js")));
        assert_eq!(within(folder, "/../secret"), None);
        assert_eq!(within(folder, "/a/../../secret"), None);
    }
}
