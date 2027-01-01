//! Compiles the iPhone app's one piece of Swift: what only Swift can show (`ios/WalletPicker.swift`).

use std::path::{Path, PathBuf};
use std::process::Command;

fn run(c: &mut Command) -> String {
    let out = c.output().unwrap_or_else(|e| panic!("{c:?}: {e}"));
    assert!(out.status.success(), "{c:?}\n{}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=ios/WalletPicker.swift");
    println!("cargo:rerun-if-env-changed=DEVELOPER_DIR");
    let var = |k: &str| std::env::var(k).unwrap_or_default();
    if var("CARGO_CFG_TARGET_OS") != "ios" {
        return;
    }
    let sim = var("CARGO_CFG_TARGET_ABI") == "sim";
    let (kit, triple) = if sim { ("iphonesimulator", "arm64-apple-ios17.4-simulator") } else { ("iphoneos", "arm64-apple-ios17.4") };
    let xcrun = || {
        let mut c = Command::new("xcrun");
        c.env_remove("SDKROOT").args(["--sdk", kit]);
        c
    };
    let sdk = run(xcrun().arg("--show-sdk-path"));
    let swiftc = PathBuf::from(run(xcrun().args(["--find", "swiftc"])));
    let out = PathBuf::from(var("OUT_DIR"));
    let mut c = Command::new(&swiftc);
    c.env_remove("SDKROOT").args(["-emit-library", "-static", "-parse-as-library", "-swift-version", "5", "-module-name", "BudgyWallet"]);
    c.args(["-target", triple, "-sdk", &sdk, "-module-cache-path"]).arg(out.join("modules"));
    // These came after the oldest iPhone Budgy runs on, so they mustn't be needed to open: linked weakly, below.
    for name in ["FinanceKit", "FinanceKitUI"] {
        c.args(["-Xfrontend", "-disable-autolink-framework", "-Xfrontend", name]);
        println!("cargo:rustc-link-arg-bins=-Wl,-weak_framework,{name}");
    }
    c.arg(if var("PROFILE") == "release" { "-O" } else { "-Onone" });
    run(c.arg("-o").arg(out.join("libbudgywallet.a")).arg("ios/WalletPicker.swift"));
    println!("cargo:rustc-link-search=native={}", out.display());
    println!("cargo:rustc-link-lib=static=budgywallet");
    // Swift's own libraries: the phone's, and the few pieces that go inside an app.
    println!("cargo:rustc-link-search=native={sdk}/usr/lib/swift");
    let inside: &Path = swiftc.parent().and_then(Path::parent).expect("swiftc is in a toolchain");
    println!("cargo:rustc-link-search=native={}/lib/swift/{kit}", inside.display());
}
