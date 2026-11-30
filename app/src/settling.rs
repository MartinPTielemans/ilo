use std::time::Duration;
use std::time::Instant;

use gpui::{App, Task};

pub const SETTLING: Duration = Duration::from_millis(500);

#[derive(Default)]
pub struct Settling {
    from: Option<Instant>,
    _logged: Option<Task<()>>,
}

impl Settling {
    pub fn start(&mut self, what: String, cx: &App) {
        let executor = cx.background_executor();
        self.from = Some(executor.now() + SETTLING);
        let settled = executor.timer(SETTLING);
        self._logged = Some(cx.foreground_executor().spawn(async move {
            settled.await;
            log!("browser: {what} takes input");
        }));
    }

    pub fn settled(&self, cx: &App) -> bool {
        self.from
            .is_some_and(|from| cx.background_executor().now() >= from)
    }
}
