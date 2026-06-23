use clap::Parser;
use wl_copyfile::{run, Cli};

fn main() {
    if let Err(e) = run(Cli::parse()) {
        eprintln!("wl-copyfile: {e}");
        std::process::exit(1);
    }
}
