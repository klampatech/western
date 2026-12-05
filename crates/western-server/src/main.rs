//! The server binary.
//!
//! Two modes. The default boots a session and reports what it is, which
//! is the smoke test. `--serve` runs the dev server: it serves the
//! browser client, the atlas and the world over HTTP.

use std::path::PathBuf;

use western_core::Block;
use western_server::Session;
use western_server::serve::{self, Options};

fn main() {
    let args: Vec<String> = std::env::args().collect();

    if args.iter().any(|a| a == "--serve") {
        if let Err(why) = serve::serve(options(&args)) {
            eprintln!("western server: {why}");
            std::process::exit(1);
        }
        return;
    }

    let mut blocks = western_core::BlockRegistry::new();
    blocks
        .register(Block::solid("dirt"))
        .expect("dirt is a fresh registry");
    blocks
        .register(Block::transparent("air"))
        .expect("air is a fresh registry");

    let mut session = Session::new(blocks);
    session.client_connected();

    println!(
        "western server: session up — {} block types, {} client connected, {} Hz",
        session.blocks().len(),
        session.connected_clients(),
        session.tick_rate().ticks_per_second,
    );
}

/// Read the server's options off the command line.
fn options(args: &[String]) -> Options {
    let mut options = Options::default();

    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--addr" if i + 1 < args.len() => {
                options.addr = args[i + 1].clone();
                i += 2;
            }
            "--wasm" if i + 1 < args.len() => {
                options.wasm_path = PathBuf::from(&args[i + 1]);
                i += 2;
            }
            "--glue" if i + 1 < args.len() => {
                options.glue_path = PathBuf::from(&args[i + 1]);
                i += 2;
            }
            "--index" if i + 1 < args.len() => {
                options.index_path = PathBuf::from(&args[i + 1]);
                i += 2;
            }
            "--manifest" if i + 1 < args.len() => {
                options.manifest_path = PathBuf::from(&args[i + 1]);
                i += 2;
            }
            "--atlas" if i + 1 < args.len() => {
                options.atlas_path = PathBuf::from(&args[i + 1]);
                i += 2;
            }
            "--client-profile" if i + 1 < args.len() => {
                let profile = args[i + 1].clone();
                if profile != "release" && profile != "debug" {
                    eprintln!(
                        "western server: --client-profile must be release or debug, not {profile}"
                    );
                    std::process::exit(2);
                }
                options.set_profile(&profile);
                i += 2;
            }
            "--chunk" if i + 2 < args.len() => {
                options.chunk = (
                    args[i + 1].parse().unwrap_or(0),
                    args[i + 2].parse().unwrap_or(0),
                );
                i += 3;
            }
            // Where the world's edits are kept. The world is persisted
            // by default, so the server has to be told to forget.
            "--world" if i + 1 < args.len() => {
                options.world_path = Some(PathBuf::from(&args[i + 1]));
                i += 2;
            }
            "--no-world" => {
                options.world_path = None;
                i += 1;
            }
            // The town is planted by default. This is the control: the
            // same ground with the town taken away.
            "--no-town" => {
                options.town = false;
                i += 1;
            }
            _ => i += 1,
        }
    }

    options
}
