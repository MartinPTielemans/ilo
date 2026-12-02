use std::{cell::RefCell, ffi::c_void};

use gpui::{Bounds, Pixels, Size, point, px, size};

use crate::bc;

struct Preview {
    view: *mut c_void,
    dismissed: Option<extern "C" fn()>,
    shown: Option<Shown>,
}

#[derive(Clone, Copy)]
struct Shown {
    ui_view: *mut c_void,
    window: bc::bc_id,
    content: Size<Pixels>,
    hole: Option<(Bounds<Pixels>, f32)>,
    released: bool,
}

thread_local! {
    static PREVIEW: RefCell<Preview> = const {
        RefCell::new(Preview { view: std::ptr::null_mut(), dismissed: None, shown: None })
    };
}

pub(crate) fn shown() -> Vec<*mut c_void> {
    PREVIEW.with_borrow(|preview| preview.shown.map(|_| preview.view).into_iter().collect())
}

fn outline(content: Size<Pixels>, hole: Option<(Bounds<Pixels>, f32)>) -> Vec<gpui_linux::Corner> {
    let (width, height) = (f32::from(content.width), f32::from(content.height));
    let mut corners = vec![(0., 0., 0.)];
    if let Some((hole, radius)) = hole {
        let (left, top) = (f32::from(hole.left()), f32::from(hole.top()));
        let (right, bottom) = (f32::from(hole.right()), f32::from(hole.bottom()));
        let middle = (left + right) / 2.;
        corners.extend([
            (middle, 0., 0.),
            (middle, top, 0.),
            (left, top, radius),
            (left, bottom, radius),
            (right, bottom, radius),
            (right, top, radius),
            (middle, top, 0.),
            (middle, 0., 0.),
        ]);
    }
    corners.extend([(width, 0., 0.), (width, height, 0.), (0., height, 0.)]);
    corners
}

fn around(content: Size<Pixels>, hole: Bounds<Pixels>) -> [Bounds<Pixels>; 4] {
    let (width, height) = (content.width, content.height);
    let rows = hole.size.height;
    [
        Bounds::new(point(px(0.), px(0.)), size(width, hole.top())),
        Bounds::new(
            point(px(0.), hole.bottom()),
            size(width, height - hole.bottom()),
        ),
        Bounds::new(point(px(0.), hole.top()), size(hole.left(), rows)),
        Bounds::new(
            point(hole.right(), hole.top()),
            size(width - hole.right(), rows),
        ),
    ]
}

fn place(view: *mut c_void, shown: &Shown) {
    gpui_linux::set_overlay_outline(view, &outline(shown.content, shown.hole));
    let areas = match (shown.released, shown.hole) {
        (true, _) => Some(vec![]),
        (false, Some((hole, _))) => Some(around(shown.content, hole).to_vec()),
        (false, None) => None,
    };
    gpui_linux::set_overlay_pointer(view, areas.as_deref());
    gpui_linux::move_overlay(
        view,
        Bounds::new(point(px(0.), px(0.)), shown.content),
        px(0.),
    );
}

pub(crate) fn when_presented(presented: impl FnOnce() + 'static) -> bool {
    let view = PREVIEW.with_borrow(|preview| preview.shown.map(|_| preview.view));
    view.is_some_and(|view| gpui_linux::when_overlay_presented(view, presented))
}

fn left(_: *mut c_void) {}

#[unsafe(no_mangle)]
pub extern "C" fn host_add_link_preview(
    view: *mut c_void,
    dismissed: extern "C" fn(),
) -> *mut c_void {
    PREVIEW.with_borrow_mut(|preview| {
        preview.view = view;
        preview.dismissed = Some(dismissed);
    });
    gpui_linux::set_overlay_managed(view);
    view
}

#[unsafe(no_mangle)]
pub extern "C" fn host_show_link_preview(ui_view: *mut c_void) {
    if PREVIEW.with_borrow(|preview| preview.shown.is_some_and(|shown| shown.ui_view != ui_view)) {
        host_hide_link_preview();
    }
    let Some(content) = gpui_linux::embedder_size(ui_view) else {
        return;
    };
    let window = crate::window_with_view(ui_view);
    let shown = Shown {
        ui_view,
        window,
        content,
        hole: None,
        released: false,
    };
    let view = PREVIEW.with_borrow_mut(|preview| {
        preview.shown = Some(shown);
        preview.view
    });
    if view.is_null() {
        return;
    }
    gpui_linux::set_overlay_outline(view, &outline(content, None));
    gpui_linux::set_overlay_pointer(view, None);
    let bounds = Bounds::new(point(px(0.), px(0.)), content);
    crate::overlays::show_over(view, ui_view, bounds, px(0.), false, left);
    browser::log!("browser: link preview shown");
}

#[unsafe(no_mangle)]
pub extern "C" fn host_link_preview_drew(
    left: f64,
    top: f64,
    width: f64,
    height: f64,
    radius: f64,
    _opacity: f64,
) {
    let hole = (width >= 1. && height >= 1.).then(|| {
        let hole = Bounds::new(
            point(px(left as f32), px(top as f32)),
            size(px(width as f32), px(height as f32)),
        );
        (hole, (radius as f32).min(width.min(height) as f32 / 2.))
    });
    let placed = PREVIEW.with_borrow_mut(|preview| {
        let shown = preview.shown.as_mut().filter(|shown| shown.hole != hole)?;
        shown.hole = hole;
        Some((preview.view, *shown))
    });
    if let Some((view, shown)) = placed {
        place(view, &shown);
    }
}

fn release(except: *mut c_void) -> Option<Shown> {
    let (view, shown) = PREVIEW.with_borrow_mut(|preview| {
        let shown =
            (preview.shown.as_mut()).filter(|shown| !shown.released && shown.ui_view != except)?;
        shown.released = true;
        Some((preview.view, *shown))
    })?;
    place(view, &shown);
    browser::log!("browser: link preview released");
    Some(shown)
}

#[unsafe(no_mangle)]
pub extern "C" fn host_release_link_preview() {
    if let Some(shown) = release(std::ptr::null_mut()) {
        unsafe { bc::bc_window_focus_page(shown.window) };
    }
}

pub(crate) fn took_keyboard(ui_view: *mut c_void) {
    let dismissed = PREVIEW.with_borrow(|preview| preview.dismissed);
    if let (Some(dismissed), Some(_)) = (dismissed, release(ui_view))
        && let Some(cx) = crate::CX.with_borrow(Clone::clone)
    {
        cx.foreground_executor()
            .spawn(async move { dismissed() })
            .detach();
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn host_hide_link_preview() {
    host_release_link_preview();
    let view = PREVIEW.with_borrow_mut(|preview| preview.shown.take().map(|_| preview.view));
    if let Some(view) = view {
        gpui_linux::hide_overlay(view, || {});
        browser::log!("browser: link preview hidden");
    }
}

pub(crate) fn resized(ui_view: *mut c_void) {
    let placed = PREVIEW.with_borrow_mut(|preview| {
        let shown = preview
            .shown
            .as_mut()
            .filter(|shown| shown.ui_view == ui_view)?;
        shown.content = gpui_linux::embedder_size(ui_view)?;
        Some((preview.view, *shown))
    });
    if let Some((view, shown)) = placed {
        place(view, &shown);
    }
}

pub(crate) fn forget_window(ui_view: *mut c_void) {
    let dismissed = PREVIEW.with_borrow(|preview| {
        (preview.shown)
            .filter(|shown| shown.ui_view == ui_view)
            .and(preview.dismissed)
    });
    if let Some(dismissed) = dismissed {
        host_hide_link_preview();
        crate::overlays::later(dismissed);
    }
}
