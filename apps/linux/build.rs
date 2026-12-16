use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const BLUEPRINT_FILES: &[&str] = &[
    "resources/ui/window.blp",
    "resources/ui/preferences_dialog.blp",
    "resources/ui/queue_row.blp",
];

const EXTRA_RESOURCE_FILES: &[&str] = &[
    "resources/resources.gresource.xml",
    "resources/style.css",
    "resources/icons/hicolor/scalable/apps/io.github.moemohammad.Dabbler.svg",
    "resources/icons/hicolor/128x128/apps/io.github.moemohammad.Dabbler.png",
    "resources/icons/hicolor/256x256/apps/io.github.moemohammad.Dabbler.png",
    "resources/icons/hicolor/512x512/apps/io.github.moemohammad.Dabbler.png",
    "resources/icons/hicolor/scalable/actions/ud-youtube-symbolic.svg",
    "resources/icons/hicolor/scalable/actions/ud-instagram-symbolic.svg",
    "resources/icons/hicolor/scalable/actions/ud-theme-light-symbolic.svg",
    "resources/icons/hicolor/scalable/actions/ud-theme-dark-symbolic.svg",
    "resources/icons/hicolor/scalable/actions/sidebar-show-right-symbolic.svg",
];

fn main() {
    for rel in BLUEPRINT_FILES.iter().chain(EXTRA_RESOURCE_FILES.iter()) {
        println!("cargo:rerun-if-changed={rel}");
    }

    // When compiled with `--no-default-features` (e.g. non-Linux host verifying pure-Rust state),
    // skip GTK4/Blueprint resource compilation cleanly.
    if env::var_os("CARGO_FEATURE_GUI").is_none() {
        return;
    }

    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR"));

    let blp_src_dir = manifest_dir.join("resources/ui");
    let compiled_resources_root = out_dir.join("resources");
    let compiled_ui_dir = compiled_resources_root.join("ui");
    fs::create_dir_all(&compiled_ui_dir).expect("failed to create OUT_DIR/resources/ui");

    let mut bp_cmd = Command::new("blueprint-compiler");
    bp_cmd
        .arg("batch-compile")
        .arg(&compiled_ui_dir)
        .arg(&blp_src_dir);
    for rel in BLUEPRINT_FILES {
        bp_cmd.arg(manifest_dir.join(rel));
    }

    let bp_out = bp_cmd.output().unwrap_or_else(|err| {
        panic!(
            "Failed to run `blueprint-compiler` ({err}). \
             Install it with `sudo apt install blueprint-compiler` (Ubuntu/Debian) \
             or build non-GUI state tests with `--no-default-features`."
        )
    });

    if !bp_out.status.success() {
        panic!(
            "`blueprint-compiler batch-compile` failed:\nstdout:\n{}\nstderr:\n{}",
            String::from_utf8_lossy(&bp_out.stdout),
            String::from_utf8_lossy(&bp_out.stderr),
        );
    }

    let resource_xml = manifest_dir.join("resources/resources.gresource.xml");
    let target_gresource = out_dir.join("resources.gresource");
    let raw_resources_root = manifest_dir.join("resources");

    let glib_out = Command::new("glib-compile-resources")
        .arg(&resource_xml)
        .arg(format!("--sourcedir={}", compiled_resources_root.display()))
        .arg(format!("--sourcedir={}", raw_resources_root.display()))
        .arg(format!("--target={}", target_gresource.display()))
        .output()
        .unwrap_or_else(|err| {
            panic!(
                "Failed to run `glib-compile-resources` ({err}). \
                 Install GLib development tools (`libglib2.0-dev-bin` / `glib2-devel`)."
            )
        });

    if !glib_out.status.success() {
        panic!(
            "`glib-compile-resources` failed:\nstdout:\n{}\nstderr:\n{}",
            String::from_utf8_lossy(&glib_out.stdout),
            String::from_utf8_lossy(&glib_out.stderr),
        );
    }

    assert!(
        Path::new(&target_gresource).exists(),
        "Expected compiled GResource at {}",
        target_gresource.display()
    );
}
