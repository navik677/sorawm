//! sora-cli — send control commands to a running sora instance.
//!
//! Usage: `sora-cli <command> [args...]`, e.g.
//!
//! ```sh
//! sora-cli workspace 2
//! sora-cli focus next
//! sora-cli workspaces
//! sora-cli tags
//! sora-cli layout master
//! sora-cli layout next
//! ```

use std::{
    io::{Read, Write},
    os::unix::net::UnixStream,
    path::PathBuf,
    process::ExitCode,
};

fn socket_path() -> PathBuf {
    let base = std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/tmp"));
    base.join("sora.sock")
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() {
        eprintln!("usage: sora-cli <command> [args...]");
        return ExitCode::FAILURE;
    }
    let request = args.join(" ");
    let Ok(mut stream) = UnixStream::connect(socket_path()) else {
        eprintln!("error: cannot connect to sora (is it running?)");
        return ExitCode::FAILURE;
    };
    if stream.write_all(request.as_bytes()).is_err()
        || stream.write_all(b"\n").is_err()
        || stream.shutdown(std::net::Shutdown::Write).is_err()
    {
        eprintln!("error: failed to send command");
        return ExitCode::FAILURE;
    }
    let mut response = String::new();
    if stream.read_to_string(&mut response).is_err() {
        eprintln!("error: failed to read response");
        return ExitCode::FAILURE;
    }
    println!("{}", response.trim_end());
    if response.starts_with("error") {
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}
