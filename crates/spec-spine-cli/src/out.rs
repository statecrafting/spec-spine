//! Stdout writes that survive a closed reader (spec 032).
//!
//! `println!` unwraps its write, so a reader that stops early made the process
//! panic: `spec-spine registry list --json | head` exited **101**, outside the
//! documented `0`/`1`/`2`/`3` contract, with a backtrace on stderr. Piping into
//! `head`, `less` or `grep -q` is ordinary use, not an error.
//!
//! Every stdout write in the CLI goes through [`line`]. Stderr keeps using
//! `eprintln!`: diagnostics are small, and a broken stderr has nowhere left to
//! report itself anyway.

use std::fmt::Arguments;
use std::io::{self, Write};

use spec_spine_types::{Error, Verdict};

/// What a stdout write means for the process.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Outcome {
    /// Written.
    Wrote,
    /// The reader went away: `head` had enough, a pager was quit. The consumer
    /// got what it asked for, so this is a normal end, not a failure.
    ReaderGone,
    /// A genuine I/O failure (a full disk, a closed descriptor).
    Failed,
}

/// Classify a write result. Split out from [`line`] so the policy is testable
/// without arranging a real broken pipe.
pub(crate) fn classify(res: &io::Result<()>) -> Outcome {
    match res {
        Ok(()) => Outcome::Wrote,
        Err(e) if e.kind() == io::ErrorKind::BrokenPipe => Outcome::ReaderGone,
        Err(_) => Outcome::Failed,
    }
}

/// Write one line to stdout, ending the process cleanly if the reader is gone.
///
/// Exits `0` on a closed pipe: the reader chose to stop, and the shell
/// convention is that `producer | head` succeeds. Exits `4` on a real I/O
/// failure, the code [`Error::exit_code`] gives I/O (spec 245 §3.3).
pub(crate) fn line(args: Arguments<'_>) {
    let stdout = io::stdout();
    let mut handle = stdout.lock();
    finish(writeln!(handle, "{args}"));
}

/// Write a pre-formatted block to stdout verbatim, adding no newline.
///
/// The rendered projections (`index render`, `index coverage`) build their
/// whole output as a single string that already ends in a newline, so they need
/// a write that does not append a second one. Same classification as [`line`].
pub(crate) fn block(args: Arguments<'_>) {
    let stdout = io::stdout();
    let mut handle = stdout.lock();
    finish(write!(handle, "{args}").and_then(|()| handle.flush()));
}

/// Write a machine-readable verdict envelope (spec 034) to stdout.
///
/// Canonical JSON already ends in a newline, so this goes through [`block`]:
/// the envelope survives a reader that closes early exactly as every other
/// stdout write does, and `spec-spine couple --json | head` exits `0`.
pub(crate) fn verdict(v: &Verdict) -> Result<(), Error> {
    block(format_args!("{}", v.to_canonical_json()?));
    Ok(())
}

/// The status an unfinished write ends the process with, or `None` to go on.
fn exit_status(outcome: &Outcome) -> Option<u8> {
    match outcome {
        Outcome::Wrote => None,
        Outcome::ReaderGone => Some(0),
        Outcome::Failed => Some(Error::Io(String::new()).exit_code()),
    }
}

/// Apply [`classify`]'s verdict to the process. Shared by both entry points so
/// the policy exists once.
fn finish(res: io::Result<()>) {
    let outcome = classify(&res);
    if let (Outcome::Failed, Err(e)) = (&outcome, &res) {
        eprintln!("spec-spine: cannot write to stdout: {e}");
    }
    if let Some(status) = exit_status(&outcome) {
        std::process::exit(i32::from(status));
    }
}

#[cfg(test)]
mod tests {
    use super::{Outcome, classify, exit_status};
    use std::io::{self, ErrorKind};

    #[test]
    fn ok_is_wrote() {
        assert_eq!(classify(&Ok(())), Outcome::Wrote);
    }

    #[test]
    fn broken_pipe_is_reader_gone() {
        let e = io::Error::new(ErrorKind::BrokenPipe, "closed");
        assert_eq!(classify(&Err(e)), Outcome::ReaderGone);
    }

    #[test]
    fn other_io_errors_are_failures() {
        for kind in [ErrorKind::PermissionDenied, ErrorKind::WriteZero] {
            let e = io::Error::new(kind, "x");
            assert_eq!(classify(&Err(e)), Outcome::Failed, "{kind:?}");
        }
    }

    /// Spec 245 §3.3: a failed write is I/O, which is 4; a closed reader is 0.
    #[test]
    fn a_failed_write_exits_four() {
        assert_eq!(exit_status(&Outcome::Failed), Some(4));
        assert_eq!(exit_status(&Outcome::ReaderGone), Some(0));
        assert_eq!(exit_status(&Outcome::Wrote), None);
    }
}
