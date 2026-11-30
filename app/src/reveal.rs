use std::ffi::c_void;

use browser::log;
use browser::shell::{SIDEBAR_WIDTH, Shell};
use gpui::{
    AnyWindowHandle, App, Bounds, Context, Entity, TitlebarOptions, Window,
    WindowBackgroundAppearance, WindowBounds, WindowKind, WindowOptions, point, prelude::*, px,
    size,
};
#[cfg(target_os = "linux")]
use gpui::{DispatchPhase, MouseExitEvent};

use crate::{ns_view, platform, update_window, window_with_view};

struct Reveal {
    shell: Entity<Shell>,
}

impl Render for Reveal {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let panel = self
            .shell
            .update(cx, |shell, cx| shell.render_reveal(window, cx));
        #[cfg(target_os = "linux")]
        let panel = {
            let (moved, left) = (self.shell.clone(), self.shell.clone());
            gpui::div()
                .size_full()
                .on_mouse_move(move |event, window, cx| {
                    let (x, width) = (event.position.x.into(), window.viewport_size().width);
                    moved.update(cx, |shell, cx| {
                        let x = shell.from_reveal(x, width.into());
                        shell.pointer_at(x, cx)
                    });
                })
                .child(
                    gpui::canvas(
                        |_, _, _| {},
                        move |_, _, window, _| {
                            let left = left.downgrade();
                            window.on_mouse_event(move |_: &MouseExitEvent, phase, _, cx| {
                                if phase == DispatchPhase::Capture {
                                    let left = left.clone();
                                    cx.spawn(async move |cx| {
                                        left.update(cx, |shell, cx| {
                                            if shell.reveal_shown() {
                                                shell.pointer_at(f32::MAX, cx);
                                            }
                                        })
                                        .ok();
                                    })
                                    .detach();
                                }
                            });
                        },
                    )
                    .absolute()
                    .size_full(),
                )
                .child(panel)
                .into_any_element()
        };
        panel
    }
}

pub fn open(shell: Entity<Shell>, ui_view: *mut c_void, cx: &mut App) -> Option<AnyWindowHandle> {
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::new(
            point(px(0.), px(0.)),
            size(px(SIDEBAR_WIDTH), px(SIDEBAR_WIDTH)),
        ))),
        titlebar: Some(TitlebarOptions {
            title: None,
            appears_transparent: true,
            traffic_light_position: None,
        }),
        kind: WindowKind::PopUp,
        show: false,
        focus: false,
        is_movable: false,
        is_resizable: false,
        is_minimizable: false,
        window_background: WindowBackgroundAppearance::Transparent,
        ..Default::default()
    };
    let window = cx.open_window(options, |_, cx| {
        cx.new(|cx| {
            cx.observe(&shell, |_, shell, cx| {
                if shell.read(cx).reveal_shown() {
                    cx.notify();
                }
            })
            .detach();
            Reveal { shell }
        })
    });
    match window {
        Ok(window) => {
            if let Ok(view) = window.update(cx, |_, window, _| ns_view(window)) {
                unsafe { platform::host_add_reveal(ui_view, view, pointer_moved) };
            }
            Some(window.into())
        }
        Err(error) => {
            log!("couldn't open the sidebar reveal: {error}");
            None
        }
    }
}

extern "C" fn pointer_moved(ui_view: *mut c_void, x: f64) {
    update_window(window_with_view(ui_view), |shell, cx| {
        shell.pointer_at(x as f32, cx)
    });
}
