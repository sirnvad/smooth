//! Apps that share one button on the bar, as in the folders of a phone. The bar knows a group as a pin of its own, such as
//! `group:3`, so it is moved, kept and unpinned like an app.
use crate::search::fold;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Group {
    pub id: u32,
    pub name: String,
    pub apps: Vec<String>,
}

const KEY: &str = "group:";

/// What a group is called among the pins.
pub fn key(id: u32) -> String {
    format!("{KEY}{id}")
}
/// The group that a pin stands for, if it is one.
pub fn of(pin: &str) -> Option<u32> {
    pin.strip_prefix(KEY)?.parse().ok()
}

/// The small pictures in the icon of a group stand in so many columns, unless somebody has chosen.
pub fn cells(apps: usize, chosen: Option<usize>) -> usize {
    chosen.unwrap_or(if apps <= 4 { 2 } else { 3 })
}
/// The columns of an open group: as even as on a phone, and never more than there are apps. Beyond 16 apps the rows go on.
pub fn columns(apps: usize, chosen: Option<usize>) -> usize {
    let fitting = match apps {
        0..=4 => 2,
        5..=9 => 3,
        _ => 4,
    };
    chosen.unwrap_or(fitting).min(apps.max(1))
}

/// All groups, whether they are on the bar or not. An app is in one of them at most.
pub trait Groups {
    fn group(&self, id: u32) -> Option<&Group>;
    fn holding(&self, app: &str) -> Option<&Group>;
    /// A name nobody has yet, beginning like this.
    fn free_name(&self, base: &str) -> String;
    /// A new group of these apps. They leave the ones they were in.
    fn make(&mut self, name: &str, apps: Vec<String>) -> u32;
    /// Put an app into a group, at its end.
    fn add(&mut self, id: u32, app: &str) -> bool;
    fn take_out(&mut self, app: &str);
    fn rename(&mut self, id: u32, name: &str);
    fn mend(&mut self, resolve: impl FnMut(&str) -> String);
    /// What somebody wrote into the file by hand can have the same number or the same app twice.
    fn repair(&mut self);
}

impl Groups for Vec<Group> {
    fn group(&self, id: u32) -> Option<&Group> {
        self.iter().find(|g| g.id == id)
    }
    fn holding(&self, app: &str) -> Option<&Group> {
        self.iter().find(|g| g.apps.iter().any(|a| a == app))
    }
    fn free_name(&self, base: &str) -> String {
        let mut name = base.to_string();
        let mut n = 2;
        while self.iter().any(|g| g.name == name) {
            name = format!("{base} ({n})");
            n += 1;
        }
        name
    }
    fn make(&mut self, name: &str, apps: Vec<String>) -> u32 {
        for a in &apps {
            self.take_out(a);
        }
        let id = self.iter().map(|g| g.id).max().unwrap_or(0) + 1;
        let name = self.free_name(name);
        self.push(Group { id, name, apps });
        id
    }
    fn add(&mut self, id: u32, app: &str) -> bool {
        if of(app).is_some() || self.group(id).is_none_or(|g| g.apps.iter().any(|a| a == app)) {
            return false;
        }
        self.take_out(app);
        self.iter_mut().filter(|g| g.id == id).for_each(|g| g.apps.push(app.into()));
        true
    }
    fn take_out(&mut self, app: &str) {
        self.iter_mut().for_each(|g| g.apps.retain(|a| a != app));
    }
    fn rename(&mut self, id: u32, name: &str) {
        if let Some(g) = self.iter_mut().find(|g| g.id == id).filter(|_| !name.trim().is_empty()) {
            g.name = name.trim().into();
        }
    }
    fn mend(&mut self, mut resolve: impl FnMut(&str) -> String) {
        self.iter_mut().flat_map(|g| &mut g.apps).for_each(|a| *a = resolve(a));
        self.repair();
    }
    fn repair(&mut self) {
        let (mut ids, mut apps) = (HashSet::new(), HashSet::new());
        for g in self.iter_mut() {
            if g.id == 0 || !ids.insert(g.id) {
                g.id = (1..).find(|id| ids.insert(*id)).unwrap();
            }
            g.apps.retain(|a| of(a).is_none() && apps.insert(a.clone()));
        }
    }
}

/// Drop an app on another one, or on a group. `order` is the bar as it is now, with the apps that are only open. A new group
/// takes the place of the app below, and neither of the two stays pinned beside it. Returns the group.
pub fn join(groups: &mut Vec<Group>, pins: &mut Vec<String>, order: &[String], app: &str, with: &str, name: &str) -> Option<u32> {
    if app == with || of(app).is_some() {
        return None;
    }
    if let Some(id) = of(with) {
        groups.group(id)?;
        groups.add(id, app);
        pins.retain(|p| p != app);
        return Some(id);
    }
    let id = groups.make(name, vec![with.into(), app.into()]);
    let mut there: Vec<String> = order.iter().filter(|o| *o == with || pins.contains(o)).cloned().collect();
    there.extend(pins.iter().filter(|p| !order.contains(p)).cloned());
    if !there.iter().any(|p| p == with) {
        there.push(with.into());
    }
    there.retain(|p| p != app);
    there.iter_mut().filter(|p| *p == with).for_each(|p| *p = key(id));
    *pins = there;
    Some(id)
}

/// Dissolve a group. Where it was on the bar its apps are now.
pub fn ungroup(groups: &mut Vec<Group>, pins: &mut Vec<String>, id: u32) {
    let Some(i) = groups.iter().position(|g| g.id == id) else { return };
    let mut apps = groups.remove(i).apps;
    if let Some(at) = pins.iter().position(|p| of(p) == Some(id)) {
        apps.retain(|a| !pins.contains(a));
        pins.splice(at..=at, apps);
    }
}

/// Take an app out of its group. It gets a place of its own next to it, if that is on the bar.
pub fn move_out(groups: &mut Vec<Group>, pins: &mut Vec<String>, app: &str) {
    let Some(id) = groups.holding(app).map(|g| g.id) else { return };
    groups.take_out(app);
    if let Some(at) = pins.iter().position(|p| of(p) == Some(id)).filter(|_| !pins.iter().any(|p| p == app)) {
        pins.insert(at + 1, app.into());
    }
}

/// Pins without groups that are gone, or that have nothing in them to start.
pub fn tidy(groups: &[Group], pins: &mut Vec<String>) {
    pins.retain(|p| of(p).is_none_or(|id| groups.iter().any(|g| g.id == id && !g.apps.is_empty())));
}

/// What an app is for, as far as its name tells.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Internet,
    Chat,
    Office,
    Development,
    Media,
    Graphics,
    Games,
    Tools,
}

impl Kind {
    pub const ALL: [Kind; 8] = [Kind::Internet, Kind::Chat, Kind::Office, Kind::Development, Kind::Media, Kind::Graphics, Kind::Games, Kind::Tools];

    /// Whole words of names, and names of programs. The first kind that has one of them wins.
    fn words(self) -> &'static str {
        match self {
            Kind::Internet => {
                "chrome, msedge, edge, firefox, brave, opera, vivaldi, arc, zen, coc coc, cốc cốc, browser, tor, chromium, librewolf, waterfox, thunderbird, \
                 outlook, mail, filezilla, qbittorrent, utorrent, transmission"
            }
            Kind::Chat => {
                "zalo, telegram, discord, slack, teams, ms teams, skype, whatsapp, messenger, signal, viber, wechat, line, zoom, element, webex, mattermost, \
                 kakaotalk, phone link"
            }
            Kind::Office => {
                "word, winword, excel, powerpoint, powerpnt, onenote, access, msaccess, publisher, visio, libreoffice, soffice, openoffice, onlyoffice, wps, \
                 notion, obsidian, evernote, acrobat, acrord32, foxit, sumatrapdf, pdf, todoist, to do, sticky notes, typora, zotero, calendar"
            }
            Kind::Development => {
                "visual studio, visual studio code, code, devenv, vscodium, cursor, windsurf, zed, sublime text, intellij, idea64, pycharm, webstorm, rider, \
                 clion, goland, phpstorm, datagrip, android studio, studio64, eclipse, git, github, github desktop, gitkraken, sourcetree, fork, docker, \
                 docker desktop, postman, insomnia, terminal, powershell, windows powershell, wezterm, alacritty, putty, winscp, dbeaver, heidisql, xampp, \
                 laragon, notepad++, vim, neovim, claude, codex, node js, python, idle, wsl, ubuntu, arduino, arduino ide"
            }
            Kind::Media => {
                "spotify, vlc, itunes, apple music, music, youtube, youtube music, netflix, media player, wmplayer, potplayer, mpv, mpc, mpc hc, foobar2000, \
                 aimp, winamp, tidal, deezer, plex, kodi, stremio, obs, obs studio, audacity, capcut, davinci resolve, resolve, premiere, adobe premiere pro, \
                 handbrake, movies, tv, fl studio, ableton, clipchamp, sound recorder, voice recorder"
            }
            Kind::Graphics => {
                "photoshop, illustrator, indesign, lightroom, after effects, gimp, inkscape, krita, figma, canva, paint, mspaint, paint net, blender, \
                 sketchup, autocad, fusion, coreldraw, affinity, photos, xnview, irfanview, clip studio paint, aseprite, snipping tool, sharex, greenshot"
            }
            Kind::Games => {
                "steam, epic games launcher, epicgameslauncher, gog galaxy, battle net, ubisoft connect, ea app, ea, riot client, league of legends, valorant, \
                 minecraft, roblox, xbox, garena, genshin impact, solitaire, solitaire casual games, playnite, retroarch, bluestacks, ldplayer, game, games"
            }
            Kind::Tools => {
                "notepad, calculator, calc, task manager, taskmgr, control panel, 7 zip, 7zfm, winrar, bandizip, peazip, everything, powertoys, ccleaner, \
                 cpu z, gpu z, hwinfo, hwinfo64, hwmonitor, crystaldiskinfo, crystaldiskmark, msi afterburner, rufus, ventoy, revo uninstaller, treesize, \
                 wiztree, autohotkey, anydesk, teamviewer, ultraviewer, rustdesk, remote desktop, remote desktop connection, mstsc, virtualbox, \
                 vmware workstation, clock, registry editor, regedit, character map, magnifier, keepass, keepassxc, bitwarden, 1password, unikey, evkey"
            }
        }
    }
}

/// Lower case, with a single space for everything that is neither a letter nor a digit, and one at each end.
fn plain(s: &str) -> String {
    let s: String = s.chars().map(|c| if c.is_alphanumeric() || c == '+' { fold(c) } else { ' ' }).collect();
    format!(" {} ", s.split_whitespace().collect::<Vec<_>>().join(" "))
}

/// `target` is the program behind the shortcut; for apps from the store there is none.
pub fn kind(id: &str, name: &str, target: &str) -> Option<Kind> {
    // Games in Steam are known by where they come from and not by their names.
    if id.starts_with("steam:") {
        return Some(Kind::Games);
    }
    let file = target.rsplit(['\\', '/']).next().unwrap_or("");
    let program = plain(file.rsplit_once('.').map_or(file, |f| f.0));
    let name = plain(name);
    // What uninstalls or explains a program is not what it is for.
    if [" uninstall ", " readme ", " help "].iter().any(|w| name.contains(w)) {
        return None;
    }
    // The longest name says the most: YouTube Music is not a site, and Visual Studio Code not a code.
    let fits = |k: Kind| k.words().split(',').map(plain).filter(|w| program == *w || name.contains(w.as_str())).map(|w| w.len()).max();
    Kind::ALL.iter().rev().filter_map(|k| Some((fits(*k)?, *k))).max_by_key(|f| f.0).map(|f| f.1)
}

/// Sort apps into groups by what they are for: `(id, name, program)`, and `called` names a kind. What is in a group already
/// stays there. A group of that name takes in what is new, and a new one is worth it from two apps on. With `pins`, the apps come
/// from there, and the group takes the place of the first of them. Returns how many apps have found a group.
pub fn gather(groups: &mut Vec<Group>, mut pins: Option<&mut Vec<String>>, apps: &[(&str, &str, &str)], called: impl Fn(Kind) -> String) -> usize {
    let kinds: Vec<_> = apps.iter().filter(|a| groups.holding(a.0).is_none()).map(|a| (a.0, kind(a.0, a.1, a.2))).collect();
    let mut found = 0;
    for k in Kind::ALL {
        let ids: Vec<String> = kinds.iter().filter(|a| a.1 == Some(k)).map(|a| a.0.to_string()).collect();
        let name = called(k);
        let there = groups.iter().find(|g| g.name == name).map(|g| g.id);
        if ids.is_empty() || there.is_none() && ids.len() < 2 {
            continue;
        }
        found += ids.len();
        let id = match there {
            Some(id) => {
                for a in &ids {
                    groups.add(id, a);
                }
                id
            }
            None => groups.make(&name, ids.clone()),
        };
        if let Some(pins) = pins.as_deref_mut() {
            let at = pins.iter().position(|p| ids.contains(p)).unwrap_or(pins.len());
            if !pins.contains(&key(id)) {
                pins.insert(at, key(id));
            }
            pins.retain(|p| !ids.contains(p));
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(ids: &[&str]) -> Vec<String> {
        ids.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn a_group_is_a_pin_with_a_number() {
        assert_eq!(of(&key(7)), Some(7));
        assert_eq!((of("group:"), of("group:x"), of("Microsoft.Windows.Explorer")), (None, None, None));
    }

    #[test]
    fn the_grid_grows_with_the_apps() {
        assert_eq!([1, 4, 5, 9, 30].map(|n| cells(n, None)), [2, 2, 3, 3, 3]);
        assert_eq!([1, 2, 4, 5, 9, 10, 16, 40].map(|n| columns(n, None)), [1, 2, 2, 3, 3, 4, 4, 4]);
        assert_eq!((cells(2, Some(3)), columns(12, Some(3)), columns(2, Some(4))), (3, 3, 2), "no empty columns");
    }

    #[test]
    fn two_apps_become_a_group_where_the_lower_one_was() {
        let (mut groups, mut pins) = (vec![], list(&["a", "b", "c"]));
        // `x` is open without being pinned.
        let order = list(&["a", "x", "b", "c"]);
        assert_eq!(join(&mut groups, &mut pins, &order, "c", "a", "New group"), Some(1));
        assert_eq!(pins, list(&["group:1", "b"]));
        assert_eq!(groups[0], Group { id: 1, name: "New group".into(), apps: list(&["a", "c"]) });
        // One that is only open lends its place.
        assert_eq!(join(&mut groups, &mut pins, &list(&["group:1", "x", "b"]), "b", "x", "New group"), Some(2));
        assert_eq!((pins, groups[1].name.as_str()), (list(&["group:1", "group:2"]), "New group (2)"));
    }

    #[test]
    fn an_app_joins_a_group_and_a_group_joins_nothing() {
        let (mut groups, mut pins) = (vec![], list(&["a", "b", "c"]));
        join(&mut groups, &mut pins, &list(&["a", "b", "c"]), "b", "a", "One");
        let order = pins.clone();
        assert_eq!(join(&mut groups, &mut pins, &order, "c", "group:1", "Two"), Some(1));
        assert_eq!((pins.clone(), groups[0].apps.clone()), (list(&["group:1"]), list(&["a", "b", "c"])));
        assert_eq!(join(&mut groups, &mut pins, &order, "group:1", "x", "Two"), None);
        assert_eq!(join(&mut groups, &mut pins, &order, "a", "a", "Two"), None);
        assert_eq!(join(&mut groups, &mut pins, &order, "x", "group:9", "Two"), None);
        assert!(!groups.add(1, "group:1") && groups.len() == 1);
    }

    #[test]
    fn a_pin_without_a_place_survives_a_new_group() {
        let (mut groups, mut pins) = (vec![], list(&["a", "hidden", "b"]));
        join(&mut groups, &mut pins, &list(&["a", "b"]), "a", "b", "New");
        assert_eq!(pins, list(&["group:1", "hidden"]));
    }

    #[test]
    fn apps_come_back_where_their_group_was() {
        let mut groups = vec![Group { id: 1, name: "One".into(), apps: list(&["a", "b", "c"]) }];
        let mut pins = list(&["x", "group:1", "c"]);
        move_out(&mut groups, &mut pins, "b");
        assert_eq!((pins.clone(), groups[0].apps.clone()), (list(&["x", "group:1", "b", "c"]), list(&["a", "c"])));
        ungroup(&mut groups, &mut pins, 1);
        assert_eq!((pins.clone(), groups.len()), (list(&["x", "a", "b", "c"]), 0));
        // One that is not on the bar leaves it alone.
        groups.make("Two", list(&["q", "r"]));
        move_out(&mut groups, &mut pins, "q");
        ungroup(&mut groups, &mut pins, 1);
        assert_eq!(pins, list(&["x", "a", "b", "c"]));
    }

    #[test]
    fn an_app_is_in_one_group_only() {
        let mut groups = vec![];
        let one = groups.make("One", list(&["a", "b"]));
        let two = groups.make("Two", list(&["b", "c"]));
        assert_eq!((groups[0].apps.clone(), groups[1].apps.clone()), (list(&["a"]), list(&["b", "c"])));
        assert!(groups.add(one, "c") && !groups.add(one, "c"));
        assert_eq!(groups.holding("c").map(|g| g.id), Some(one));
        assert_eq!((groups[0].apps.clone(), two), (list(&["a", "c"]), 2));
        groups.rename(one, "  Work ");
        groups.rename(one, "   ");
        assert_eq!(groups[0].name, "Work", "a group always has a name");
    }

    #[test]
    fn what_was_written_by_hand_is_put_right() {
        let g = |id, apps: &[&str]| Group { id, name: "G".into(), apps: list(apps) };
        let mut groups = vec![g(1, &["a", "a", "group:2"]), g(1, &["a", "b"]), g(0, &[])];
        groups.repair();
        assert_eq!(groups, [g(1, &["a"]), g(2, &["b"]), g(3, &[])]);
        let mut pins = list(&["group:1", "x", "group:3", "group:8"]);
        tidy(&groups, &mut pins);
        assert_eq!(pins, list(&["group:1", "x"]), "neither empty ones nor those that are gone");
        // Two shortcuts can turn out to be the same app.
        groups.mend(|a| if a == "b" { "a".into() } else { a.into() });
        assert!(groups[1].apps.is_empty());
    }

    #[test]
    fn apps_are_sorted_by_what_they_are_for() {
        let of = |name: &str| kind("x", name, "");
        assert_eq!(of("Google Chrome"), Some(Kind::Internet));
        assert_eq!(of("Visual Studio Code"), Some(Kind::Development));
        assert_eq!(of("YouTube Music"), Some(Kind::Media));
        assert_eq!(of("Microsoft Word"), Some(Kind::Office));
        assert_eq!(of("Adobe Photoshop 2026"), Some(Kind::Graphics));
        assert_eq!(of("Task Manager"), Some(Kind::Tools));
        assert_eq!(of("Notepad++"), Some(Kind::Development));
        assert_eq!(of("Notepad"), Some(Kind::Tools));
        assert_eq!(kind("x", "Trình duyệt", r"C:\Apps\msedge.exe"), Some(Kind::Internet));
        assert_eq!(kind("steam://rungameid/1", "Paint the town", ""), Some(Kind::Games));
        // Parts of words mean nothing.
        assert_eq!((of("Swordfish"), of("Timeline"), of("Uninstall Discord"), of("Harbour")), (None, None, None, None));
    }

    #[test]
    fn gathering_groups_what_belongs_together() {
        let apps = [("ch", "Google Chrome", ""), ("n", "Harbour", ""), ("ff", "Firefox", ""), ("vlc", "VLC media player", ""), ("e", "Microsoft Edge", "")];
        let name = |k: Kind| format!("{k:?}");
        let (mut groups, mut pins) = (vec![], list(&["n", "ch", "vlc", "ff", "e"]));
        assert_eq!(gather(&mut groups, Some(&mut pins), &apps[..4], name), 2);
        assert_eq!((pins.clone(), groups[0].apps.clone()), (list(&["n", "group:1", "vlc", "e"]), list(&["ch", "ff"])));
        // Once more: the group is there and takes in what has come since. One app alone does not make a group.
        assert_eq!(gather(&mut groups, Some(&mut pins), &apps, name), 1);
        assert_eq!((pins, groups.len(), groups[0].apps.len()), (list(&["n", "group:1", "vlc"]), 1, 3));
        assert_eq!(gather(&mut groups, None, &apps, name), 0);
    }
}
