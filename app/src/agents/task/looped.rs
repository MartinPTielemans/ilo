use futures::StreamExt;
use gpui::Context;

use super::super::kept::{self, cards};
use super::super::model::{Item, Listed};
use super::super::turns::run::{self, Account, Looped, Start};
use super::super::{Agents, Event, tools};
use super::{Failure, State, runner};

impl Agents {
    pub fn loop_accounts(&self) -> &[Account] {
        match self.threads() {
            true => &self.tasks.accounts,
            false => &[],
        }
    }

    pub fn loop_road(&self, account: &str, model: Option<&str>) -> Option<super::Road> {
        let account = self
            .loop_accounts()
            .iter()
            .find(|each| each.id == account)?;
        let model = match model.filter(|id| !id.is_empty()) {
            Some(id) => account.model(id)?,
            None => account.models.first()?,
        };
        Some(super::Road::Loop {
            account: account.id.clone(),
            model: model.id.clone(),
        })
    }

    pub(super) fn loop_account(&self, id: &str) -> Option<&Account> {
        self.tasks.accounts.iter().find(|each| each.id == id)
    }

    pub(super) fn loop_model(&self, account: &str, model: &str) -> Option<&Listed> {
        self.loop_account(account)?.model(model)
    }

    pub(super) fn launch_loop(
        &mut self,
        agent: &str,
        account: &str,
        model: &str,
        first: &str,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(task) = self.task(agent) else {
            return false;
        };
        let card = (self.tasks.kept.of(agent))
            .filter(|_| task.transcript.is_none())
            .map(|record| record.card.clone());
        if let (Some(card), Some(root)) = (card, self.cards_root()) {
            let (answer, read) = futures::channel::oneshot::channel();
            let job = cards::Job::ReadTranscript(root, card, answer);
            self.tasks.card_jobs.ask(job, cx.background_executor());
            if let Some(task) = self.task_mut(agent) {
                task.copying = true;
            }
            let (agent, account, model, first) = (
                agent.to_string(),
                account.to_string(),
                model.to_string(),
                first.to_string(),
            );
            cx.spawn(async move |agents, cx| {
                let items = read.await.ok().flatten();
                _ = agents.update(cx, |agents, cx| {
                    let Some(task) = agents.task_mut(&agent) else {
                        return;
                    };
                    task.copying = false;
                    task.transcript = Some(items.unwrap_or_default());
                    if task.state != State::Working || task.process.is_some() {
                        return;
                    }
                    let first = match task.told.take() {
                        Some(told) => format!("{first}\n\n{told}"),
                        None => first,
                    };
                    agents.launch_loop(&agent, &account, &model, &first, cx);
                });
            })
            .detach();
            return true;
        }
        let road = super::Road::Loop {
            account: account.into(),
            model: model.into(),
        };
        let other_road = (self.tasks.kept.of(agent)).map(|record| record.road != road);
        let root = self.kept_root().filter(|_| !self.private_thread(agent));
        match (root, other_road) {
            (Some(_), None) => self.kept_started(agent, road, &kept::Keep::New(kept::Id::new())),
            (Some(root), Some(true)) => {
                if let Some(record) = self.tasks.kept.of_mut(agent) {
                    record.road = road;
                }
                self.tasks.kept.write(&root);
            }
            _ => {}
        }
        let Some(task) = self.task(agent) else {
            return false;
        };
        let your_tabs = self.your_tabs();
        let instructions = format!(
            "{}\n\n{}",
            tools::INSTRUCTIONS,
            tools::task_instructions(task.tier, your_tabs)
        );
        let effort = task.effort.clone();
        let history = task.transcript.clone().unwrap_or_default();
        let kept = (history, true);
        match self.start_looped(
            agent,
            (account, model),
            instructions,
            effort,
            kept,
            first,
            cx,
        ) {
            Ok(looped) => {
                if let Some(task) = self.task_mut(agent) {
                    task.process = Some(runner::Running::Loop(looped));
                }
                true
            }
            Err(why) => {
                self.fail(agent, Failure::Other(why), cx);
                false
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn start_looped(
        &mut self,
        agent: &str,
        (account, model): (&str, &str),
        instructions: String,
        effort: Option<String>,
        (history, keeps): (Vec<Item>, bool),
        first: &str,
        cx: &mut Context<Self>,
    ) -> Result<Looped, String> {
        let couldnt = format!("{model} couldn't start.");
        let Some(account) = self.loop_account(account) else {
            return Err(couldnt);
        };
        let Some(listed) = account.model(model).cloned() else {
            return Err(couldnt);
        };
        let start = Start {
            agent: agent.into(),
            maker: account.maker.clone(),
            wire: account.wire,
            endpoint: account.endpoint.clone(),
            effort: effort.filter(|level| listed.caps.efforts.contains(level)),
            model: listed,
            instructions,
            tools: run::tools(&tools::listed(agent, self.your_tabs())),
            history,
            keeps,
        };
        let (events, calls) = (self.task_events(cx), self.loop_calls(cx));
        Looped::start(start, first, events, calls).map_err(|error| {
            log!("browser: {agent} couldn't start in the loop: {error}");
            couldnt
        })
    }

    pub(super) fn kept_transcript(
        &mut self,
        agent: &str,
        items: Vec<Item>,
        cx: &mut Context<Self>,
    ) {
        let card = (self.tasks.kept.of(agent)).map(|record| record.card.clone());
        let Some(task) = self.task_mut(agent) else {
            return;
        };
        task.transcript = Some(items.clone());
        if let (Some(card), Some(root)) = (card, self.cards_root()) {
            let job = cards::Job::Transcript(root, card, items);
            self.tasks.card_jobs.ask(job, cx.background_executor());
        }
    }

    pub(in crate::agents) fn thread_keeps(&self, agent: &str, cx: &gpui::App) -> bool {
        let thread = super::super::strand_parent(agent).unwrap_or(agent);
        let Some(task) = self.task(thread).or_else(|| self.task(agent)) else {
            return true;
        };
        (self.pages(task, cx).into_iter()).all(|tab| self.keeps_picture(tab, cx))
    }

    fn loop_calls(
        &mut self,
        cx: &mut Context<Self>,
    ) -> futures::channel::mpsc::UnboundedSender<Event> {
        if let Some((calls, _)) = &self.tasks.calls {
            return calls.clone();
        }
        let (calls, mut handed) = futures::channel::mpsc::unbounded();
        let reading = cx.spawn(async move |agents, cx| {
            while let Some(event) = handed.next().await {
                if (agents.update(cx, |agents, cx| agents.handle(event, cx))).is_err() {
                    return;
                }
            }
        });
        self.tasks.calls = Some((calls.clone(), reading));
        calls
    }
}
