//! Execution (spec 188 section 3.6): the original arguments, working
//! directory, environment and standard streams, plus `SPEC_SPINE_LAUNCHED` and the
//! launch depth (spec 233 section 3.3).

use std::ffi::OsString;
use std::path::Path;
use std::process::Command;

use crate::failure::{Failure, Res};

fn command(engine: &Path, args: &[OsString], depth: u32) -> Command {
    let mut c = Command::new(engine);
    c.args(args)
        .env("SPEC_SPINE_LAUNCHED", crate::VERSION)
        .env(crate::nesting::DEPTH, depth.to_string());
    c
}

/// On Unix the launcher's process is replaced by the engine's (`execve`, the
/// safe `CommandExt::exec`), so the engine's exit status is the invocation's
/// and the streams and signals are the engine's own. Returns only on failure.
#[cfg(unix)]
pub fn run(engine: &Path, args: &[OsString], depth: u32) -> Res<u8> {
    use std::io;
    use std::os::unix::process::CommandExt;
    use std::time::Duration;
    let mut last: Option<io::Error> = None;
    for _ in 0..20 {
        let err = command(engine, args, depth).exec();
        if err.kind() == io::ErrorKind::ExecutableFileBusy {
            last = Some(err);
            std::thread::sleep(Duration::from_millis(25));
        } else {
            last = Some(err);
            break;
        }
    }
    Err(Failure::io(format!(
        "cannot execute {}: {}",
        engine.display(),
        last.map_or_else(String::new, |e| e.to_string())
    )))
}

/// Elsewhere the launcher waits and exits with the engine's status, all of it:
/// a Windows status has 32 bits, and cutting it to 8 would turn 256 into a
/// success. A console interrupt reaches the engine directly, being delivered to
/// the whole process group, and the launcher waits for it rather than dying
/// first.
#[cfg(not(unix))]
pub fn run(engine: &Path, args: &[OsString], depth: u32) -> Res<u8> {
    let status = command(engine, args, depth)
        .status()
        .map_err(|e| Failure::io(format!("cannot execute {}: {e}", engine.display())))?;
    match status.code() {
        Some(code) => std::process::exit(code),
        None => Ok(4),
    }
}
