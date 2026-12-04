use gpui::SharedString;

use crate::shell::{MakerMark, MenuEntry};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct TaskAgent {
    pub id: SharedString,
    pub name: SharedString,
    pub model: Option<SharedString>,
    pub model_id: String,
    pub default_id: Option<String>,
    pub models: Vec<(String, String)>,
    pub efforts: Vec<(String, Vec<&'static str>)>,
    pub resets: Option<SharedString>,
}

impl TaskAgent {
    pub fn efforts(&self, model: &str) -> &[&'static str] {
        let model = match model.is_empty() {
            true => self.default_id.as_deref().unwrap_or_default(),
            false => model,
        };
        let of = |id: &str| (self.efforts.iter()).find(|(each, _)| each == id);
        of(model)
            .or_else(|| of(""))
            .map_or(&[], |(_, levels)| levels)
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct TaskAgents {
    pub agents: Vec<TaskAgent>,
    pub known: bool,
    pub signed_out: Vec<(SharedString, SharedString)>,
    pub first: Option<SharedString>,
}

pub fn account_agents(accounts: &[crate::agents::turns::run::Account]) -> Vec<TaskAgent> {
    let agent = |account: &crate::agents::turns::run::Account| {
        let first = account.models.first();
        TaskAgent {
            id: account.id.clone().into(),
            name: account.maker.clone().into(),
            model: first.map(|model| model.name.clone().into()),
            model_id: String::new(),
            default_id: first.map(|model| model.id.clone()),
            models: (account.models.iter())
                .map(|model| (model.id.clone(), model.name.clone()))
                .collect(),
            efforts: (account.models.iter())
                .map(|model| {
                    let levels = model.caps.efforts.iter();
                    let levels = levels.filter_map(|each| crate::agents::task::level(each));
                    (model.id.clone(), levels.collect())
                })
                .collect(),
            resets: None,
        }
    };
    accounts.iter().map(agent).collect()
}

pub fn offered(agents: &crate::agents::Agents) -> TaskAgents {
    let listed = (agents.ask_agents().into_iter()).map(|agent| TaskAgent {
        id: agent.cli.id().into(),
        name: agent.cli.name().into(),
        model: agents.task_model_name(agent.cli),
        model_id: agents.task_model(agent.cli).to_string(),
        default_id: agents.task_default_id(agent.cli).map(str::to_string),
        models: agents.task_models(agent.cli),
        efforts: vec![(String::new(), agent.cli.caps().efforts.to_vec())],
        resets: agent.resets,
    });
    let accounts = account_agents(agents.loop_accounts());
    let signed_out = (agents.signed_out_agents().into_iter())
        .map(|cli| (cli.id().into(), cli.name().into()))
        .collect();
    TaskAgents {
        agents: listed.chain(accounts).collect(),
        known: agents.task_agents_known(),
        signed_out,
        first: (agents.threads())
            .then(|| agents.default_task_agent())
            .flatten()
            .map(|cli| cli.id().into()),
    }
}

pub fn thread_choices(
    agents: &TaskAgents,
    on: &(SharedString, String),
) -> (Vec<MenuEntry>, Vec<ModelPick>) {
    let ready = TaskAgents {
        signed_out: Vec::new(),
        ..agents.clone()
    };
    model_choices(&ready, Some(on), false)
}

pub fn mark(agent: &TaskAgent) -> Option<MakerMark> {
    crate::agents::provider::mark(&agent.id)
}

pub fn next_model(picked: Option<&(SharedString, String)>, agent: &TaskAgent) -> String {
    let picked = picked.filter(|(on, _)| *on == agent.id).map(|(_, id)| id);
    let id = picked.unwrap_or(&agent.model_id);
    match agent.models.iter().any(|(each, _)| each == id) {
        true => id.clone(),
        false => String::new(),
    }
}

pub fn model_words(agent: &TaskAgent, id: &str) -> String {
    let id = match id.is_empty() {
        true => agent.default_id.as_deref().unwrap_or_default(),
        false => id,
    };
    match agent.models.iter().find(|(each, _)| each == id) {
        Some((_, name)) => format!("{} · {name}", agent.name),
        None => crate::agents::provider::caps(&agent.id)
            .map_or_else(|| agent.name.to_string(), |caps| caps.assistant.to_string()),
    }
}

pub fn named(agents: &TaskAgents, picked: Option<&(SharedString, String)>) -> Option<SharedString> {
    let listed = |id: &SharedString| {
        !agents.known
            || agents.agents.iter().any(|agent| agent.id == *id)
            || agents.signed_out.iter().any(|(each, _)| each == id)
    };
    (picked.map(|(id, _)| id).filter(|id| listed(id)))
        .or(agents.first.as_ref())
        .or(agents.agents.first().map(|agent| &agent.id))
        .cloned()
}

pub fn starts_on<'a>(
    agents: &'a TaskAgents,
    picked: Option<&(SharedString, String)>,
) -> Option<&'a TaskAgent> {
    let named = named(agents, picked)?;
    let agent = agents.agents.iter().find(|agent| agent.id == named)?;
    match agent.resets {
        None => Some(agent),
        Some(_) => agents.agents.iter().find(|agent| agent.resets.is_none()),
    }
}

pub fn sign_in_words(
    agents: &TaskAgents,
    picked: Option<&(SharedString, String)>,
) -> (Option<MakerMark>, String) {
    let signed_out = named(agents, picked)
        .filter(|id| agents.signed_out.iter().any(|(each, _)| each == id))
        .and_then(|id| crate::agents::runner::Cli::from_id(&id));
    match signed_out {
        Some(cli) => (
            crate::agents::provider::mark(cli.id()),
            crate::agents::sign_in::Offer::SignIn
                .label(cli)
                .unwrap_or_else(|| SIGN_IN.to_string()),
        ),
        None => (None, SIGN_IN.to_string()),
    }
}

pub fn model_choices(
    agents: &TaskAgents,
    picked: Option<&(SharedString, String)>,
    to_settings: bool,
) -> (Vec<MenuEntry>, Vec<ModelPick>) {
    let (on, chosen) = match starts_on(agents, picked) {
        Some(agent) => (Some(agent.id.clone()), Some(next_model(picked, agent))),
        None => (None, None),
    };
    let mut items = vec![MenuEntry::search(SEARCH_MODELS)];
    let mut picks: Vec<ModelPick> = vec![ModelPick::Nothing];
    let (mark, words) = sign_in_words(agents, picked);
    let first = (on.is_none())
        .then(|| named(agents, picked))
        .flatten()
        .filter(|id| agents.signed_out.iter().any(|(each, _)| each == id));
    if let Some(id) = &first {
        items.push(MenuEntry {
            maker_mark: mark,
            ..MenuEntry::named(words, true).offer().out()
        });
        picks.push(ModelPick::SignIn(id.clone()));
    }
    let label = |id: &SharedString, name: &SharedString| -> SharedString {
        match crate::agents::runner::Cli::from_id(id) {
            Some(cli) => crate::settings_rows::assistant_name(cli).into(),
            None => name.clone(),
        }
    };
    for agent in &agents.agents {
        items.push(heading(label(&agent.id, &agent.name)));
        picks.push(ModelPick::Nothing);
        let at_limit = agent
            .resets
            .clone()
            .map(|resets| format!("Limit resets {resets}"));
        let checked = chosen.as_deref().filter(|_| on.as_ref() == Some(&agent.id));
        let caps = match crate::agents::provider::caps(&agent.id) {
            Some(caps) => caps.into(),
            None => crate::agents::provider::Group {
                mark: None,
                maker: &agent.name,
                assistant: &agent.name,
            },
        };
        let listing = crate::agents::ready::Models {
            listed: agent.models.clone(),
            default_id: agent.default_id.clone(),
            ..Default::default()
        };
        let (ids, entries) =
            crate::agents::task::model_rows(checked.unwrap_or("\0"), caps, &listing, 0);
        for (id, entry) in ids.into_iter().zip(entries) {
            let Some(id) = id else { continue };
            let entry = MenuEntry {
                enabled: at_limit.is_none(),
                detail: at_limit.clone().map(Into::into).or(entry.detail.clone()),
                over: false,
                ..entry
            };
            items.push(entry);
            picks.push(ModelPick::Model(agent.id.clone(), id));
        }
    }
    for (id, name) in (agents.signed_out.iter()).filter(|(id, _)| first.as_ref() != Some(id)) {
        items.push(heading(label(id, name)));
        picks.push(ModelPick::Nothing);
        items.push(MenuEntry::named(SIGN_IN, true).offer().out());
        picks.push(ModelPick::SignIn(id.clone()));
    }
    if to_settings {
        items.push(MenuEntry::line());
        picks.push(ModelPick::Nothing);
        items.push(MenuEntry::named(SETTINGS, true).kept().out());
        picks.push(ModelPick::Settings);
    }
    (items, picks)
}

fn heading(title: SharedString) -> MenuEntry {
    MenuEntry {
        header: true,
        ..MenuEntry::named(title, false)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum ModelPick {
    Nothing,
    Model(SharedString, String),
    SignIn(SharedString),
    Settings,
}

pub(crate) const SIGN_IN: &str = "Sign In";
const SETTINGS: &str = "Settings";
const SEARCH_MODELS: &str = "Search models";

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agents::provider::{PROVIDERS, caps};

    #[test]
    fn the_triggers_mark_is_its_makers_as_the_menus_rows_have_it() {
        let agent = |id: &str| TaskAgent {
            id: id.to_string().into(),
            ..TaskAgent::default()
        };
        for each in PROVIDERS {
            assert_eq!(
                mark(&agent(each.id)),
                crate::agents::provider::mark(each.id),
                "{}",
                each.id
            );
            assert!(mark(&agent(each.id)).is_some(), "{}", each.id);
        }
        assert_eq!(mark(&agent("someone-else")), None);
        assert!(caps("someone-else").is_none());
    }
}
