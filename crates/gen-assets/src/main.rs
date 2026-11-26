//! `gen-assets [OUT_DIR]`: writes all placeholder assets to `OUT_DIR` (default `assets/build`),
//! with a `manifest.txt` and, in `preview/`, PNG pictures of what was made.
use murlocgotchi_gen_assets::{canvas::Canvas, generate_all, png};
use std::fmt::Write as _;
use std::fs;
use std::path::PathBuf;

fn main() -> std::io::Result<()> {
    let out_dir = PathBuf::from(std::env::args().nth(1).unwrap_or_else(|| "assets/build".into()));
    let assets = generate_all();
    let mut manifest = String::new();
    let mut total = 0usize;

    for a in &assets {
        let path = out_dir.join(&a.path);
        fs::create_dir_all(path.parent().expect("every asset is in a directory"))?;
        fs::write(&path, &a.bytes)?;
        total += a.bytes.len();
        writeln!(manifest, "{:<24} {:>9} bytes  {}", a.path, a.bytes.len(), a.description).unwrap();

        if let Some(p) = &a.preview {
            // over a gray checkerboard, so transparent areas are visible
            let mut sheet = Canvas::filled(p.w, p.h, [200.0, 200.0, 205.0]);
            for y in 0..p.h {
                for x in 0..p.w {
                    if (x / 8 + y / 8) % 2 == 0 {
                        sheet.rect(x as f32, y as f32, x as f32 + 0.99, y as f32 + 0.99, [165.0, 165.0, 172.0]);
                    }
                }
            }
            sheet.paste(p, 0, 0);
            let png_path = out_dir.join("preview").join(a.path.replace('/', "_")).with_extension("png");
            fs::create_dir_all(png_path.parent().unwrap())?;
            fs::write(png_path, png::encode_rgb(sheet.w, sheet.h, &sheet.to_rgb_over([0.0; 3])))?;
        }
    }
    writeln!(manifest, "\n{} files, {} bytes", assets.len(), total).unwrap();
    fs::write(out_dir.join("manifest.txt"), &manifest)?;
    println!("{} files, {:.1} MB, written to {}", assets.len(), total as f64 / 1e6, out_dir.display());
    Ok(())
}
