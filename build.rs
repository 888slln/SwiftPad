use std::{env, fs, path::PathBuf, process::Command};
fn inside(p: &[(f32, f32)], x: f32, y: f32) -> bool {
    let mut hit = false;
    let mut a = p[p.len() - 1];
    for &b in p {
        if (a.1 > y) != (b.1 > y) && x < (b.0 - a.0) * (y - a.1) / (b.1 - a.1) + a.0 {
            hit = !hit
        }
        a = b;
    }
    hit
}
fn pixel(x: f32, y: f32) -> [u8; 4] {
    let rx = (x - 0.5).abs() - 0.26;
    let ry = (y - 0.5).abs() - 0.26;
    if rx.max(0.).powi(2) + ry.max(0.).powi(2) > 0.235f32.powi(2) {
        return [0; 4];
    }
    let t = (x + y) * 0.5;
    let mut c = [(171. - 91. * t) as u8, (146. - 96. * t) as u8, 249, 255];
    if inside(
        &[
            (21., 54.),
            (38., 21.),
            (84., 21.),
            (76., 36.),
            (47., 36.),
            (44., 42.),
            (73., 42.),
            (65., 56.),
            (21., 56.),
        ],
        x * 100.,
        y * 100.,
    ) {
        c = [255, 255, 255, 255];
    }
    if inside(
        &[
            (59., 42.),
            (78., 42.),
            (59., 79.),
            (14., 79.),
            (22., 64.),
            (50., 64.),
            (54., 56.),
            (51., 56.),
        ],
        x * 100.,
        y * 100.,
    ) {
        c = [217, 210, 255, 255];
    }
    c
}
/// A sheet of paper with a folded corner and lines of text, for text files.
/// Measured in whole pixels so the small sizes stay sharp.
fn paper(x: f32, y: f32, size: f32) -> [u8; 4] {
    let at = |v: f32| (v * size).round();
    let edge = at(1. / 48.).max(1.);
    let (left, top) = (at(0.14), at(0.05));
    let (right, bottom) = (size - left, size - top);
    let fold = at(0.25);
    let (px, py) = (x * size, y * size);
    // The badge sits on the lower right corner once there is room for it.
    if size >= 40. {
        let badge = at(0.46);
        let (bx, by) = (size - badge - at(0.02), size - badge - at(0.01));
        let c = pixel((px - bx) / badge, (py - by) / badge);
        if c[3] != 0 {
            return c;
        }
    }
    // How far inside the sheet this point is.
    let corner = (right - px) + (py - top) - fold;
    let inside = (px - left)
        .min(right - px)
        .min(py - top)
        .min(bottom - py)
        .min(corner * 0.7071);
    if inside < 0. {
        return [0; 4];
    }
    if inside < edge {
        return [126, 116, 176, 255];
    }
    if px > right - fold && py < top + fold {
        return if px < right - fold + edge || py > top + fold - edge {
            [126, 116, 176, 255]
        } else {
            [214, 206, 252, 255]
        };
    }
    let thick = at(0.0625).max(1.);
    let gap = at(0.135).max(2.);
    let start = top + fold + at(0.06).max(1.);
    let margin = left + edge + at(0.09).max(1.);
    let row = ((py - start) / gap).floor();
    let end = right - edge - at(0.09).max(1.) - if row == 3. { at(0.2) } else { 0. };
    let last = if size >= 40. { 3. } else { 4. };
    if (0. ..=last).contains(&row)
        && py - start - row * gap < thick
        && start + row * gap + thick < bottom - edge
        && px >= margin
        && px < end
    {
        return [112, 88, 224, 255];
    }
    [255, 255, 255, 255]
}
/// Draw an icon at each size and pack them into one file.
fn icon(sizes: &[u32], draw: impl Fn(f32, f32, f32) -> [u8; 4]) -> Vec<u8> {
    let mut ico = vec![0, 0, 1, 0, sizes.len() as u8, 0];
    let mut icons = Vec::new();
    for &n in sizes {
        let mut data = vec![];
        for a in [40, n, n * 2, 0x00200001, 0, n * n * 4, 0, 0, 0, 0] {
            data.extend(a.to_le_bytes());
        }
        for y in (0..n).rev() {
            for x in 0..n {
                let mut sum = [0u32; 4];
                for sy in 0..4 {
                    for sx in 0..4 {
                        let c = draw(
                            (x as f32 + (sx as f32 + 0.5) / 4.) / n as f32,
                            (y as f32 + (sy as f32 + 0.5) / 4.) / n as f32,
                            n as f32,
                        );
                        for i in 0..4 {
                            sum[i] += c[i] as u32 * (c[3] != 0) as u32
                        }
                    }
                }
                let samples = (sum[3] / 255).max(1);
                data.extend([
                    (sum[2] / samples) as u8,
                    (sum[1] / samples) as u8,
                    (sum[0] / samples) as u8,
                    (sum[3] / 16) as u8,
                ]);
            }
        }
        data.resize(data.len() + (n.div_ceil(32) * 4 * n) as usize, 0);
        ico.extend([n as u8, n as u8, 0, 0, 1, 0, 32, 0]);
        ico.extend((data.len() as u32).to_le_bytes());
        ico.extend(((6 + 16 * sizes.len() + icons.len()) as u32).to_le_bytes());
        icons.extend(data);
    }
    ico.extend(icons);
    ico
}
fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    let dir = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let app = icon(&[16, 24, 32, 48, 64, 128], |x, y, _| pixel(x, y));
    fs::write(dir.join("app.ico"), app).unwrap();
    let text = icon(&[16, 20, 24, 32, 40, 48, 64, 128], paper);
    fs::write(dir.join("text.ico"), text).unwrap();
    let version = env::var("CARGO_PKG_VERSION").unwrap();
    let setup = env::var_os("CARGO_FEATURE_SETUP").is_some();
    let arm = env::var("CARGO_CFG_TARGET_ARCH").unwrap() == "aarch64";
    let (about, file) = if setup {
        println!("cargo:rerun-if-changed=target/setup/files.bin");
        let file = if arm {
            "SwiftPad-Setup-arm64.exe"
        } else {
            "SwiftPad-Setup-x64.exe"
        };
        ("SwiftPad Setup", file)
    } else {
        ("SwiftPad", "SwiftPad.exe")
    };
    let details = [
        ("CompanyName", "SwiftPad"),
        ("FileDescription", about),
        ("FileVersion", &version),
        ("InternalName", about),
        ("LegalCopyright", "Copyright (c) 2026 888slln. MIT License."),
        ("OriginalFilename", file),
        ("ProductName", "SwiftPad"),
        ("ProductVersion", &version),
    ]
    .map(|(k, v)| format!("VALUE \"{k}\", \"{v}\"\n"))
    .concat();
    // Plugins expect the modern look of Windows. SwiftPad itself doesn't need it, so
    // this only counts while a plugin runs.
    let look = r#"<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
<dependency><dependentAssembly><assemblyIdentity type="win32" name="Microsoft.Windows.Common-Controls" version="6.0.0.0" processorArchitecture="amd64" publicKeyToken="6595b64144ccf1df" language="*"/></dependentAssembly></dependency>
</assembly>
"#
    .replace("amd64", if arm { "arm64" } else { "amd64" });
    fs::write(dir.join("plugins.manifest"), look).unwrap();
    let extra = if setup {
        ""
    } else {
        "2 24 \"plugins.manifest\"\n"
    };
    let number = version.replace('.', ",") + ",0";
    let rc = format!(
        "1 ICON \"app.ico\"\n2 ICON \"text.ico\"\n{extra}1 VERSIONINFO\nFILEVERSION {number}\nPRODUCTVERSION {number}\n\
         FILEOS 0x40004\nFILETYPE 1\nBEGIN\nBLOCK \"StringFileInfo\"\nBEGIN\n\
         BLOCK \"040904B0\"\nBEGIN\n{details}END\nEND\n\
         BLOCK \"VarFileInfo\"\nBEGIN\nVALUE \"Translation\", 0x409, 1200\nEND\nEND\n"
    );
    fs::write(dir.join("app.rc"), rc).unwrap();
    let msvc = env::var("CARGO_CFG_TARGET_ENV").unwrap() == "msvc";
    let mut command = Command::new(if msvc {
        "rc.exe"
    } else if arm {
        "aarch64-w64-mingw32-windres.exe"
    } else {
        "windres.exe"
    });
    let name = if msvc {
        command.args(["/nologo", "/foapp.res", "app.rc"]);
        "app.res"
    } else {
        command.args(["-i", "app.rc", "-o", "app.o", "-O", "coff"]);
        "app.o"
    };
    if command
        .current_dir(&dir)
        .status()
        .is_ok_and(|v| v.success())
    {
        println!("cargo:rustc-link-arg={}", dir.join(name).display());
    } else {
        println!("cargo:warning=Icon resource compiler unavailable");
    }
}
