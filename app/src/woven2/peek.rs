use std::rc::Rc;

use browser::navigator::Navigator;
use browser::shell::{Browser, Command};
use browser::{link_preview, log};
use gpui::{App, SharedString};
use woven_ui::peek::{Peek, PeekAction, PeekHost, PeekKind};

use super::live::host_of;
use crate::bc;

pub(super) struct PeekGlue {
    pub(super) window: bc::bc_id,
}

pub(super) fn link(url: &str) -> Peek {
    Peek {
        kind: PeekKind::Link,
        host: host_of(url).into(),
        url: url.into(),
    }
}

impl PeekHost for PeekGlue {
    fn peek(&self, action: PeekAction, peek: &Peek, cx: &mut App) {
        let Some((shell, engine, _)) = super::live(self.window) else {
            return;
        };
        log!("browser: ui2 peek {action:?} {:?}", peek.kind);
        if peek.kind == PeekKind::OAuth {
            shell.update(cx, |shell, cx| shell.run(Command::CloseWindow, "ui2", cx));
            return;
        }
        let over = shell.read(cx).selected();
        match action {
            PeekAction::Split if over != 0 => {
                engine.open_split_at(&peek.url, over, false, false, cx)
            }
            PeekAction::OpenTab => Navigator::open_url(engine.as_ref(), &peek.url, cx),
            PeekAction::Split | PeekAction::Close => {}
        }
        if !link_preview::close_over(self.window, over, cx) {
            peeked(self.window, None, cx);
        }
    }
}

pub(crate) fn peeked(window: bc::bc_id, url: Option<SharedString>, cx: &mut App) {
    if super::live(window).is_none() {
        return;
    }
    let shown = url.map(|url| link(&url));
    let glue: Rc<dyn PeekHost> = Rc::new(PeekGlue { window });
    super::pill::peek(window, shown, glue, cx);
}

pub(super) fn oauth(window: bc::bc_id, host: &str, title: SharedString, cx: &mut App) {
    log!("browser: ui2 oauth card {}", title.len());
    let shown = Peek {
        kind: PeekKind::OAuth,
        host: host.into(),
        url: "".into(),
    };
    super::pill::peek(window, Some(shown), Rc::new(PeekGlue { window }), cx);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_link_peek_names_the_site_it_opens() {
        let peek = link("https://www.docs.example/guide?x=1");
        assert_eq!(peek.kind, PeekKind::Link);
        assert_eq!(&*peek.host, "docs.example");
        assert_eq!(&*peek.url, "https://www.docs.example/guide?x=1");
        assert_eq!(
            woven_ui::peek::actions(PeekKind::OAuth),
            [PeekAction::Close],
            "an OAuth card can only be dismissed"
        );
    }
}
