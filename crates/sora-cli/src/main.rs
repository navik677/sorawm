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
//! sora-cli preset apply gruvbox
//! sora-cli layout next
//! sora-cli keyboard next
//! sora-cli subscribe
//! ```

use std::{
    io::{Read, Write},
    os::unix::{net::UnixStream, process::CommandExt},
    path::PathBuf,
    process::{Command, ExitCode},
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
    if args[0] == "preset" {
        // Files, not the compositor: it only sees that they have changed.
        let program = std::env::current_exe()
            .ok()
            .map(|exe| exe.with_file_name("sora-config"))
            .filter(|path| path.exists())
            .unwrap_or_else(|| PathBuf::from("sora-config"));
        let err = Command::new(program).args(&args).exec();
        eprintln!("error: cannot start sora-config: {err}");
        return ExitCode::FAILURE;
    }
    let request = args.join(" ");
    let subscribe = request.trim() == "subscribe";
    let Ok(mut stream) = UnixStream::connect(socket_path()) else {
        eprintln!("error: cannot connect to sora (is it running?)");
        return ExitCode::FAILURE;
    };
    if stream.write_all(request.as_bytes()).is_err()
        || stream.write_all(b"\n").is_err()
        // Half-closing a subscription would end it.
        || (!subscribe && stream.shutdown(std::net::Shutdown::Write).is_err())
    {
        eprintln!("error: failed to send command");
        return ExitCode::FAILURE;
    }
    if subscribe {
        // Stdout is line-buffered, so every event is passed on at once.
        return match std::io::copy(&mut stream, &mut std::io::stdout()) {
            Ok(_) => ExitCode::SUCCESS,
            Err(_) => ExitCode::FAILURE,
        };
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
