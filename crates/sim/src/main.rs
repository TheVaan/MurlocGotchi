//! `sim`: the desktop simulator.
//!
//! ```text
//! sim [--out DIR] [--script FILE] [--assets DIR]     run a script, write PNG screenshots
//! sim --window [--assets DIR]                        the SDL window (build with --features window)
//! ```
//! Without `--script` the built-in tour through all screens runs. Without `--assets` the
//! placeholder assets are generated in memory.
use murlocgotchi_sim::{generated_assets, script, Sim};
use murlocgotchi_ui::{Assets, MemAssets};
use std::path::{Path, PathBuf};

#[cfg(feature = "window")]
mod window;

fn usage() -> ! {
    eprintln!("usage: sim [--out DIR] [--script FILE] [--assets DIR | --no-assets] [--window]");
    std::process::exit(2);
}

/// Read every file below `dir` into memory, keyed by its path with `/` (like `bg/a0d.mgi`).
fn load_assets(dir: &Path) -> std::io::Result<MemAssets> {
    fn walk(base: &Path, dir: &Path, out: &mut MemAssets) -> std::io::Result<()> {
        for entry in std::fs::read_dir(dir)? {
            let path = entry?.path();
            if path.is_dir() {
                walk(base, &path, out)?;
            } else if let Ok(rel) = path.strip_prefix(base) {
                let key = rel.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect::<Vec<_>>().join("/");
                if key.ends_with(".mgi") || key.ends_with(".mgs") || key.ends_with(".mgf") || key.ends_with(".mgm") {
                    out.insert(&key, std::fs::read(&path)?);
                }
            }
        }
        Ok(())
    }
    let mut m = MemAssets::new();
    walk(dir, dir, &mut m)?;
    Ok(m)
}

fn main() {
    let mut out = PathBuf::from("assets/shots");
    let mut script_file: Option<PathBuf> = None;
    let mut assets_dir: Option<PathBuf> = None;
    let mut use_window = false;
    let mut no_assets = false;
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--out" => out = args.next().map(PathBuf::from).unwrap_or_else(|| usage()),
            "--script" => script_file = Some(args.next().map(PathBuf::from).unwrap_or_else(|| usage())),
            "--assets" => assets_dir = Some(args.next().map(PathBuf::from).unwrap_or_else(|| usage())),
            "--window" => use_window = true,
            "--no-assets" => no_assets = true,
            _ => usage(),
        }
    }

    let assets: Box<dyn Assets> = if no_assets {
        // what the firmware shows without an SD card: plain stand-ins for every picture
        Box::new(MemAssets::new())
    } else {
        match &assets_dir {
        Some(dir) => match load_assets(dir) {
            Ok(m) if !m.is_empty() => Box::new(m),
            Ok(_) => {
                eprintln!("no asset files in {}", dir.display());
                std::process::exit(1);
            }
            Err(e) => {
                eprintln!("cannot read {}: {e}", dir.display());
                std::process::exit(1);
            }
        },
        None => Box::new(generated_assets()),
        }
    };
    let mut sim = Sim::new(assets);

    if use_window {
        #[cfg(feature = "window")]
        {
            window::run(sim);
            return;
        }
        #[cfg(not(feature = "window"))]
        {
            eprintln!("this build has no window: build with `--features window` (needs libsdl2-dev)");
            std::process::exit(2);
        }
    }

    let text = match &script_file {
        Some(f) => std::fs::read_to_string(f).unwrap_or_else(|e| {
            eprintln!("cannot read {}: {e}", f.display());
            std::process::exit(1);
        }),
        None => script::TOUR.to_string(),
    };
    match script::run(&mut sim, &text, &out) {
        Ok(report) => {
            for line in &sim.log {
                println!("{line}");
            }
            println!("{} screenshots in {}", report.screenshots.len(), out.display());
        }
        Err(e) => {
            eprintln!("script error, {e}");
            std::process::exit(1);
        }
    }
}
