use super::{LIST_TOP, Shell};
use crate::launch_picture::Taken;
use crate::tokens::shell::LIST_TRAIL;
use crate::tokens::shell::TALL_FAVORITES;

impl Shell {
    pub fn launch_picture(&self, width: f64, height: f64) -> Taken {
        let viewport = f32::from(self.viewport.height);
        if self.sidebar_hidden || self.page_fullscreen {
            return Taken {
                width,
                height,
                foot_top: viewport.into(),
                shorter: height,
                taller: height,
                right: self.right,
            };
        }
        let foot_top = viewport - self.list_bottom();
        let scrolled = f32::from(self.list_scroll.offset().y) < -0.5;
        let overflows = f32::from(self.list_scroll.max_offset().y) > 0.5;
        let room = if scrolled || (self.legacy_scroller && overflows) {
            0.
        } else {
            let list = self.list_scroll.bounds();
            let content_end = (0..self.list_scroll.children_count())
                .filter_map(|child| self.list_scroll.bounds_for_item(child))
                .map(|child| f32::from(child.bottom()))
                .fold(f32::from(list.top()) + LIST_TRAIL, f32::max);
            f32::from(list.bottom()).min(foot_top) - (content_end - LIST_TRAIL)
        };
        let (mut shorter, mut taller) = (room, room);
        let scrolls_from = (self.list_top() - LIST_TOP) / TALL_FAVORITES;
        if self.tiles_scroll() {
            taller = taller.min(scrolls_from - viewport);
        } else {
            shorter = shorter.min(viewport - scrolls_from);
        }
        Taken {
            width,
            height,
            foot_top: foot_top.into(),
            shorter: shorter.max(0.).into(),
            taller: taller.max(0.).into(),
            right: self.right,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use gpui::{Entity, TestAppContext, VisualTestContext, px, size};

    use crate::shell::{Folders, Shell, recorder::Recorder};

    fn taken(
        today: Vec<u64>,
        height: f32,
        cx: &mut TestAppContext,
    ) -> crate::launch_picture::Taken {
        let host = Rc::new(Recorder::default());
        let (shell, cx) = cx.add_window_view(|_, cx| Shell::new(host, cx));
        cx.simulate_resize(size(px(1000.), px(height)));
        shell.update(cx, |shell, cx| {
            let space = (1, "Space".into(), None, 1, "".into(), "".into(), "".into());
            shell.set_spaces(vec![space], cx);
            shell.set_space(1, cx);
            shell.set_tabs(1, Vec::new(), today, Vec::new(), Folders::default(), cx);
        });
        draw(&shell, cx);
        draw(&shell, cx);
        shell.read_with(cx, |shell, _| shell.launch_picture(1000., height.into()))
    }

    fn draw(shell: &Entity<Shell>, cx: &mut VisualTestContext) {
        shell.update(cx, |_, cx| cx.notify());
        cx.run_until_parked();
    }

    #[gpui::test]
    fn the_picture_knows_its_side(cx: &mut TestAppContext) {
        let host = Rc::new(Recorder::default());
        let (shell, cx) = cx.add_window_view(|_, cx| Shell::new(host, cx));
        draw(&shell, cx);
        let left = shell.read_with(cx, |shell, _| shell.launch_picture(1000., 700.));
        cx.update(|_, cx| {
            cx.set_global(crate::shell::SidebarRight(true));
            cx.refresh_windows();
        });
        draw(&shell, cx);
        let right = shell.read_with(cx, |shell, _| shell.launch_picture(1000., 700.));
        assert!(!left.right && right.right, "{left:?} {right:?}");
    }

    #[gpui::test]
    fn an_overflowing_list_leaves_no_room(cx: &mut TestAppContext) {
        let full = taken((10..40).collect(), 340., cx);
        assert_eq!((full.shorter, full.taller), (0., 0.));
    }
}
