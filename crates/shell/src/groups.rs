//! Groups of apps on the bar: how one is made by holding an app over another, and what can be done with those there are.
use crate::acts::At;
use crate::app::{App, Tick};
use crate::input::Grab;
use crate::overlay::Slot;
use crate::state::*;
use crate::surface::{Poke, STEP};
use crate::views::topic;
use crate::win;
use smooth_core::config::Island;
use smooth_core::edit::TextBox;
use smooth_core::groups::{self, Group, Groups, Kind};
use smooth_core::i18n::tr;
use std::time::Duration;

/// How long an app is held over another one until the two are a group.
const HOLD: Duration = Duration::from_secs(3);

/// What a group is called that holds apps of a kind.
fn kind_name(k: Kind) -> &'static str {
    match k {
        Kind::Internet => tr("Internet"),
        Kind::Chat => tr("Chat"),
        Kind::Office => tr("Office"),
        Kind::Development => tr("Development"),
        Kind::Media => tr("Media"),
        Kind::Graphics => tr("Graphics"),
        Kind::Games => tr("Games"),
        Kind::Tools => tr("Tools"),
    }
}

impl App {
    /// Change the groups together with the pins of the bar, where they have their places.
    fn regroup<R>(&mut self, f: impl FnOnce(&mut Vec<Group>, &mut Vec<String>) -> R) -> R {
        let (mut list, mut pins) = (self.st.cfg.groups.list.clone(), self.st.pins().to_vec());
        let done = f(&mut list, &mut pins);
        // Untouched pins stay those of the taskbar.
        let pins = Some(pins).filter(|p| p != self.st.pins());
        self.set(|c| {
            c.groups.list = list;
            if pins.is_some() {
                c.bar.pins = pins;
            }
        });
        done
    }

    pub fn grouping(&mut self, g: Grouping, at: At) {
        // Its number may be that of the next one.
        if matches!(g, Grouping::Ungroup(id) | Grouping::Delete(id) if self.st.group == Some(id)) {
            self.set_field(None);
            self.st.group = None;
        }
        match g {
            Grouping::Name(id) => self.name_group(id, at.monitor),
            Grouping::Edit(id) => self.edit_group(id, at.monitor),
            Grouping::Ungroup(id) => self.regroup(|list, pins| groups::ungroup(list, pins, id)),
            Grouping::Delete(id) => self.regroup(|list, pins| {
                list.retain(|g| g.id != id);
                groups::tidy(list, pins);
            }),
            Grouping::Out(app) => self.regroup(|list, pins| groups::move_out(list, pins, &app)),
            Grouping::Into(app, id) => {
                let order = self.st.order.clone();
                self.regroup(|list, pins| groups::join(list, pins, &order, &app, &groups::key(id), ""));
            }
            Grouping::Pick(app) => match self.st.edited().map(|g| (g.id, g.apps.is_empty(), g.apps.contains(&app))) {
                Some((_, _, true)) => self.regroup(|list, _| list.take_out(&app)),
                Some((id, first, false)) => self.regroup(|list, pins| {
                    list.add(id, &app);
                    // With something in it there is something to show.
                    if first {
                        pins.push(groups::key(id));
                    }
                }),
                None => {
                    match self.st.picked.iter().position(|p| *p == app) {
                        Some(i) => drop(self.st.picked.remove(i)),
                        None => self.st.picked.push(app),
                    }
                    self.dirty |= topic::VIEW;
                }
            },
            Grouping::New => {
                let apps = std::mem::take(&mut self.st.picked);
                let id = self.regroup(|list, pins| {
                    let empty = apps.is_empty();
                    let id = list.make(tr("New group"), apps);
                    if !empty {
                        pins.push(groups::key(id));
                    }
                    id
                });
                self.edit_group(Some(id), at.monitor);
                self.begin_name(id);
            }
            Grouping::Gather(bar) => self.gather(bar),
        }
    }

    fn gather(&mut self, bar: bool) {
        let st = &self.st;
        let of = |id: &String| st.app(id).map(|a| (a.id.clone(), a.name.clone(), a.target.clone()));
        let apps: Vec<_> = if bar { st.pins().iter().filter_map(of).collect() } else { st.apps.iter().filter_map(|a| of(&a.id)).collect() };
        let apps: Vec<(&str, &str, &str)> = apps.iter().map(|(id, name, target)| (id.as_str(), name.as_str(), target.as_str())).collect();
        let n = self.regroup(|list, pins| groups::gather(list, bar.then_some(pins), &apps, |k| kind_name(k).into()));
        if n == 0 {
            self.say(tr("Nothing to group"), "");
        }
    }

    /// Show a group in the settings.
    fn edit_group(&mut self, id: Option<u32>, monitor: isize) {
        self.set_field(None);
        let page = What::Settings(Page::Groups);
        let elsewhere = self.panel() != Some(&page);
        if elsewhere {
            self.open(page, Some(monitor), None);
        }
        self.st.at_group = elsewhere;
        self.st.group = id;
        self.st.picked.clear();
        let name = self.st.edited().map_or(String::new(), |g| g.name.clone());
        self.st.drafts.insert(Field::GroupName, TextBox::new(&name));
        self.dirty |= topic::VIEW;
    }
    /// Open a group with its name ready to be written over.
    fn name_group(&mut self, id: u32, monitor: isize) {
        if self.panel() != Some(&What::Group(id)) || self.soft {
            self.open(What::Group(id), Some(monitor), None);
        }
        self.begin_name(id);
    }
    fn begin_name(&mut self, id: u32) {
        self.set_field(None);
        let Some(g) = self.st.cfg.groups.list.group(id) else { return };
        let mut name = TextBox::new(&g.name);
        name.select_all();
        self.st.group = Some(id);
        self.st.drafts.insert(Field::GroupName, name);
        self.set_field(Some(Field::GroupName));
    }
    pub fn commit_group_name(&mut self, name: &str) {
        if let Some(id) = self.st.group {
            self.set(|c| c.groups.list.rename(id, name));
        }
    }

    /// Whether an app that is dragged can be put together with that button of the bar.
    pub fn joins(&self, app: &str, with: &str) -> bool {
        self.st.cfg.groups.by_drag && app != with && groups::of(app).is_none()
    }
    /// The app that is dragged on screen `n` lies on another button, or on none that it could join: the picture of that
    /// button, and what it stands for. The time runs from when it came there.
    pub fn hold_over(&mut self, n: usize, on: Option<(String, String)>) {
        if self.joining == on {
            return;
        }
        self.cancel(Tick::Join);
        let ring = on.as_ref().map(|o| o.0.as_str());
        let _ = self.screens[n].with(&self.st, self.motion, Slot::Bar(Island::Apps), |cx, s| s.page.wait_on(cx, ring, HOLD));
        if on.is_some() {
            self.after(Tick::Join, HOLD.as_millis() as u64);
        }
        self.joining = on;
    }
    /// It has been held there long enough.
    pub fn join_held(&mut self) {
        let Grab::App(key, win) = &self.grab else { return };
        let (key, h) = (key.clone(), *win);
        let Some((_, with)) = self.joining.clone() else { return };
        let Some(n) = self.screens.iter().position(|s| s.input == h) else { return };
        let button = |s: &crate::surface::Surface| s.page.out.spots.iter().find(|p| p.drag.as_ref() == Some(&key)).and_then(|p| p.act.pin());
        let app = self.screens[n].surface(Slot::Bar(Island::Apps)).and_then(button);
        // Letting go later means nothing any more.
        self.grab = Grab::None;
        win::capture(None);
        self.drop_app(n);
        let (Some(app), order) = (app, self.st.order.clone()) else { return };
        let Some(id) = self.regroup(|list, pins| groups::join(list, pins, &order, &app, &with, tr("New group"))) else { return };
        if groups::of(&with).is_some() {
            self.poke(&groups::key(id), Poke::Hop(STEP));
        } else {
            self.name_group(id, self.screens[n].m.id);
        }
    }
}
