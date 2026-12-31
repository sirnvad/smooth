//! A group of apps, open above its button on the bar: its name, and the apps in a grid as on a phone.
use crate::state::*;
use crate::ui::*;
use smooth_core::groups::{Group, Groups};
use smooth_core::i18n::{plural, tr};
use smooth_core::{rect, Rect};

const PAD: f32 = 14.0;
const HEAD: f32 = 36.0;
const TILE: f32 = 88.0;
const ICON: f32 = 40.0;
/// How many rows there are before one has to scroll: with four columns that is 16 apps.
const ROWS: usize = 4;

fn group(st: &State, id: u32) -> Option<&Group> {
    st.cfg.groups.list.group(id)
}
/// How many columns and rows a group has, and how high these are.
fn grid(st: &State, id: u32) -> (usize, usize, f32) {
    let n = group(st, id).map_or(1, |g| g.apps.len()).max(1);
    let cols = st.cfg.groups.columns(n);
    (cols, n.div_ceil(cols), if st.cfg.groups.names { 88.0 } else { 66.0 })
}

pub fn size(st: &State, ctx: Ctx, id: u32) -> (f32, f32) {
    let (cols, rows, high) = grid(st, id);
    let h = PAD * 2.0 + HEAD + 4.0 + rows.min(ROWS) as f32 * high;
    ((cols as f32 * TILE).max(200.0) + PAD * 2.0, h.min(ctx.h - 90.0))
}

pub fn draw(ui: &mut Ui, id: u32) {
    let (st, c) = (ui.st, ui.c);
    let Some(g) = group(st, id) else { return };
    let mut a = ui.p.area().inset(PAD, PAD);
    let head = a.cut_top(HEAD);
    a.cut_top(4.0);
    if st.field == Some(Field::GroupName) && st.group == Some(id) {
        ui.field(head, Field::GroupName, tr("Group name"), None, 16.0);
    } else {
        let w = (ui.p.measure(&g.name, 16.0, 600) + 32.0).clamp(72.0, head.w);
        let title = head.center(w, HEAD - 2.0);
        ui.spot(title, &g.name, 12.0, Act::Grouping(Grouping::Name(id))).detail = tr("Rename").into();
        ui.center(&g.name, title.inset(8.0, 0.0), 16.0, 600, c.text);
    }
    let (_, rows, high) = grid(st, id);
    ui.out.body = Some((a, rows as f32 * high));
}

pub fn body(ui: &mut Ui, id: u32) {
    let (st, c) = (ui.st, ui.c);
    let Some(g) = group(st, id) else { return };
    let (cols, _, high) = grid(st, id);
    let mut a = ui.p.area();
    for row in g.apps.chunks(cols) {
        let line = a.cut_top(high);
        // A short row begins where the others do.
        let line = line.center(cols as f32 * TILE, high);
        for (app, r) in row.iter().zip(line.columns(cols, 0.0)) {
            let r = r.inset(3.0, 2.0);
            let name = st.app_name(app);
            let task = st.tasks.iter().find(|t| t.id == *app);
            let open = task.map_or(0, |t| t.windows.len());
            let s = ui.spot(r, &name, 16.0, Act::App(app.clone()));
            s.alt = Act::Open(What::Menu(Menu::App(app.clone())));
            if open > 0 {
                s.detail = plural(open as u64, "window", "windows");
            }
            if !st.cfg.groups.names {
                s.tip = Some(name.clone());
            }
            let icon = rect(r.cx() - ICON / 2.0, r.y + 8.0, ICON, ICON);
            ui.picture(&IconRef::App(app.clone()), icon);
            if let Some(b) = task.and_then(|t| st.badge(t)) {
                b.draw(ui.p, b.place(icon));
            }
            if open > 0 {
                mark(ui, icon, if task.is_some_and(|t| st.alert(t)) { c.warn } else { c.accent });
            }
            if st.cfg.groups.names {
                ui.center(&name, rect(r.x + 3.0, r.bottom() - 25.0, r.w - 6.0, 18.0), 11.5, 400, c.text);
            }
        }
    }
}
/// The app has a window.
fn mark(ui: &Ui, icon: Rect, col: smooth_core::color::Color) {
    ui.p.fill(rect(icon.cx() - 3.0, icon.bottom() + 3.0, 6.0, 3.0), 1.5, col);
}

#[cfg(test)]
mod tests {
    use super::*;
    use smooth_platform::util::SystemLook;

    #[test]
    fn a_large_group_scrolls_and_a_small_one_has_room_for_its_name() {
        let look = SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        let ctx = Ctx { apps: 9, monitor: 1, w: 1920.0, h: 1080.0 };
        let mut size_of = |n: usize| {
            st.cfg.groups.list = vec![Group { id: 1, name: "Work".into(), apps: (0..n).map(|i| i.to_string()).collect() }];
            size(&st, ctx, 1)
        };
        assert_eq!(size_of(1).0, 228.0);
        let square = size_of(4);
        assert_eq!((size_of(9).0 - square.0, size_of(9).1 - square.1), (3.0 * TILE - 200.0, 88.0));
        assert_eq!(size_of(16), size_of(40), "four rows, whatever is in them");
    }
}
