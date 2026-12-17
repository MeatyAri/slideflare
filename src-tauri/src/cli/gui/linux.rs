//! Linux startup, before GTK and the export watchdog start threads.

use std::{env, fs};

pub(super) fn prepare_webview(identifier: &str, export: bool) -> Result<(), String> {
    if export && !super::window_mode_is_visible() {
        // GtkOffscreenWindow has no native surface for a GL context. On a GPU
        // desktop WebKit's DMA-BUF renderer aborts trying to create one. The
        // per-view acceleration policy is already too late in render_offscreen.
        env::set_var("WEBKIT_DISABLE_DMABUF_RENDERER", "1");
    } else {
        clear_legacy_hyprland_flags();
    }

    // Tauri creates this directory during window setup and panics on failure.
    // A batch job with a read-only home can use its private session directory.
    let Some(data) = dirs::data_local_dir() else {
        return Ok(());
    };
    let profile = data.join(identifier);
    let Err(error) = fs::create_dir_all(&profile) else {
        return Ok(());
    };
    if let Some(runtime) = dirs::runtime_dir().filter(|_| export) {
        let scratch = runtime.join("slideflare-export");
        if fs::create_dir_all(scratch.join(identifier)).is_ok() {
            env::set_var("XDG_DATA_HOME", scratch);
            return Ok(());
        }
    }
    Err(format!(
        "cannot create {}: {error}. Set XDG_DATA_HOME to a writable directory.",
        profile.display()
    ))
}

fn clear_legacy_hyprland_flags() {
    let desktop = env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
    if env::var_os("WAYLAND_DISPLAY").is_none()
        || !desktop
            .split(':')
            .any(|name| name.eq_ignore_ascii_case("Hyprland"))
    {
        return;
    }

    // Keep older installations' workarounds. On 2.54 the default renderer
    // works and disabling compositing can leave the entire window black.
    // SAFETY: these version getters require no arguments or WebKit context.
    let version = unsafe {
        (
            webkit2gtk::ffi::webkit_get_major_version(),
            webkit2gtk::ffi::webkit_get_minor_version(),
        )
    };
    if version >= (2, 54) {
        for key in [
            "WEBKIT_DISABLE_COMPOSITING_MODE",
            "WEBKIT_DISABLE_DMABUF_RENDERER",
        ] {
            if env::var(key).as_deref() == Ok("1") {
                env::remove_var(key);
            }
        }
    }
}
