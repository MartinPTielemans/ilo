use std::cell::RefCell;
use std::ffi::c_void;
use std::rc::Rc;

use browser::log;
use browser::shell::{Command, Shell};
use gpui::{
    AnyWindowHandle, App, Bounds, Entity, TitlebarOptions, WeakEntity, WindowBackgroundAppearance,
    WindowBounds, WindowKind, WindowOptions, point, prelude::*, px, size,
};
use woven_ui::{Snapshot, TabInfo, WovenShell};

use crate::{CX, ns_view, platform};

thread_local! {
    static SHELLS: RefCell<Vec<(*mut c_void, WeakEntity<WovenShell>)>> =
        const { RefCell::new(Vec::new()) };
}

struct Glue {
    shell: WeakEntity<Shell>,
    ui_view: *mut c_void,
}

impl woven_ui::Host for Glue {
    fn select(&self, tab: u64, cx: &mut App) {
        if let Some(shell) = self.shell.upgrade() {
            shell.update(cx, |shell, cx| shell.script_select(tab, cx));
        }
    }

    fn place(&self, panel_width: f32, _: &mut App) {
        unsafe { platform::host_show_reveal(self.ui_view, panel_width.into()) };
    }
}

fn snapshot(shell: &Shell) -> Snapshot {
    let space = shell.script_space();
    let pinned = shell.pinned();
    let tabs = (shell.script_tabs(space).into_iter())
        .map(|id| TabInfo {
            id,
            title: shell.title(id).as_ref().into(),
            url: shell.page(id).url.as_ref().into(),
            pinned: pinned.contains(&id),
        })
        .collect();
    Snapshot {
        space: shell
            .script_space_name(space)
            .unwrap_or_default()
            .as_ref()
            .into(),
        tabs,
        selected: shell.selected(),
        agents: Vec::new(),
    }
}

#[cfg(target_os = "macos")]
fn tell_glass(window: &gpui::Window, plate: woven_ui::glass::Plate) -> bool {
    let (at, size) = (plate.bounds.origin, plate.bounds.size);
    unsafe {
        platform::host_set_glass(
            ns_view(window),
            f64::from(at.x),
            f64::from(at.y),
            f64::from(size.width),
            f64::from(size.height),
            f64::from(plate.radius),
            1.,
            !plate.dark,
        )
    }
}

pub fn open(shell: Entity<Shell>, ui_view: *mut c_void, cx: &mut App) -> Option<AnyWindowHandle> {
    #[cfg(target_os = "macos")]
    woven_ui::glass::set_host(tell_glass);
    if !shell.read(cx).script_sidebar_hidden() {
        shell.update(cx, |shell, cx| {
            shell.run(Command::ToggleSidebar, "woven 2", cx)
        });
    }
    let glue: Rc<dyn woven_ui::Host> = Rc::new(Glue {
        shell: shell.downgrade(),
        ui_view,
    });
    let first = snapshot(shell.read(cx));
    let width = woven_ui::layout::panel_width(woven_ui::Mode::Rail);
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::new(
            point(px(0.), px(0.)),
            size(px(width), px(width)),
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
            cx.observe(&shell, |woven: &mut WovenShell, shell, cx| {
                woven.set_snapshot(snapshot(shell.read(cx)), cx);
            })
            .detach();
            WovenShell::new(glue, first)
        })
    });
    let window = match window {
        Ok(window) => window,
        Err(error) => {
            log!("browser: woven 2 shell couldn't open: {error}");
            return None;
        }
    };
    let view = window.update(cx, |_, window, _| ns_view(window)).ok()?;
    let woven = window.entity(cx).ok()?;
    let width = woven.read(cx).panel_width();
    SHELLS.with_borrow_mut(|all| {
        all.retain(|(each, shell)| *each != ui_view && shell.upgrade().is_some());
        all.push((ui_view, woven.downgrade()));
    });
    unsafe {
        platform::host_add_reveal(ui_view, view, pointer_moved);
        platform::host_show_reveal(ui_view, width.into());
    }
    log!("browser: woven 2 shell opened");
    Some(window.into())
}

extern "C" fn pointer_moved(ui_view: *mut c_void, x: f64) {
    let woven = SHELLS.with_borrow(|all| {
        (all.iter())
            .find(|(each, _)| *each == ui_view)
            .and_then(|(_, shell)| shell.upgrade())
    });
    let (Some(woven), Some(cx)) = (woven, CX.with_borrow(Clone::clone)) else {
        return;
    };
    cx.update(|cx| woven.update(cx, |woven, cx| woven.pointer_at(x as f32, cx)));
}
