#![cfg(target_os = "linux")]

use std::process::Command;

fn isolated_cli() -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_slideflare"));
    // Force a missing display even if the test runner owns a Wayland socket.
    // A file in place of the data directory fails even when running as root.
    cmd.env("GDK_BACKEND", "x11")
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .env_remove("XDG_RUNTIME_DIR")
        .env("XDG_DATA_HOME", "/dev/null");
    cmd
}

const DECK: &str = "../examples/intro-to-slideflare.md";

#[test]
fn validation_does_not_require_a_display_or_profile() {
    let result = isolated_cli().args(["validate", DECK]).output().unwrap();
    assert!(result.status.success(), "{result:?}");
}

#[test]
fn export_without_a_profile_reports_a_normal_failure() {
    let result = isolated_cli()
        .args(["export", "pdf", DECK, "-o", "/dev/null"])
        .output()
        .unwrap();
    assert_eq!(result.status.code(), Some(1), "{result:?}");
    assert!(String::from_utf8_lossy(&result.stderr).contains("XDG_DATA_HOME"));
}

#[test]
fn export_falls_back_to_runtime_directory_and_reports_missing_display() {
    let runtime = glib::mkdtemp(std::env::temp_dir().join("slideflare-test-XXXXXX")).unwrap();
    let result = isolated_cli()
        .env("XDG_RUNTIME_DIR", &runtime)
        .args(["export", "pdf", DECK, "-o", "/dev/null"])
        .output()
        .unwrap();
    std::fs::remove_dir_all(runtime).unwrap();
    assert_eq!(result.status.code(), Some(1), "{result:?}");
    assert!(String::from_utf8_lossy(&result.stderr).contains("xvfb-run"));
}
