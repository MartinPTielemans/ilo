use gpui::VisualTestContext;

#[allow(dead_code)]
fn frame(cx: &mut VisualTestContext) {
    cx.update(|window, cx| window.draw(cx).clear(cx));
}
