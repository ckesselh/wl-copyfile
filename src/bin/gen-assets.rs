//! Build-time asset generator for wl-copyfile. NOT shipped: package.nix runs
//! this once during the Nix build and then deletes the helper from $out/bin.
//!
//! It is the second consumer of the single source of truth — it pulls the clap
//! command straight out of the library via `Cli::command()`, so the man page and
//! the bash/zsh/fish completions are generated from the exact same definition
//! that produces `wl-copyfile --help` and can never drift from it.
//!
//! Usage:
//!   wl-copyfile-gen-assets <OUT_DIR>
//! Writes into <OUT_DIR>: wl-copyfile.1, wl-copyfile.bash, _wl-copyfile,
//! wl-copyfile.fish.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process;

use clap::CommandFactory;
use clap_complete::{generate_to, Shell};
use clap_mangen::Man;

use wl_copyfile::Cli;

const BIN_NAME: &str = "wl-copyfile";

fn main() {
    let out_dir = match env::args_os().nth(1) {
        Some(dir) => PathBuf::from(dir),
        None => {
            eprintln!("usage: {BIN_NAME}-gen-assets <OUT_DIR>");
            process::exit(2);
        }
    };

    if let Err(e) = generate(&out_dir) {
        eprintln!("{BIN_NAME}-gen-assets: {e}");
        process::exit(1);
    }
}

fn generate(out_dir: &Path) -> std::io::Result<()> {
    fs::create_dir_all(out_dir)?;

    // The single clap::Command, shared with `wl-copyfile --help`.
    let mut cmd = Cli::command();
    cmd.set_bin_name(BIN_NAME);

    // Man page (clap_mangen). Man::new takes the command by value, so clone and
    // keep the original for the completion generators below.
    let mut buffer: Vec<u8> = Vec::new();
    Man::new(cmd.clone()).render(&mut buffer)?;
    fs::write(out_dir.join(format!("{BIN_NAME}.1")), buffer)?;

    // Shell completions (clap_complete).
    for shell in [Shell::Bash, Shell::Zsh, Shell::Fish] {
        generate_to(shell, &mut cmd, BIN_NAME, out_dir)?;
    }

    Ok(())
}
