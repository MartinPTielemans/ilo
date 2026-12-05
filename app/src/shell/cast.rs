use gpui::{Context, SharedString};

use super::Shell;

#[derive(Clone, PartialEq, Debug)]
pub struct Cast {
    pub header: SharedString,
    pub devices: Vec<CastDevice>,
}

#[derive(Clone, PartialEq, Debug)]
pub struct CastDevice {
    pub id: SharedString,
    pub name: SharedString,
    pub state: CastState,
    pub status: SharedString,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CastState {
    Available,
    Connecting,
    Connected,
    Disconnecting,
    Unavailable,
}

impl Shell {
    pub fn set_cast(&mut self, tab: u64, cast: Option<Cast>, cx: &mut Context<Self>) {
        match cast {
            Some(cast) if tab == self.selected || self.cast_tab() == Some(tab) => {
                self.cast = Some((tab, cast));
                if self.can_reveal() {
                    self.set_revealed(true, cx);
                }
            }
            None if self.cast_tab() == Some(tab) => self.cast = None,
            _ => return,
        }
        cx.notify();
    }

    fn cast_tab(&self) -> Option<u64> {
        self.cast.as_ref().map(|(tab, _)| *tab)
    }

    pub(super) fn cast(&mut self, cx: &mut Context<Self>) {
        if self.cast.take().is_some() {
            self.browser.cast_close(cx);
            cx.notify();
        } else if self.selected != 0 {
            self.browser.cast(self.selected, cx);
        }
    }

    pub(super) fn cast_for_shown(&mut self, cx: &mut Context<Self>) {
        if self
            .cast
            .as_ref()
            .is_some_and(|(tab, _)| *tab != self.selected)
        {
            self.cast = None;
            self.browser.cast_close(cx);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use gpui::{AppContext, Entity, TestAppContext};

    use super::{Cast, CastDevice, CastState};
    use crate::shell::{Command, Folders, Shell, recorder::Recorder};

    fn shell(cx: &mut TestAppContext) -> (Entity<Shell>, Rc<Recorder>) {
        let host = Rc::new(Recorder::default());
        let shell = cx.new(|cx| Shell::new(host.clone(), cx));
        shell.update(cx, |shell, cx| {
            let space = (1, "Home".into(), None, 1, "".into(), "".into(), "".into());
            shell.set_spaces(vec![space], cx);
            shell.set_space(1, cx);
            shell.set_tabs(
                1,
                Vec::new(),
                vec![1, 2],
                Vec::new(),
                Folders::default(),
                cx,
            );
            shell.set_selected(1, cx);
        });
        host.take();
        (shell, host)
    }

    fn tv() -> Cast {
        let device = CastDevice {
            id: "cast:1".into(),
            name: "Living Room".into(),
            state: CastState::Available,
            status: "".into(),
        };
        Cast {
            header: "Cast tab".into(),
            devices: vec![device],
        }
    }

    #[gpui::test]
    fn the_cast_card_is_the_shown_tab_s_until_it_closes(cx: &mut TestAppContext) {
        let (shell, host) = shell(cx);
        shell.update(cx, |shell, cx| {
            shell.run(Command::Cast, "ui", cx);
            assert_eq!(host.take(), ["cast 1"]);
            shell.set_cast(2, Some(tv()), cx);
            assert!(shell.cast.is_none(), "another tab's dialog took the card");
            shell.set_cast(1, Some(tv()), cx);
            assert_eq!(shell.cast.as_ref().map(|(tab, _)| *tab), Some(1));
            shell.run(Command::Cast, "ui", cx);
            assert_eq!(host.take(), ["cast close"]);
            assert!(shell.cast.is_none());
            shell.set_cast(1, Some(tv()), cx);
            shell.set_selected(2, cx);
            assert!(host.take().contains(&"cast close".to_owned()));
            assert!(shell.cast.is_none());
        });
    }
}
