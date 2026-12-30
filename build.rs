//! Puts the icon and the app's name into the exe, with MinGW's resource compiler.

use std::{env, fs, path::Path, process::Command};

fn main() {
    println!("cargo:rerun-if-changed=lyrical.ico");
    println!("cargo:rerun-if-changed=build.rs");
    let out = env::var("OUT_DIR").unwrap();
    let (dir, version) = (Path::new(&out), env::var("CARGO_PKG_VERSION").unwrap());
    let numbers = version.replace('.', ",");
    let rc = format!(
        r#"1 ICON "lyrical.ico"
1 VERSIONINFO
FILEVERSION {numbers},0
PRODUCTVERSION {numbers},0
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "040904B0"
    BEGIN
      VALUE "FileDescription", "Lyrical"
      VALUE "ProductName", "Lyrical"
      VALUE "FileVersion", "{version}"
      VALUE "ProductVersion", "{version}"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x409, 1200
  END
END
"#
    );
    // Built where the paths have no spaces, which windres handles badly.
    fs::copy("lyrical.ico", dir.join("lyrical.ico")).unwrap();
    fs::write(dir.join("lyrical.rc"), rc).unwrap();
    let done = Command::new("windres").args(["lyrical.rc", "-O", "coff", "-o", "lyrical.o"]).current_dir(dir).status();
    assert!(done.is_ok_and(|s| s.success()), "windres failed: is MinGW-w64 on the PATH?");
    println!("cargo:rustc-link-arg-bins={}", dir.join("lyrical.o").display());
}
