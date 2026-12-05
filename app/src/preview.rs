use browser::shell;

unsafe extern "C" {
    fn host_centered(width: f64, height: f64, x: *mut f64, y: *mut f64);
    #[cfg(target_os = "windows")]
    fn host_preview_frameless();
}

#[path = "preview/ui2.rs"]
mod ui2;

fn main() {
    browser::log_every_line();
    #[cfg(target_os = "windows")]
    unsafe {
        host_preview_frameless()
    };
    let scene = ui2::Scene::asked();
    gpui_platform::application()
        .with_assets(shell::Assets)
        .run(move |cx| {
            browser::face::register(cx);
            shell::bind_keys(cx);
            browser::text_input::bind_keys(cx);
            ui2::open(scene, cx);
        });
}
