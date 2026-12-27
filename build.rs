use std::{env, fs, path::PathBuf};

/// Rasterize the two peaks at each shell size with 4x4 subpixel coverage.
fn icon(size: u32) -> Vec<u8> {
    let mut pixels = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            let mut bg = 0;
            let mut fg = 0;
            for sy in 0..4 {
                for sx in 0..4 {
                    let coord = |v: u32| (v as f32 + 0.5) * 8.0 / size as f32;
                    let (u, v) = (coord(x * 4 + sx), coord(y * 4 + sy));
                    let dx = ((u - 16.).abs() - 10.).max(0.);
                    let dy = ((v - 16.).abs() - 10.).max(0.);
                    if dx * dx + dy * dy > 36. {
                        continue;
                    }
                    let x = (u - 3.) * 32. / 26.;
                    let y = (v - 5.5) * 32. / 26.;
                    let left = x >= 14. - (y - 1.) * 14. / 23.
                        && x <= 14. + (y - 1.) * 4. / 7.
                        && x <= 8. + (24. - y) * 10. / 16.;
                    let right = (x - 22.).abs() <= (y - 8.) * 10. / 16.
                        && (x - 22.).abs() >= (y - 19.) * 3. / 5.;
                    if (left || right) && y <= 24. {
                        fg += 1
                    } else {
                        bg += 1
                    }
                }
            }
            let coverage = fg + bg;
            let blend = |a: u32, b: u32| ((a * fg + b * bg) / coverage.max(1)) as u8;
            pixels.extend([
                blend(195, 16),
                blend(250, 19),
                blend(92, 21),
                (coverage * 255 / 16) as u8,
            ]);
        }
    }
    pixels
}

fn main() -> std::io::Result<()> {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=Cargo.toml");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let mut dir = ico::IconDir::new(ico::ResourceType::Icon);
    for size in [16, 20, 24, 32, 40, 48, 64, 96, 128, 256] {
        let pixels = icon(size);
        if size == 64 {
            fs::write(out.join("window.rgba"), &pixels)?;
        }
        let image = ico::IconImage::from_rgba_data(size, size, pixels);
        dir.add_entry(ico::IconDirEntry::encode(&image)?);
    }
    let file = out.join("routezero.ico");
    dir.write(fs::File::create(&file)?)?;
    winresource::WindowsResource::new()
        .set_icon(file.to_str().unwrap())
        .set("ProductName", "RouteZero")
        .set("FileDescription", "RouteZero")
        .set("OriginalFilename", "RouteZero.exe")
        .set("InternalName", "RouteZero")
        .set("CompanyName", "xiRocKyz")
        .compile()
}
