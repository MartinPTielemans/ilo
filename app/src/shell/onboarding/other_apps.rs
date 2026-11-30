use std::time::Instant;

use gpui::{
    AnyElement, ClipboardItem, Context, FontWeight, MouseButton, PathBuilder, Rgba, SharedString,
    Window, accesskit::Role, canvas, div, point, prelude::*, px, rgb, svg,
};

use super::card::{self, Inks};
use super::{Shell, Step, Switch, arrive, cubic_bezier, lerp, opt_in_frame};
use crate::agents::task::{Card, Dot, Wait, Word};
use crate::agents::{Agents, Client, cli, named};
use crate::settings_rows::named_button;
use crate::shell::PLATE_INSET;
use crate::shell::task_cards::Form;
use crate::tokens::shell::onboarding::card as t;
use crate::tokens::shell::task_card as thread;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Progress {
    Off,
    Working,
    Done,
}

impl Progress {
    pub(super) fn label(self, switch: Switch) -> &'static str {
        match (switch, self) {
            (Switch::Command, Progress::Off) => "Install",
            (Switch::Command, Progress::Working) => "Installing…",
            (Switch::Command, Progress::Done) => "Installed",
            (_, Progress::Off) => "Connect",
            (_, Progress::Working) => "Connecting…",
            (_, Progress::Done) => "Connected",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Cord {
    Faint,
    Tying(Instant),
    Tied,
    Falling(Instant),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Arrival {
    Outline,
    Coming(Instant),
    Here,
    Going(Instant),
}

#[derive(Clone, Debug)]
pub(super) struct Motion {
    seen: [Option<Progress>; 2],
    pub(super) cords: [Cord; 2],
    pub(super) card: Arrival,
    pub(super) moving: bool,
}

impl Default for Motion {
    fn default() -> Self {
        Motion {
            seen: [None; 2],
            cords: [Cord::Faint; 2],
            card: Arrival::Outline,
            moving: false,
        }
    }
}

#[derive(Clone, Copy)]
struct Times {
    still: bool,
}

impl Times {
    fn travel(self) -> f32 {
        match self.still {
            true => t::WAYS_STILL_FADE,
            false => t::WAYS_DRAW + t::WAYS_BEAD[1],
        }
    }

    fn arrival(self) -> f32 {
        t::WAYS_DONE
    }
}

fn typing(plate: &(SharedString, SharedString)) -> f32 {
    let [each, gap] = t::WAYS_TYPE;
    let first = plate.0.chars().count() as f32 * each;
    let second = plate.1.chars().count() as f32 * each;
    match first > 0. {
        true => first + gap + second,
        false => second,
    }
}

impl Motion {
    fn follow(
        &mut self,
        now: [Progress; 2],
        typed: [f32; 2],
        visible: bool,
        at: Instant,
        times: Times,
        since: impl Fn(Instant) -> f32,
    ) -> Vec<(usize, Progress)> {
        let mut changed = Vec::new();
        for (way, &progress) in now.iter().enumerate() {
            match self.seen[way] {
                None => {
                    if progress == Progress::Done {
                        self.cords[way] = Cord::Tied;
                        self.card = Arrival::Here;
                    }
                }
                Some(was) if was == progress => continue,
                Some(_) if progress == Progress::Done && !visible => continue,
                Some(_) if progress == Progress::Done => {
                    self.cords[way] = Cord::Tying(at);
                    if matches!(self.card, Arrival::Outline | Arrival::Going(_)) {
                        self.card = Arrival::Coming(at);
                    }
                }
                Some(Progress::Done) => self.cords[way] = Cord::Falling(at),
                Some(_) => {}
            }
            self.seen[way] = Some(progress);
            changed.push((way, progress));
        }
        let tied = (self.cords.iter()).any(|cord| matches!(cord, Cord::Tying(_) | Cord::Tied));
        if !tied && matches!(self.card, Arrival::Coming(_) | Arrival::Here) {
            self.card = Arrival::Going(at);
        }
        for (way, cord) in self.cords.iter_mut().enumerate() {
            *cord = match *cord {
                Cord::Tying(from) if since(from) >= times.travel().max(typed[way]) => Cord::Tied,
                Cord::Falling(from) if since(from) >= t::WAYS_FALL => Cord::Faint,
                cord => cord,
            };
        }
        self.card = match self.card {
            Arrival::Coming(from) if since(from) >= times.travel() + times.arrival() => {
                Arrival::Here
            }
            Arrival::Going(from) if since(from) >= t::WAYS_FALL => Arrival::Outline,
            card => card,
        };
        self.moving = (self.cords.iter())
            .any(|cord| matches!(cord, Cord::Tying(_) | Cord::Falling(_)))
            || matches!(self.card, Arrival::Coming(_) | Arrival::Going(_));
        changed
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Way {
    pub(super) on: bool,
    pub(super) progress: Progress,
    pub(super) line: SharedString,
    pub(super) plate: (SharedString, SharedString),
    pub(super) small: SharedString,
    pub(super) copies: Option<SharedString>,
}

pub(super) fn command(agents: &Agents) -> Way {
    let progress = match (
        agents.is_connected(Client::Command),
        agents.is_pending(Client::Command),
    ) {
        (_, true) => Progress::Working,
        (true, false) => Progress::Done,
        (false, false) => Progress::Off,
    };
    let on = progress != Progress::Off;
    let found = named(&agents.skill_programs());
    let flatpak = agents.command_flatpak_line();
    let windows = agents.command_windows_folder();
    let detail = cli::detail(
        agents.command_state(),
        flatpak.as_deref(),
        windows.as_deref(),
    );
    let line = Switch::Command.words().1;
    let plate = command_plate();
    match (on, detail.export) {
        (true, Some(export)) if agents.is_connected(Client::Command) => {
            let kept = named(&agents.skills());
            Way {
                on,
                progress,
                line: detail.line.into(),
                plate: (SharedString::default(), export.clone().into()),
                small: match kept.is_empty() {
                    true => SharedString::default(),
                    false => format!("Skill added for {kept}.").into(),
                },
                copies: Some(export.into()),
            }
        }
        (false, _) if agents.failure(Client::Command).is_some() => Way {
            on,
            progress,
            line,
            plate,
            small: COULDNT_INSTALL.into(),
            copies: None,
        },
        _ => Way {
            on,
            progress,
            line,
            plate,
            small: match cfg!(unix) && flatpak.is_none() {
                true => skill_line(&found),
                false => SharedString::default(),
            },
            copies: None,
        },
    }
}

fn command_plate() -> (SharedString, SharedString) {
    let command = cli::LINK;
    (
        format!("using the {command} skill").into(),
        format!("$ {command} open islandferries.example").into(),
    )
}

fn skill_line(found: &str) -> SharedString {
    format!("A skill tells {found} when to use it.").into()
}

fn mcp_plate() -> (SharedString, SharedString) {
    (
        format!("tools  {} · open_tab · read_page …", cli::LINK).into(),
        "read_page { tab: 2 }".into(),
    )
}

pub(super) fn untouched(found: &[Client]) -> [Way; 2] {
    let way = |switch: Switch, plate, small| Way {
        on: false,
        progress: Progress::Off,
        line: switch.words().1,
        plate,
        small,
        copies: None,
    };
    [
        way(Switch::Command, command_plate(), skill_line(&named(found))),
        way(
            Switch::Mcp,
            mcp_plate(),
            format!("Connects {}.", named(found)).into(),
        ),
    ]
}

pub(super) const COULDNT_INSTALL: &str = "Couldn't install the command.";

pub(super) fn mcp(agents: &Agents) -> Way {
    let apps = agents.skill_programs();
    let connected: Vec<Client> = (apps.iter().copied())
        .filter(|app| agents.is_connected(*app))
        .collect();
    let pending = apps.iter().any(|app| agents.is_pending(*app));
    let progress = match (pending, connected.is_empty()) {
        (true, _) => Progress::Working,
        (false, false) => Progress::Done,
        (false, true) => Progress::Off,
    };
    let on = progress != Progress::Off;
    let failed: Vec<Client> = (apps.iter().copied())
        .filter(|app| {
            agents.failure(*app).is_some() && !agents.is_connected(*app) && !agents.is_pending(*app)
        })
        .collect();
    let small = match (on, failed.is_empty(), connected.is_empty()) {
        (false, false, _) => format!("Couldn't connect {}.", named(&failed)),
        (true, false, false) => format!(
            "Connected {}. {} failed.",
            named(&connected),
            named(&failed)
        ),
        _ => format!("Connects {}.", named(&apps)),
    };
    Way {
        on,
        progress,
        line: Switch::Mcp.words().1,
        plate: mcp_plate(),
        small: small.into(),
        copies: None,
    }
}

impl Shell {
    pub(super) fn onboarding_way(&mut self, switch: Switch, cx: &mut Context<Self>) {
        let Some(agents) = crate::agents::global(cx) else {
            return;
        };
        let ways = move |agents: &Agents| match switch {
            Switch::Command => vec![Client::Command],
            _ => agents.skill_programs(),
        };
        cx.defer(move |cx| {
            agents.update(cx, |agents, cx| {
                let ways = ways(agents);
                agents.connect_for_outside(&ways, cx);
            });
        });
    }

    pub(super) fn ways_now(&mut self, window: &Window, cx: &mut Context<Self>) -> Option<[Way; 2]> {
        let ways = match crate::agents::global(cx) {
            Some(agents) => {
                let agents = agents.read(cx);
                [command(agents), mcp(agents)]
            }
            None if self.onboarding.as_ref()?.shown_apps => {
                untouched(&[Client::ClaudeCode, Client::Codex])
            }
            None => return None,
        };
        let still = crate::motion::still(cx);
        let visible = window.is_visible();
        let onboarding = self.onboarding.as_mut()?;
        let at = onboarding.clock.now();
        let clock = onboarding.clock.clone();
        let since = move |from: Instant| clock.now().saturating_duration_since(from).as_secs_f32();
        let typed = [typing(&ways[0].plate), typing(&ways[1].plate)];
        let progress = [ways[0].progress, ways[1].progress];
        let coming = matches!(onboarding.ways.card, Arrival::Coming(_));
        let changed =
            (onboarding.ways).follow(progress, typed, visible, at, Times { still }, since);
        if coming && onboarding.ways.card == Arrival::Here {
            log!("browser: onboarding sidebar card came");
        }
        if onboarding.ways.moving {
            window.request_animation_frame();
        }
        for (way, progress) in changed {
            let switch = [Switch::Command, Switch::Mcp][way];
            log!(
                "browser: onboarding {} {}",
                switch.name(),
                progress.label(switch)
            );
        }
        Some(ways)
    }

    pub(super) fn other_apps_ways(
        &self,
        ways: Option<[Way; 2]>,
        inks: Inks,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some([command, mcp]) = ways else {
            return div().into_any_element();
        };
        let [top, width, height, gap, _] = t::WAYS;
        let grow = if command.copies.is_some() {
            t::WAY_GROW
        } else {
            0.
        };
        let height = height + grow;
        let left = (t::WIDTH - 2. * width - gap) / 2.;
        let mono = crate::face::mono(&cx.text_system().all_font_names());
        let first = (crate::agents::global(cx))
            .and_then(|agents| agents.read(cx).skill_programs().first().copied());
        let picture = self.ways_picture(first, top + height, inks, cx);
        div()
            .absolute()
            .inset_0()
            .child(picture)
            .child(
                card::at(left, top)
                    .flex()
                    .gap(px(gap))
                    .child(self.way_card(Switch::Command, command, height, inks, mono, cx))
                    .child(self.way_card(Switch::Mcp, mcp, height, inks, mono, cx)),
            )
            .into_any_element()
    }

    fn way_control(
        &self,
        switch: Switch,
        progress: Progress,
        inks: Inks,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let label = progress.label(switch);
        let a11y = self.a11y;
        let still = crate::motion::still(cx);
        let id = match switch {
            Switch::Command => "way-command",
            _ => "way-mcp",
        };
        let done = |glyph: AnyElement| {
            div()
                .id(id)
                .flex_none()
                .flex()
                .items_center()
                .gap(px(t::WAY_DONE_GAP))
                .text_size(px(t::BUTTON_TEXT))
                .font_weight(FontWeight::MEDIUM)
                .text_color(inks.text_2())
                .when(a11y, |words| words.role(Role::Label).aria_label(label))
                .child(glyph)
                .child(label)
        };
        match progress {
            Progress::Off => card::quiet(id, label.into(), inks)
                .tab_index(0)
                .focus_from_keys_only()
                .when(a11y, |button| named_button(button, label))
                .on_click(cx.listener(move |shell, _, _, cx| {
                    cx.stop_propagation();
                    shell.onboarding_switch(switch, cx);
                }))
                .into_any_element(),
            Progress::Working => done(ring(id, inks.text(1.), still)).into_any_element(),
            Progress::Done => done(
                svg()
                    .path("icons/check.svg")
                    .flex_none()
                    .size(px(thread::GLYPH))
                    .text_color(inks.text(1.))
                    .into_any_element(),
            )
            .into_any_element(),
        }
    }

    fn way_card(
        &self,
        switch: Switch,
        way: Way,
        height: f32,
        inks: Inks,
        mono: &'static str,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let (settled, frames) = match self.onboarding.as_ref() {
            Some(onboarding) => (onboarding.settled, onboarding.frames.clone()),
            None => (false, Default::default()),
        };
        let way_at = match switch {
            Switch::Command => 0,
            _ => 1,
        };
        let cord = (self.onboarding.as_ref())
            .map_or(Cord::Faint, |onboarding| onboarding.ways.cords[way_at]);
        let [_, width, _, _, radius] = t::WAYS;
        let [inset_top, inset_side] = t::WAY_INSET;
        let [plate, plate_radius, glyph, glyph_gap, name_size] = t::WAY_GLYPH;
        let [line_gap, line_size, line_line] = t::WAY_LINE;
        let [
            box_gap,
            box_width,
            box_height,
            box_radius,
            box_top,
            box_side,
            mono_size,
            mono_line,
        ] = t::WAY_PLATE;
        let [small_gap, small_size, small_line] = t::WAY_SMALL;
        let name = switch.words().0;
        let icon = match switch {
            Switch::Command => "icons/terminal.svg",
            _ => "icons/cable.svg",
        };
        let control = div()
            .relative()
            .flex_none()
            .child(self.way_control(switch, way.progress, inks, cx))
            .child(opt_in_frame(frames.clone(), switch, "button", settled));
        let ground = match inks.light {
            true => inks.text(t::LIGHT_FIELD),
            false => rgb(t::WAY_PLATE_FILL),
        };
        let still = crate::motion::still(cx);
        let typed = match cord {
            Cord::Faint | Cord::Falling(_) => Some(0.),
            Cord::Tying(from) if !still => Some(self.onboarding_secs_since(from)),
            _ => None,
        };
        let [each, gap] = t::WAYS_TYPE;
        let (first, second) = way.plate.clone();
        let first_takes = match first.is_empty() {
            true => 0.,
            false => first.chars().count() as f32 * each + gap,
        };
        let plate_line = |text: SharedString, alpha: f32, from: f32| {
            let shown = typed.map_or(usize::MAX, |typed| {
                ((typed - from) / each).floor().max(0.) as usize
            });
            let split = (text.char_indices())
                .nth(shown)
                .map_or(text.len(), |(at, _)| at);
            let (lit, faint) = text.split_at(split);
            div()
                .h(px(mono_line))
                .flex()
                .whitespace_nowrap()
                .overflow_hidden()
                .child(
                    div()
                        .text_color(inks.text(alpha))
                        .child(SharedString::from(lit.to_string())),
                )
                .child(
                    div()
                        .text_color(inks.text(alpha * t::WAY_OFF))
                        .child(SharedString::from(faint.to_string())),
                )
        };
        let copied = (self.onboarding.as_ref())
            .and_then(|onboarding| onboarding.copied)
            .is_some_and(|at| self.onboarding_secs_since(at) < t::WAY_COPIED);
        let copy = way.copies.clone().map(|line| {
            div()
                .id("copy-command-line")
                .flex_none()
                .text_color(inks.text_2())
                .hover(move |style| style.text_color(inks.text(1.)))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(cx.listener(move |shell, _, _, cx| {
                    cx.stop_propagation();
                    cx.write_to_clipboard(ClipboardItem::new_string(line.to_string()));
                    shell.onboarding_copied(cx);
                }))
                .child(if copied { "Copied" } else { "Copy Line" })
        });
        div()
            .id(switch.name())
            .relative()
            .flex_none()
            .w(px(width))
            .h(px(height))
            .rounded(px(radius))
            .bg(inks.group())
            .pt(px(inset_top))
            .px(px(inset_side))
            .flex()
            .flex_col()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .h(px(plate))
                    .flex()
                    .items_center()
                    .gap(px(glyph_gap))
                    .child(
                        div()
                            .flex_none()
                            .size(px(plate))
                            .rounded(px(plate_radius))
                            .bg(inks.button())
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(svg().path(icon).size(px(glyph)).text_color(inks.text(1.))),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_size(px(name_size))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(inks.text(1.))
                            .child(name),
                    )
                    .child(control),
            )
            .child(
                div()
                    .mt(px(line_gap))
                    .text_size(px(line_size))
                    .line_height(px(line_line))
                    .text_color(inks.text_2())
                    .child(way.line),
            )
            .child(
                div()
                    .mt(px(box_gap))
                    .w(px(box_width))
                    .h(px(box_height))
                    .flex_none()
                    .rounded(px(box_radius))
                    .bg(ground)
                    .pt(px(box_top))
                    .px(px(box_side))
                    .overflow_hidden()
                    .font_family(mono)
                    .text_size(px(mono_size))
                    .line_height(px(mono_line))
                    .when(!first.is_empty(), |plate| {
                        plate.child(plate_line(first, t::TEXT_3, 0.))
                    })
                    .child(plate_line(second, 1., first_takes)),
            )
            .child(
                div()
                    .mt(px(small_gap))
                    .w(px(box_width))
                    .flex()
                    .justify_between()
                    .gap(px(glyph_gap))
                    .text_size(px(small_size))
                    .line_height(px(small_line))
                    .text_color(inks.text(t::TEXT_3))
                    .child(div().min_w_0().child(way.small))
                    .children(copy),
            )
            .child(opt_in_frame(frames, switch, "row", settled))
    }

    fn ways_picture(
        &self,
        first: Option<Client>,
        bottom: f32,
        inks: Inks,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(onboarding) = self.onboarding.as_ref() else {
            return div().into_any_element();
        };
        let still = crate::motion::still(cx);
        let times = Times { still };
        let motion = onboarding.ways.clone();
        let since = |from: Instant| onboarding.secs_since(from);
        let [cord_width, knot_size, knot_y] = t::WAYS_CORD;
        let card_width = crate::tokens::shell::SIDEBAR_WIDTH;
        let [card_height, card_y, line_gap] = t::WAYS_CARD;
        let down = bottom - (t::WAYS[0] + t::WAYS[2]);
        let (knot_y, card_y) = (knot_y + down, card_y + down);
        let centre = t::WIDTH / 2.;
        let [_, width, _, gap, _] = t::WAYS;
        let left = (t::WIDTH - 2. * width - gap) / 2.;
        let froms = [
            (left + width / 2., bottom),
            (left + width + gap + width / 2., bottom),
        ];
        let knot = (centre, knot_y);
        let drop = ((centre, knot_y + knot_size / 2.), (centre, card_y));
        let cords = motion.cords.map(|cord| match cord {
            Cord::Faint => (0., 0., None),
            Cord::Tying(from) if still => (1., (since(from) / t::WAYS_STILL_FADE).min(1.), None),
            Cord::Tying(from) => {
                let at = since(from);
                let drawn = drawing(at / t::WAYS_DRAW);
                let run = (at - t::WAYS_DRAW) / t::WAYS_BEAD[1];
                (drawn, 1., (0. ..1.).contains(&run).then_some(run))
            }
            Cord::Tied => (1., 1., None),
            Cord::Falling(from) => (1., 1. - (since(from) / t::WAYS_FALL).min(1.), None),
        });
        let reached = (motion.cords.iter().zip(cords.iter())).any(|(cord, (drawn, lit, _))| {
            !matches!(cord, Cord::Faint) && *drawn >= 1. && *lit > 0.
        });
        let knot_ink = match reached {
            true => 1.,
            false => t::WAY_OFF,
        };
        let (shown, rise, finished) = match motion.card {
            Arrival::Outline => (0., 0., false),
            Arrival::Coming(from) => {
                let at = since(from) - times.travel();
                let [fade, height, moving] = t::WAYS_ARRIVE;
                match (at >= 0., still) {
                    (false, _) => (0., 0., false),
                    (true, true) => ((at / t::WAYS_STILL_FADE).min(1.), 0., false),
                    (true, false) => (
                        (at / fade).min(1.),
                        height * (1. - arrive(at / moving)),
                        false,
                    ),
                }
            }
            Arrival::Here => (1., 0., true),
            Arrival::Going(from) => (1. - (since(from) / t::WAYS_FALL).min(1.), 0., false),
        };
        let bead = (cords.iter()).find_map(|(_, _, run)| *run);
        let split = cord_share(froms[0], knot);
        let dropped = match bead {
            Some(run) if run > split => (run - split) / (1. - split),
            Some(_) => 0.,
            None => shown,
        };
        let bead_at = (cords.iter().enumerate()).find_map(|(way, (_, _, run))| {
            let run = (*run)?;
            Some(match run < split {
                true => cord_at(froms[way], knot, run / split),
                false => {
                    let along = (run - split) / (1. - split);
                    let (from, to) = drop;
                    (from.0, lerp(from.1, to.1, along))
                }
            })
        });
        let off = t::WAYS_CORD_OFF;
        let faint = inks.text(off);
        let lit = cords.map(|(drawn, ink, _)| (drawn, inks.text(lerp(off, 1., ink))));
        let drop_ink = inks.text(lerp(off, 1., dropped.clamp(0., 1.)));
        let cord_lines = canvas(
            |_, _, _| {},
            move |bounds, _, window, _| {
                let origin = bounds.origin;
                for (way, from) in froms.iter().enumerate() {
                    paint_cord(origin, *from, knot, 1., cord_width, faint, window);
                    let (drawn, ink) = lit[way];
                    if drawn > 0. {
                        paint_cord(origin, *from, knot, drawn, cord_width, ink, window);
                    }
                }
                let (from, to) = drop;
                paint_cord(origin, from, to, 1., cord_width, faint, window);
                if dropped > 0. {
                    paint_cord(
                        origin,
                        from,
                        to,
                        dropped.min(1.),
                        cord_width,
                        drop_ink,
                        window,
                    );
                }
            },
        )
        .absolute()
        .inset_0();
        let [bead_size, _] = t::WAYS_BEAD;
        let bead = bead_at.map(|(x, y)| {
            card::at(x - bead_size / 2., y - bead_size / 2.)
                .size(px(bead_size))
                .rounded_full()
                .bg(inks.text(1.))
                .children(self.place(Step::OtherApps, "bead"))
        });
        let name = first.map_or_else(SharedString::default, |first| named(&[first]).into());
        let thread_card = self.ways_line(name, shown, finished);
        div()
            .absolute()
            .inset_0()
            .child(cord_lines)
            .child(
                card::at(centre - knot_size / 2., knot_y - knot_size / 2.)
                    .child(card::whole_knot(knot_size, inks.text(knot_ink)))
                    .children(self.place(Step::OtherApps, "ways-knot")),
            )
            .children(bead)
            .child(
                card::at((t::WIDTH - card_width) / 2., card_y + rise)
                    .w(px(card_width))
                    .h(px(card_height))
                    .child(thread_card),
            )
            .child(
                card::at(0., card_y + card_height + line_gap)
                    .w(px(t::WIDTH))
                    .flex()
                    .justify_center()
                    .text_size(px(crate::tokens::text::SMALL))
                    .text_color(inks.text(t::TEXT_3))
                    .child(
                        div()
                            .id("ways-appears")
                            .when(self.a11y, |line| line.role(Role::Label).aria_label(APPEARS))
                            .child(APPEARS),
                    ),
            )
            .into_any_element()
    }

    fn ways_line(&self, name: SharedString, shown: f32, finished: bool) -> gpui::Div {
        let (dot, form) = match finished {
            true => (Dot::Done, Form::Unseen),
            false => (Dot::Working, Form::Working),
        };
        let layer = || div().absolute().inset_0().rounded(px(t::PLANE_RADIUS));
        let grain = (self.space_theme(self.space))
            .filter(|theme| theme.grain > 0.)
            .map(|theme| super::super::themes::texture_layer(theme.texture, theme.grain_opacity()));
        let line = div()
            .relative()
            .w_full()
            .h(px(thread::LINE))
            .opacity(lerp(t::WAYS_CORD_OFF, 1., shown))
            .child(self.card_line(&sample(name, dot), form, false))
            .children(self.place(Step::OtherApps, "ways-card"));
        div()
            .relative()
            .size_full()
            .overflow_hidden()
            .children((self.glass_ground(&self.palette).into_iter()).map(|fill| layer().bg(fill)))
            .children(grain.map(|grain| layer().overflow_hidden().child(grain)))
            .child(
                layer()
                    .px(px(PLATE_INSET))
                    .flex()
                    .items_center()
                    .child(line),
            )
    }

    fn onboarding_copied(&mut self, cx: &mut Context<Self>) {
        let Some(onboarding) = self.onboarding.as_mut() else {
            return;
        };
        onboarding.copied = Some(onboarding.clock.now());
        let wait = std::time::Duration::from_secs_f32(t::WAY_COPIED);
        let timer = onboarding.clock.timer(wait);
        cx.spawn(async move |shell, cx| {
            timer.await;
            shell.update(cx, |_, cx| cx.notify()).ok();
        })
        .detach();
        cx.notify();
    }

    fn onboarding_secs_since(&self, at: Instant) -> f32 {
        (self.onboarding.as_ref()).map_or(f32::MAX, |onboarding| onboarding.secs_since(at))
    }
}

pub(super) const APPEARS: &str = "An app appears in your sidebar when it connects.";
fn sample(name: SharedString, dot: Dot) -> Card {
    Card {
        agent: "first-run-sample".into(),
        home: 0,
        space: 0,
        name: name.clone(),
        replies: false,
        title: name,
        unnamed: false,
        status: SharedString::default(),
        steps: Vec::new(),
        last_tab: None,
        line: None,
        ended_at: None,
        asks: false,
        dot,
        wait: Wait::default(),
        word: match dot {
            Dot::Done => Word::Done,
            _ => Word::Working,
        },
        pages: Vec::new(),
        kept_picture: None,
        tier: Default::default(),
        question: None,
        open: Vec::new(),
        page_steps: Vec::new(),
        retry: false,
        fix: None,
        kept: Vec::new(),
    }
}

fn drawing(x: f32) -> f32 {
    let [x1, y1, x2, y2] = t::DRAW;
    cubic_bezier(x1, y1, x2, y2, x.clamp(0., 1.))
}

fn ring(id: &'static str, ink: Rgba, still: bool) -> AnyElement {
    use gpui::{Animation, AnimationExt as _, Radians, Transformation};
    let ring = svg()
        .path("icons/working.svg")
        .flex_none()
        .size(px(thread::GLYPH))
        .text_color(ink);
    match still {
        true => ring.into_any_element(),
        false => ring
            .with_animation(
                id,
                Animation::new(crate::motion::LOOP_PERIOD).repeat(),
                |ring, turned| {
                    ring.with_transformation(Transformation::rotate(Radians(
                        std::f32::consts::TAU * turned,
                    )))
                },
            )
            .into_any_element(),
    }
}

fn cord_at(from: (f32, f32), to: (f32, f32), along: f32) -> (f32, f32) {
    let mid = (from.1 + to.1) / 2.;
    let (p0, p1, p2, p3) = (from, (from.0, mid), (to.0, mid), to);
    let u = 1. - along;
    let at = |a: f32, b: f32, c: f32, d: f32| {
        u * u * u * a
            + 3. * u * u * along * b
            + 3. * u * along * along * c
            + along * along * along * d
    };
    (at(p0.0, p1.0, p2.0, p3.0), at(p0.1, p1.1, p2.1, p3.1))
}

fn cord_share(from: (f32, f32), knot: (f32, f32)) -> f32 {
    const SEGMENTS: usize = 32;
    let mut length = 0.;
    let mut last = from;
    for each in 1..=SEGMENTS {
        let next = cord_at(from, knot, each as f32 / SEGMENTS as f32);
        length += ((next.0 - last.0).powi(2) + (next.1 - last.1).powi(2)).sqrt();
        last = next;
    }
    let [_, card_y, _] = t::WAYS_CARD;
    let [_, knot_size, knot_y] = t::WAYS_CORD;
    let drop = (card_y - knot_y - knot_size / 2.).max(1.);
    length / (length + drop)
}

fn paint_cord(
    origin: gpui::Point<gpui::Pixels>,
    from: (f32, f32),
    to: (f32, f32),
    drawn: f32,
    width: f32,
    ink: Rgba,
    window: &mut Window,
) {
    const SEGMENTS: usize = 32;
    let last = (drawn.clamp(0., 1.) * SEGMENTS as f32).ceil() as usize;
    if last == 0 {
        return;
    }
    let at = |(x, y): (f32, f32)| point(origin.x + px(x), origin.y + px(y));
    let mut path = PathBuilder::stroke(px(width));
    path.move_to(at(from));
    for each in 1..=last {
        let along = (each as f32 / SEGMENTS as f32).min(drawn);
        path.line_to(at(cord_at(from, to, along)));
    }
    if let Ok(path) = path.build() {
        window.paint_path(path, ink);
    }
}
