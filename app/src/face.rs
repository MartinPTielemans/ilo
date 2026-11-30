use gpui::App;

#[cfg(target_os = "macos")]
pub const UI: &str = ".SystemUIFont";
#[cfg(not(target_os = "macos"))]
pub const UI: &str = "Inter";

pub const MONO: [&str; 7] = [
    "SF Mono",
    "Menlo",
    "Cascadia Mono",
    "Consolas",
    "Noto Sans Mono",
    "DejaVu Sans Mono",
    "Liberation Mono",
];

pub fn mono(fonts: &[String]) -> &'static str {
    (MONO.iter())
        .find(|name| fonts.iter().any(|font| font == *name))
        .map_or(UI, |name| name)
}

#[cfg(not(target_os = "macos"))]
const INTER: [&[u8]; 4] = [
    include_bytes!("../assets/fonts/Inter-Regular.ttf"),
    include_bytes!("../assets/fonts/Inter-Medium.ttf"),
    include_bytes!("../assets/fonts/Inter-SemiBold.ttf"),
    include_bytes!("../assets/fonts/Inter-Bold.ttf"),
];

#[cfg(not(target_os = "macos"))]
pub fn register(cx: &mut App) {
    let start = std::time::Instant::now();
    let faces = INTER
        .iter()
        .map(|face| std::borrow::Cow::Borrowed(*face))
        .collect();
    match cx.text_system().add_fonts(faces) {
        Ok(()) => log!(
            "browser: ui face in {:.2} ms",
            start.elapsed().as_secs_f64() * 1000.
        ),
        Err(error) => log!("couldn't register the ui face: {error}"),
    }
}

#[cfg(target_os = "macos")]
pub fn register(_: &mut App) {}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::UI;
    use gpui::{Font, FontWeight, PlatformTextSystem as _, font};

    #[test]
    fn medium_is_a_face_of_its_own_on_the_mac() {
        let fonts = gpui_apple::AppleTextSystem::new();
        let face = |family: &'static str, weight| {
            let font = Font {
                weight,
                ..font(family)
            };
            fonts.font_id(&font).unwrap()
        };
        let medium = face(UI, FontWeight::MEDIUM);
        assert_ne!(medium, face(UI, FontWeight::NORMAL));
        assert_ne!(medium, face(UI, FontWeight::SEMIBOLD));
        assert_eq!(
            face("Menlo", FontWeight::MEDIUM),
            face("Menlo", FontWeight::NORMAL)
        );
    }
}
