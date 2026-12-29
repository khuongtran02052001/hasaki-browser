use std::{env, fs, path::PathBuf, process::Command};

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=Cargo.lock");
    println!("cargo:rerun-if-changed=assets/hasaki.ico");
    println!("cargo:rerun-if-changed=assets/network.txt");
    let out = PathBuf::from(env::var("OUT_DIR").unwrap());
    let mut rules = adblock::FilterSet::new(false);
    rules.add_filter_list(
        fs::read_to_string("assets/network.txt").unwrap(),
        Default::default(),
    );
    fs::write(
        out.join("network.dat"),
        adblock::Engine::new_with_filter_set(rules).serialize(),
    )
    .unwrap();
    let mut filter = flate2::read::GzEncoder::new(
        fs::File::open("assets/network.txt").unwrap(),
        flate2::Compression::best(),
    );
    std::io::copy(
        &mut filter,
        &mut fs::File::create(out.join("network.gz")).unwrap(),
    )
    .unwrap();
    let mac = env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos");
    if !mac && env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let manifest = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let gnu = env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("gnu");

    println!("cargo:rerun-if-changed=extension/translate/lex");
    let mut files = fs::read_dir(manifest.join("extension/translate/lex"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect::<Vec<_>>();
    files.sort();
    let mut list = String::from("static LEX:&[(&str,&[u8])]=&[\n");
    // Version marker for the on-disk cache, not a security check.
    let mut tag = 0u64;
    for f in files {
        for n in fs::read(&f).unwrap() {
            tag = tag.wrapping_mul(31).wrapping_add(n as u64);
        }
        list.push_str(&format!(
            "({:?},include_bytes!({:?})),\n",
            f.file_name().unwrap(),
            f
        ));
    }
    list.push_str(&format!("];\nconst LEX_VERSION:&str=\"{tag}\";"));
    fs::write(out.join("lex.rs"), list).unwrap();

    if mac {
        println!("cargo:rerun-if-changed=src/macos/native.m");
        if env::var("HOST").unwrap().ends_with("apple-darwin") {
            cc::Build::new()
                .file("src/macos/native.m")
                .flag("-fobjc-arc")
                .flag("-fblocks")
                .compile("hasaki");
        }
        for f in ["AppKit", "WebKit", "Security"] {
            println!("cargo:rustc-link-lib=framework={f}");
        }
        return;
    }
    // Embed the exe icon (resource id 1; main.rs loads it for the window too).
    let ico = manifest
        .join("assets/hasaki.ico")
        .display()
        .to_string()
        .replace('\\', "/");
    println!("cargo:rerun-if-changed=assets/gio.manifest");
    let template = fs::read_to_string(manifest.join("assets/gio.manifest")).unwrap();
    let app_manifest = out.join("gio.manifest");
    fs::write(
        &app_manifest,
        template.replace("@GIO_VERSION@", env!("CARGO_PKG_VERSION")),
    )
    .unwrap();
    let app_manifest = app_manifest.display().to_string().replace('\\', "/");
    let rc = out.join("app.rc");
    // Carry the distribution notices in the EXE as one RCDATA resource.
    println!("cargo:rerun-if-changed=LICENSE");
    println!("cargo:rerun-if-changed=licenses");
    let mut notices = fs::read(manifest.join("LICENSE")).unwrap();
    let mut licenses = fs::read_dir(manifest.join("licenses"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect::<Vec<_>>();
    licenses.sort();
    for file in licenses {
        if file.extension().is_some_and(|ext| ext == "txt") {
            notices.extend_from_slice(b"\r\n\r\n");
            notices.extend(fs::read(file).unwrap());
        }
    }
    let notice_file = out.join("notices.txt");
    fs::write(&notice_file, notices).unwrap();
    let notice_file = notice_file.display().to_string().replace('\\', "/");
    let version = env!("CARGO_PKG_VERSION");
    let numeric = version.replace('.', ",");
    fs::write(
        &rc,
        format!(
            r#"1 ICON "{ico}"
1 24 "{app_manifest}"
100 10 "{notice_file}"
1 VERSIONINFO
FILEVERSION {numeric},0
PRODUCTVERSION {numeric},0
FILEOS 0x40004
FILETYPE 1
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "040904b0"
    BEGIN
      VALUE "FileDescription", "Hasaki Browser\0"
      VALUE "FileVersion", "{version}\0"
      VALUE "ProductName", "Hasaki Browser\0"
      VALUE "ProductVersion", "{version}\0"
      VALUE "OriginalFilename", "gio.exe\0"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x0409, 1200
  END
END
"#
        ),
    )
    .unwrap();
    if gnu {
        let obj = out.join("app_res.o");
        let ok = Command::new(if cfg!(windows) {
            "windres"
        } else {
            "x86_64-w64-mingw32-windres"
        })
        .arg(&rc)
        .args(["-O", "coff", "-o"])
        .arg(&obj)
        .status();
        assert!(
            ok.is_ok_and(|s| s.success()),
            "windres failed; install MinGW binutils"
        );
        println!("cargo:rustc-link-arg-bins={}", obj.display());
    } else {
        let res = out.join("app.res");
        let rc_bin = env::var_os("RC").map(PathBuf::from).unwrap_or_else(|| {
            if cfg!(windows) {
                PathBuf::from("rc.exe")
            } else {
                for candidate in [
                    "/opt/homebrew/opt/llvm/bin/llvm-rc",
                    "/usr/local/opt/llvm/bin/llvm-rc",
                ] {
                    let p = PathBuf::from(candidate);
                    if p.is_file() {
                        return p;
                    }
                }
                PathBuf::from("llvm-rc")
            }
        });
        let mut cmd = Command::new(&rc_bin);
        if cfg!(windows) {
            cmd.arg("/nologo")
                .arg(format!("/fo{}", res.display()))
                .arg(&rc);
        } else {
            cmd.arg("/no-preprocess")
                .arg("/FO")
                .arg(&res)
                .arg("--")
                .arg(&rc);
        }
        let ok = cmd.status();
        assert!(
            ok.is_ok_and(|s| s.success()),
            "{} failed; install Windows SDK rc.exe or LLVM llvm-rc",
            rc_bin.display()
        );
        // Resource 1 is the complete manifest. Do not have link.exe generate another.
        println!("cargo:rustc-link-arg-bins=/MANIFEST:NO");
        println!("cargo:rustc-link-arg-bins={}", res.display());
    }
}
