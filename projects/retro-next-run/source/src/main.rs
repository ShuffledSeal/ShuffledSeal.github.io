use retro_next_core::{CoreError, Result};
use std::fs;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::Command;

const HELP: &str = "Retro Next Run native launcher\n\n\
Usage: retro-next-run [--dist DIRECTORY] [--port PORT] [--open]\n\n\
Serves the production UI and Rust/WASM engine on 127.0.0.1 (loopback only).\n\
  --dist DIRECTORY  Static site built by tools/build_web.sh (default: ./dist)\n\
  --port PORT       Loopback TCP port; 0 selects a free port (default: 8000)\n\
  --open            Open the served URL in the default browser\n\
  -h, --help        Show this help\n\n\
Build first: tools/build_web.sh\n\
Example:     target/release/retro-next-run --dist dist --open\n";

struct Config {
    dist: PathBuf,
    port: u16,
    open: bool,
}

fn argument_value(args: &[String], index: &mut usize, flag: &str) -> Result<String> {
    *index += 1;
    args.get(*index)
        .cloned()
        .ok_or_else(|| CoreError::new(format!("{flag} requires a value")))
}

fn config() -> Result<Option<Config>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut config = Config {
        dist: PathBuf::from("dist"),
        port: 8000,
        open: false,
    };
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--dist" => config.dist = PathBuf::from(argument_value(&args, &mut index, "--dist")?),
            "--port" => {
                config.port = argument_value(&args, &mut index, "--port")?
                    .parse()
                    .map_err(|_| CoreError::new("--port must be an integer from 0 to 65535"))?;
            }
            "--open" => config.open = true,
            "-h" | "--help" => {
                print!("{HELP}");
                return Ok(None);
            }
            flag => {
                return Err(CoreError::new(format!(
                    "unknown argument {flag}; use --help for supported commands"
                )))
            }
        }
        index += 1;
    }
    Ok(Some(config))
}

fn content_type(path: &Path) -> &'static str {
    match path.extension().and_then(|value| value.to_str()) {
        Some("html") => "text/html; charset=utf-8",
        Some("css") => "text/css; charset=utf-8",
        Some("js") => "text/javascript; charset=utf-8",
        Some("json") => "application/json; charset=utf-8",
        Some("wasm") => "application/wasm",
        Some("svg") => "image/svg+xml",
        Some("png") => "image/png",
        Some("webp") => "image/webp",
        Some("woff2") => "font/woff2",
        _ => "application/octet-stream",
    }
}

fn percent_decode(path: &str) -> Option<String> {
    let bytes = path.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' {
            let hex = bytes.get(index + 1..index + 3)?;
            let text = std::str::from_utf8(hex).ok()?;
            decoded.push(u8::from_str_radix(text, 16).ok()?);
            index += 3;
        } else {
            decoded.push(bytes[index]);
            index += 1;
        }
    }
    String::from_utf8(decoded).ok()
}

fn resolve_request(root: &Path, request_target: &str) -> Option<PathBuf> {
    let raw_path = request_target.split(['?', '#']).next()?;
    let decoded = percent_decode(raw_path)?;
    if !decoded.starts_with('/') || decoded.contains(['\\', '\0']) {
        return None;
    }
    let relative = decoded.trim_start_matches('/');
    let relative = if relative.is_empty() {
        "index.html"
    } else {
        relative
    };
    if relative
        .split('/')
        .any(|segment| segment.is_empty() || segment == "." || segment == "..")
    {
        return None;
    }
    let path = root.join(relative).canonicalize().ok()?;
    (path.starts_with(root) && path.is_file()).then_some(path)
}

fn write_response(
    stream: &mut TcpStream,
    status: &str,
    body: &[u8],
    content_type: &str,
    head_only: bool,
) -> std::io::Result<()> {
    let headers = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nCache-Control: no-cache\r\nX-Content-Type-Options: nosniff\r\nReferrer-Policy: no-referrer\r\nConnection: close\r\n\r\n",
        body.len()
    );
    stream.write_all(headers.as_bytes())?;
    if !head_only {
        stream.write_all(body)?;
    }
    stream.flush()
}

fn read_request(stream: &mut TcpStream) -> std::io::Result<Option<(String, String)>> {
    let mut request = Vec::new();
    let mut buffer = [0_u8; 2048];
    while request.len() < 16 * 1024 {
        let count = stream.read(&mut buffer)?;
        if count == 0 {
            break;
        }
        request.extend_from_slice(&buffer[..count]);
        if request.windows(4).any(|window| window == b"\r\n\r\n") {
            break;
        }
    }
    if request.len() >= 16 * 1024 {
        return Ok(None);
    }
    let request = String::from_utf8(request).map_err(|_| {
        std::io::Error::new(std::io::ErrorKind::InvalidData, "request is not UTF-8")
    })?;
    let mut fields = request
        .lines()
        .next()
        .unwrap_or_default()
        .split_whitespace();
    let method = fields.next().unwrap_or_default().to_owned();
    let target = fields.next().unwrap_or_default().to_owned();
    if method.is_empty() || target.is_empty() {
        return Ok(None);
    }
    Ok(Some((method, target)))
}

fn serve_connection(mut stream: TcpStream, root: &Path) {
    let request = read_request(&mut stream).unwrap_or(None);
    let Some((method, target)) = request else {
        let _ = write_response(
            &mut stream,
            "400 Bad Request",
            b"Bad request\n",
            "text/plain; charset=utf-8",
            false,
        );
        return;
    };
    if method != "GET" && method != "HEAD" {
        let _ = write_response(
            &mut stream,
            "405 Method Not Allowed",
            b"Only GET and HEAD are supported\n",
            "text/plain; charset=utf-8",
            method == "HEAD",
        );
        return;
    }
    match resolve_request(root, &target)
        .and_then(|path| fs::read(&path).ok().map(|body| (path, body)))
    {
        Some((path, body)) => {
            let _ = write_response(
                &mut stream,
                "200 OK",
                &body,
                content_type(&path),
                method == "HEAD",
            );
        }
        None => {
            let _ = write_response(
                &mut stream,
                "404 Not Found",
                b"Not found\n",
                "text/plain; charset=utf-8",
                method == "HEAD",
            );
        }
    }
}

fn open_browser(url: &str) {
    let result = if cfg!(target_os = "macos") {
        Command::new("open").arg(url).spawn()
    } else if cfg!(target_os = "windows") {
        Command::new("cmd").args(["/C", "start", "", url]).spawn()
    } else {
        Command::new("xdg-open").arg(url).spawn()
    };
    if let Err(error) = result {
        eprintln!("Could not open the default browser ({error}); open {url} manually.");
    }
}

fn run() -> Result<()> {
    let Some(config) = config()? else {
        return Ok(());
    };
    let root = config.dist.canonicalize().map_err(|error| {
        CoreError::new(format!(
            "cannot open static site {}: {error}; run tools/build_web.sh first or pass --dist",
            config.dist.display()
        ))
    })?;
    if !root.join("index.html").is_file()
        || !root.join("assets/engine/retro_engine_v2_bg.wasm").is_file()
    {
        return Err(CoreError::new(
            "--dist must contain a production build with its current WASM engine",
        ));
    }
    let listener = TcpListener::bind(("127.0.0.1", config.port)).map_err(|error| {
        CoreError::new(format!("cannot bind 127.0.0.1:{}: {error}", config.port))
    })?;
    let port = listener
        .local_addr()
        .map_err(|error| CoreError::new(format!("cannot read local server address: {error}")))?
        .port();
    let url = format!("http://127.0.0.1:{port}/");
    println!("Retro Next Run: {url}");
    println!("Loopback only; press Ctrl-C to stop.");
    std::io::stdout()
        .flush()
        .map_err(|error| CoreError::new(format!("cannot write server address: {error}")))?;
    if config.open {
        open_browser(&url);
    }
    for connection in listener.incoming() {
        match connection {
            Ok(stream) => {
                let root = root.clone();
                std::thread::spawn(move || serve_connection(stream, &root));
            }
            Err(error) => eprintln!("Connection failed: {error}"),
        }
    }
    Ok(())
}

fn main() -> std::process::ExitCode {
    match run() {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("retro-next-run: {error}");
            std::process::ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn request_paths_are_decoded_and_contained() {
        let root = std::env::current_dir().unwrap().canonicalize().unwrap();
        assert_eq!(
            resolve_request(&root, "/Cargo.toml?work=advance-wars"),
            Some(root.join("Cargo.toml"))
        );
        assert_eq!(
            resolve_request(&root, "/%43argo.toml"),
            Some(root.join("Cargo.toml"))
        );
        assert!(resolve_request(&root, "/../Cargo.toml").is_none());
        assert!(resolve_request(&root, "/%2e%2e/Cargo.toml").is_none());
        assert!(resolve_request(&root, "https://example.com").is_none());
    }

    #[test]
    fn wasm_mime_type_is_explicit() {
        assert_eq!(content_type(Path::new("engine.wasm")), "application/wasm");
        assert!(content_type(Path::new("app.js")).starts_with("text/javascript"));
    }
}
