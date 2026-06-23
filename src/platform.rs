//! The platform/syscall surface — the *only* module that touches `unsafe` and
//! `libc`. It backgrounds the process the way wl-copy does: fork(2), and the
//! child keeps serving paste requests while the parent returns to the shell.
//!
//! Keeping every `unsafe` call in one small file makes the audit boundary a
//! single grep, and lets the safety reasoning live attached to the functions it
//! justifies rather than scattered through the orchestration code.

use std::fmt::Display;
use std::fs::OpenOptions;
use std::io;
use std::os::fd::AsRawFd;

/// Fork into the background and run `serve` in the child, with stdin/stdout
/// detached, so the parent can return to the shell while the child keeps serving
/// clipboard paste requests. Mirrors wl-copy's daemonization.
///
/// On success the *parent* returns `Ok(())` immediately; the child never returns
/// (it serves, then exits the process). On fork failure the parent returns the
/// OS error.
///
/// # Safety
///
/// This calls `fork(2)`, which duplicates only the calling thread. The child
/// must therefore not depend on any other thread existing. The intended `serve`
/// closure drives an already-prepared `wl_clipboard_rs` selection, and
/// `prepare_copy_multi` spawns no threads, so the process is single-threaded at
/// the fork point and the child's work is sound — this is exactly how
/// wl-clipboard's own `wl-copy` backgrounds itself. Do not pass a `serve` that
/// relies on threads spawned before the fork.
pub(crate) fn fork_into_background<F, E>(serve: F) -> io::Result<()>
where
    F: FnOnce() -> Result<(), E>,
    E: Display,
{
    // SAFETY: see the function's `# Safety` section — the process is
    // single-threaded at this point, so forking and working in the child is OK.
    match unsafe { libc::fork() } {
        -1 => Err(io::Error::last_os_error()),
        0 => {
            // Child.
            detach_stdio();
            match serve() {
                Ok(()) => std::process::exit(0),
                Err(e) => {
                    // stderr is left attached precisely so this surfaces.
                    eprintln!("wl-copyfile: serve: {e}");
                    std::process::exit(1);
                }
            }
        }
        _ => Ok(()), // Parent: the child now owns the selection.
    }
}

/// Redirect stdin and stdout to `/dev/null` in the forked child so the tool does
/// not hang a pipeline (e.g. `wl-copyfile shot.png | cat`). stderr is left
/// attached so `serve` errors can still surface.
///
/// Best-effort: if `/dev/null` cannot be opened, or a `dup2` ultimately fails,
/// the child simply keeps its inherited descriptors rather than aborting —
/// losing the redirect is not worth killing the copy over.
fn detach_stdio() {
    let Ok(dev_null) = OpenOptions::new().read(true).write(true).open("/dev/null") else {
        return;
    };
    let fd = dev_null.as_raw_fd();
    // `dev_null` stays alive until the end of scope, so `fd` is valid for both
    // calls; dup2 makes 0/1 independent copies of it.
    let _ = dup2_retry(fd, libc::STDIN_FILENO);
    let _ = dup2_retry(fd, libc::STDOUT_FILENO);
}

/// `dup2(2)` that retries on `EINTR` and reports any other failure, instead of
/// silently ignoring the return value.
fn dup2_retry(oldfd: i32, newfd: i32) -> io::Result<()> {
    loop {
        // SAFETY: `oldfd` is a valid open descriptor for the duration of the
        // call and `newfd` is a fixed standard descriptor; dup2 has no
        // memory-safety preconditions beyond that.
        let r = unsafe { libc::dup2(oldfd, newfd) };
        if r != -1 {
            return Ok(());
        }
        let err = io::Error::last_os_error();
        if err.raw_os_error() != Some(libc::EINTR) {
            return Err(err);
        }
    }
}
