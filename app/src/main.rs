#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]
#[cfg(target_os = "linux")]
use nsh_platform_linux as platform;
#[cfg(target_os = "macos")]
use nsh_platform_macos as platform;
#[cfg(target_os = "windows")]
use nsh_platform_windows as platform;

fn main() -> impl std::process::Termination {
    platform::run_app(
        platform::AppSource::Rust(platform::Root::of::<open_redragon_k619::App>()),
        platform::AppOptions {
            #[cfg(not(target_os = "macos"))]
            app_id: "org.openredragon.k619".into(),
            title: "Open Redragon K619".into(),
            size: (1320, 800),
            ..Default::default()
        },
    )
}
