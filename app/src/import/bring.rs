use gpui::Context;

use super::{ImportView, Step};

impl ImportView {
    pub(crate) fn stop_bringing(&mut self, cx: &mut Context<Self>) {
        self.cancel(cx);
        if let Step::Cancelled { source, picked, .. } = &self.step {
            let (source, picked) = (*source, picked.clone());
            self.kept = Some((source, picked));
            self.pick(source, cx);
        }
    }
}
