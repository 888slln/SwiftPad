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
fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    let dir = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let mut ico = vec![0, 0, 1, 0, 6, 0];
    let mut icons = Vec::new();
    for n in [16u32, 24, 32, 48, 64, 128] {
        let mut data = vec![];
        for a in [40, n, n * 2, 0x00200001, 0, n * n * 4, 0, 0, 0, 0] {
            data.extend(a.to_le_bytes());
        }
        for y in (0..n).rev() {
            for x in 0..n {
                let mut sum = [0u32; 4];
                for sy in 0..4 {
                    for sx in 0..4 {
                        let c = pixel(
                            (x as f32 + (sx as f32 + 0.5) / 4.) / n as f32,
                            (y as f32 + (sy as f32 + 0.5) / 4.) / n as f32,
                        );
                        for i in 0..4 {
                            sum[i] += c[i] as u32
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
        ico.extend((102 + icons.len() as u32).to_le_bytes());
        icons.extend(data);
    }
    ico.extend(icons);
    fs::write(dir.join("app.ico"), ico).unwrap();
    let version = env::var("CARGO_PKG_VERSION").unwrap();
    let details = [
        ("CompanyName", "SwiftPad"),
        ("FileDescription", "SwiftPad text editor"),
        ("FileVersion", &version),
        ("InternalName", "SwiftPad"),
        ("LegalCopyright", "MIT License"),
        ("OriginalFilename", "SwiftPad.exe"),
        ("ProductName", "SwiftPad"),
        ("ProductVersion", &version),
    ]
    .map(|(k, v)| format!("VALUE \"{k}\", \"{v}\"\n"))
    .concat();
    let number = version.replace('.', ",") + ",0";
    let rc = format!(
        "1 ICON \"app.ico\"\n1 VERSIONINFO\nFILEVERSION {number}\nPRODUCTVERSION {number}\n\
         FILEOS 0x40004\nFILETYPE 1\nBEGIN\nBLOCK \"StringFileInfo\"\nBEGIN\n\
         BLOCK \"040904B0\"\nBEGIN\n{details}END\nEND\n\
         BLOCK \"VarFileInfo\"\nBEGIN\nVALUE \"Translation\", 0x409, 1200\nEND\nEND\n"
    );
    fs::write(dir.join("app.rc"), rc).unwrap();
    let msvc = env::var("CARGO_CFG_TARGET_ENV").unwrap() == "msvc";
    let mut command = Command::new(if msvc { "rc.exe" } else { "windres.exe" });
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
