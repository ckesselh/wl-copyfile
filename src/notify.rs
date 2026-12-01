//! The optional desktop notification (`--notify`).
//!
//! Sent through `notify-send` rather than a D-Bus client of our own: the tool
//! stays as small as it is, and a machine without `notify-send` loses only the
//! notification, never the copy.

use std::io;
use std::process::{Command, Stdio};

/// The sound the notification asks for, by its name in the freedesktop sound
/// naming specification. Daemons with sound support play it; a daemon without
/// (mako) can be told to play a sound for notifications of this application.
const SOUND: &str = "message-new-instant";

/// The program that shows the notification. A packager can pin it at build
/// time (the Nix package does); otherwise it is looked up on `PATH`.
const NOTIFY_SEND: &str = match option_env!("WL_COPYFILE_NOTIFY_SEND") {
    Some(path) => path,
    None => "notify-send",
};

/// Show the notification: "Copied to clipboard" with `what`, the description
/// of what was copied. The formats are left out on purpose: they say nothing
/// to the person about to paste. An error (no `notify-send`, no notification daemon)
/// is the caller's to report; the clipboard is already set at this point.
pub(crate) fn send(what: &str) -> io::Result<()> {
    let status = Command::new(NOTIFY_SEND)
        .arg("--app-name=wl-copyfile")
        .arg("--icon=edit-copy")
        .arg(format!("--hint=string:sound-name:{SOUND}"))
        .arg("--")
        .arg("Copied to clipboard")
        .arg(what)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .status()?;
    if status.success() {
        Ok(())
    } else {
        Err(io::Error::other(format!("notify-send: {status}")))
    }
}
