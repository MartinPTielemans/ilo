use gpui::{
    App, AppContext, Bounds, Context, Entity, IntoElement, ParentElement, Render, Styled,
    Subscription, Window, WindowBackgroundAppearance, WindowBounds, WindowHandle, WindowKind,
    WindowOptions, div, px, size,
};

use super::Shell;
use crate::tokens::shell::onboarding::card as t;

pub struct FirstRun {
    shell: Entity<Shell>,
    _shell: Subscription,
}

pub fn window_options(glass: bool, shown: bool, cx: &App) -> WindowOptions {
    let bounds = Bounds::centered(None, size(px(t::WIDTH), px(t::HEIGHT)), cx);
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: None,
        #[cfg(target_os = "linux")]
        window_decorations: Some(gpui::WindowDecorations::Client),
        kind: WindowKind::Normal,
        is_resizable: false,
        is_minimizable: false,
        show: shown,
        focus: shown,
        window_background: match glass {
            true => WindowBackgroundAppearance::Blurred,
            false => WindowBackgroundAppearance::Transparent,
        },
        ..Default::default()
    }
}

impl FirstRun {
    pub fn open(shell: Entity<Shell>, cx: &mut App) -> Option<WindowHandle<FirstRun>> {
        let (glass, shown) = {
            let shell = shell.read(cx);
            (shell.blurred, shell.browser.shows_first_run_at_open())
        };
        let options = window_options(glass, shown, cx);
        cx.open_window(options, move |window, cx| {
            window.on_window_should_close(cx, |_, _| false);
            cx.new(|cx| {
                cx.on_release(|first_run: &mut FirstRun, cx| {
                    (first_run.shell).update(cx, |shell, cx| shell.first_run_gone(cx));
                })
                .detach();
                FirstRun {
                    _shell: cx.observe(&shell, |_, shell, cx| {
                        if !shell.read(cx).holds_first_run_frame() {
                            cx.notify();
                        }
                    }),
                    shell,
                }
            })
        })
        .ok()
    }

    #[cfg(test)]
    pub(crate) fn shell(&self) -> Entity<Shell> {
        self.shell.clone()
    }
}

impl Render for FirstRun {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let card = (self.shell).update(cx, |shell, cx| {
            shell.a11y = window.is_a11y_active();
            shell.onboarding_layer(window, cx)
        });
        div()
            .size_full()
            .relative()
            .font_family(crate::face::UI)
            .text_size(px(crate::tokens::text::BODY))
            .children(card)
    }
}
