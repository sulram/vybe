//! A folder served to the browser of this machine, while something is made in it.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream, UdpSocket};
use std::path::{Component, Path, PathBuf};
use std::time::Duration;

use clap::Args;

#[derive(Args)]
pub struct Serve {
    /// Let the network open it too, such as a phone
    #[arg(long, requires = "web")]
    lan: bool,
    /// Where to serve it (default: any free port)
    #[arg(long, default_value_t = 0, requires = "web", value_name = "PORT")]
    port: u16,
    /// Serve it, and open no browser
    #[arg(long, requires = "web")]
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
    // A browser opens a line and may never speak on it, and no question is this long.
    stream.set_read_timeout(Some(Duration::from_secs(30)))?;
    let mut lines = BufReader::new(stream.try_clone()?.take(1 << 16)).lines();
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
    let path = plain_name(if path.is_empty() { "index.html" } else { path })?;
    let path = Path::new(&path);
    let plain = |part| matches!(part, Component::Normal(_));
    path.components().all(plain).then(|| folder.join(path))
}

/// A name as the disk has it: a browser writes a space as `%20`.
fn plain_name(path: &str) -> Option<String> {
    let mut parts = path.split('%');
    let mut plain = parts.next()?.as_bytes().to_vec();
    for part in parts {
        plain.push(u8::from_str_radix(part.get(..2)?, 16).ok()?);
        plain.extend(part[2..].bytes());
    }
    String::from_utf8(plain).ok()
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
        assert_eq!(within(folder, "/%2e%2e/secret"), None);
        assert_eq!(within(folder, "/..%2Fsecret"), None);
        assert_eq!(within(folder, "/%2Fsecret"), None);
    }

    #[test]
    fn a_name_is_read_as_the_disk_has_it() {
        let folder = Path::new("site");
        let named = Some(folder.join("mão 1.png"));
        assert_eq!(within(folder, "/m%C3%A3o%201.png"), named);
        assert_eq!(within(folder, "/half%2"), None);
    }
}
