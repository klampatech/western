//! The asset generator's command line.

use std::error::Error;
use std::path::PathBuf;
use std::process::ExitCode;

use asset_gen::atlas;
use asset_gen::check;
use asset_gen::preview;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().collect();
    match run(&args) {
        Ok(code) => code,
        Err(e) => {
            eprintln!("asset-gen: {e}");
            ExitCode::FAILURE
        }
    }
}

fn run(args: &[String]) -> Result<ExitCode, Box<dyn Error>> {
    let command = args.get(1).map(String::as_str).unwrap_or("help");

    match command {
        "build" => build(args),
        "check" => check_only(),
        "help" | "--help" | "-h" => {
            print_help();
            Ok(ExitCode::SUCCESS)
        }
        other => {
            eprintln!("asset-gen: unknown command '{other}'");
            print_help();
            Ok(ExitCode::FAILURE)
        }
    }
}

fn print_help() {
    println!(
        "\
asset-gen — the western asset generator

USAGE:
    asset-gen build [--out DIR]   Generate the atlas, manifest and review sheet
    asset-gen check                Run the art-direction rules and report

OPTIONS:
    --out DIR    Where to write the atlas and manifest
                 (default: assets/textures)

The review sheet is always written to <out>/../preview/atlas.html.
"
    );
}

/// Where the assets go.
fn out_dir(args: &[String]) -> PathBuf {
    let mut out = PathBuf::from("assets/textures");
    let mut i = 2;
    while i < args.len() {
        if args[i] == "--out" && i + 1 < args.len() {
            out = PathBuf::from(&args[i + 1]);
            i += 2;
        } else {
            i += 1;
        }
    }
    out
}

/// Build the atlas, the manifest and the review sheet.
fn build(args: &[String]) -> Result<ExitCode, Box<dyn Error>> {
    let out = out_dir(args);
    let atlas = atlas::build();

    let png_path = out.join("atlas.png");
    let manifest_path = out.join("atlas.json");
    atlas::write_png(&atlas, &png_path)?;
    std::fs::write(&manifest_path, atlas::manifest(&atlas))?;

    // The review sheet lives next door, so a human opening it finds the
    // atlas without having to know the path.
    let preview_dir = out
        .parent()
        .map(|p| p.join("preview"))
        .unwrap_or_else(|| PathBuf::from("assets/preview"));
    let sheet_path = preview_dir.join("atlas.html");
    let relative = relative_path(&preview_dir, &png_path);
    preview::write_html(&atlas, &relative, &sheet_path)?;

    println!(
        "atlas:    {} ({} materials, {}x{})",
        png_path.display(),
        atlas.tiles.len(),
        atlas.width,
        atlas.height
    );
    println!("manifest: {}", manifest_path.display());
    println!("review sheet: {}", sheet_path.display());

    let checks = check::run(&atlas);
    let failed: Vec<&check::Check> = checks.iter().filter(|c| !c.passed).collect();
    if failed.is_empty() {
        println!("rules:    {} checks, all pass", checks.len());
        Ok(ExitCode::SUCCESS)
    } else {
        for c in &failed {
            eprintln!("rule broken — {} / {}: {}", c.material, c.rule, c.detail);
        }
        Ok(ExitCode::FAILURE)
    }
}

/// Run the rules without writing anything.
fn check_only() -> Result<ExitCode, Box<dyn Error>> {
    let atlas = atlas::build();
    let checks = check::run(&atlas);
    let failed = checks.iter().filter(|c| !c.passed).count();

    for c in &checks {
        let mark = if c.passed { "pass" } else { "FAIL" };
        println!("{mark}  {:<18} {:<40} {}", c.material, c.rule, c.detail);
    }

    if failed == 0 {
        println!("\n{} checks, all pass", checks.len());
        Ok(ExitCode::SUCCESS)
    } else {
        eprintln!("\n{} of {} checks failed", failed, checks.len());
        Ok(ExitCode::FAILURE)
    }
}

/// The path of `target` relative to `base`, for use in the review sheet.
fn relative_path(base: &std::path::Path, target: &std::path::Path) -> String {
    let base_parts: Vec<_> = base.components().collect();
    let target_parts: Vec<_> = target.components().collect();

    let shared = base_parts
        .iter()
        .zip(target_parts.iter())
        .take_while(|(a, b)| a == b)
        .count();

    let mut path = String::new();
    for _ in shared..base_parts.len() {
        path.push_str("../");
    }
    for part in &target_parts[shared..] {
        path.push_str(&part.as_os_str().to_string_lossy());
        path.push('/');
    }
    // Trailing slash off the file name.
    path.pop();
    path
}
