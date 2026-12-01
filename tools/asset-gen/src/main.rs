//! The asset generator's command line.

use std::error::Error;
use std::path::PathBuf;
use std::process::ExitCode;

use asset_gen::atlas;
use asset_gen::check;
use asset_gen::materials::MATERIALS;
use asset_gen::preview;
use asset_gen::voxel::{self, AtlasSource, TileRef, TileSet};

use western_core::{Block, BlockId, BlockRegistry};
use western_world::chunk::{CHUNK_SIZE, ChunkPos};
use western_world::terrain::{self, TerrainMaterials, TerrainParams};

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
        "render-terrain" => render_terrain(args),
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
    asset-gen render-terrain       Generate a chunk of terrain and render it

OPTIONS:
    --out DIR    Where to write the atlas and manifest
                 (default: assets/textures)
    --preview DIR  Where to write the terrain render
                 (default: assets/preview)
    --seed N     The world seed
    --chunk X Z  The chunk to render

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

/// Generate a chunk of terrain and render it to a PNG.
///
/// This is the project's answer to "can you replicate it?". The art
/// direction is a set of rules about colour, material and light; the only
/// way to know whether the rules produce a *place* is to generate one and
/// look at it. The render is a software isometric pass over the real chunk
/// data, textured from the real atlas — not a mock-up.
fn render_terrain(args: &[String]) -> Result<ExitCode, Box<dyn Error>> {
    let mut seed: u32 = TerrainParams::default().seed;
    let mut chunk_x = 0i32;
    let mut chunk_z = 0i32;
    let mut preview_dir = PathBuf::from("assets/preview");

    let mut i = 2;
    while i < args.len() {
        match args[i].as_str() {
            "--seed" if i + 1 < args.len() => {
                seed = args[i + 1].parse()?;
                i += 2;
            }
            "--chunk" if i + 2 < args.len() => {
                chunk_x = args[i + 1].parse()?;
                chunk_z = args[i + 2].parse()?;
                i += 3;
            }
            "--preview" if i + 1 < args.len() => {
                preview_dir = PathBuf::from(&args[i + 1]);
                i += 2;
            }
            _ => i += 1,
        }
    }

    // The atlas the terrain will be textured with.
    let atlas = atlas::build();

    // Blocks are registered in the same order as the materials, so a
    // block's id is its material's index. Air is registered first because
    // block id 0 means air everywhere else in the game.
    let mut registry = BlockRegistry::new();
    registry.register(Block::transparent("air"))?;
    let mut ids: Vec<BlockId> = Vec::with_capacity(MATERIALS.len());
    for material in MATERIALS {
        let block = if material.transparent {
            Block::transparent(material.name)
        } else {
            Block::solid(material.name)
        };
        ids.push(registry.register(block)?);
    }

    let block_of = |name: &str| -> BlockId {
        let index = MATERIALS
            .iter()
            .position(|m| m.name == name)
            .expect("the material exists");
        ids[index]
    };

    // Every variant tile, grouped by material.
    let mut variants: Vec<Vec<TileRef>> = vec![Vec::new(); MATERIALS.len()];
    for tile in &atlas.tiles {
        let index = MATERIALS
            .iter()
            .position(|m| m.name == tile.material.name)
            .expect("the material exists");
        variants[index].push(TileRef {
            x: tile.x,
            y: tile.y,
            size: atlas::TILE_SIZE,
        });
    }
    let tiles = TileSet { variants };

    let materials = TerrainMaterials {
        red_rock: block_of("red_rock"),
        cap_rock: block_of("cap_rock"),
        red_rock_pale: block_of("red_rock_pale"),
        red_rock_dark: block_of("red_rock_dark"),
        red_dirt: block_of("red_dirt"),
        sand: block_of("sand"),
        alkali_white: block_of("alkali_white"),
        cracked_stone: block_of("cracked_stone"),
        water: block_of("water"),
        dry_grass: block_of("dry_grass"),
    };

    let params = TerrainParams {
        seed,
        ..TerrainParams::default()
    };
    let pos = ChunkPos::new(chunk_x, chunk_z);

    // A region, not a chunk. A picture of the world should show the world:
    // one chunk's worth is a slab with cliffs all round it, which reads as
    // a slice of cake rather than as a place.
    const FIELD: usize = 44;
    let mut columns = Vec::with_capacity(FIELD * FIELD);
    for fz in 0..FIELD {
        for fx in 0..FIELD {
            let world_x = pos.x * CHUNK_SIZE as i32 + fx as i32 - (FIELD as i32 / 2);
            let world_z = pos.z * CHUNK_SIZE as i32 + fz as i32 - (FIELD as i32 / 2);
            columns.push(terrain::column(world_x, world_z, &params, &materials));
        }
    }

    // Cut the world away below the lowest ground, so the picture is
    // landscape and not a section through the earth's crust.
    let lowest = columns.iter().map(|c| c.height).min().unwrap_or(0);
    let floor_y = lowest - 9;

    let source = AtlasSource {
        pixels: &atlas.pixels,
        width: atlas.width,
    };
    let canvas = voxel::render_field(&columns, FIELD, FIELD, &tiles, &source, floor_y);

    std::fs::create_dir_all(&preview_dir)?;
    let path = preview_dir.join("terrain.png");
    write_canvas(&canvas, &path)?;

    let min_height = columns.iter().map(|c| c.height).min().unwrap_or(0);
    let max_height = columns.iter().map(|c| c.height).max().unwrap_or(0);
    println!(
        "terrain:  chunk ({chunk_x}, {chunk_z}) seed {seed}, {} columns, heights {min_height}..{max_height}",
        columns.len()
    );
    println!(
        "render:  {} ({}x{})",
        path.display(),
        canvas.width,
        canvas.height
    );
    Ok(ExitCode::SUCCESS)
}

/// Write a canvas as a PNG.
fn write_canvas(
    canvas: &asset_gen::voxel::Canvas,
    path: &std::path::Path,
) -> Result<(), Box<dyn Error>> {
    let mut encoder = png::Encoder::new(
        std::fs::File::create(path)?,
        canvas.width as u32,
        canvas.height as u32,
    );
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header()?;
    writer.write_image_data(&canvas.pixels)?;
    writer.finish()?;
    Ok(())
}
