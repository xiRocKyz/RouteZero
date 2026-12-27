#![windows_subsystem = "windows"]

mod design;
mod dialogs;
mod firewall;
mod model;
mod pages;
mod rocket;
mod updates;

use design::{Theme, font, icon, logo, rect, ridge, setup, text};
use eframe::egui::*;
use firewall::{Plan, Snapshot};
use model::{Config, Game, Server};
use std::sync::mpsc;

#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum Page {
    #[default]
    Servers,
    Rules,
    Settings,
}

enum Dialog {
    Choose(Vec<String>, bool),
    AddGame(String, String),
    AddServer(Server),
    Details(Server, bool),
    Review(Plan),
    RemoveGame,
    Working,
    Message(String),
}

struct App {
    cfg: Config,
    live: Result<Snapshot, String>,
    page: Page,
    history: Vec<(Page, usize)>,
    future: Vec<(Page, usize)>,
    region: String,
    query: String,
    tab: usize,
    focus: bool,
    dialog: Option<Dialog>,
    error: String,
    pending: Option<(Plan, mpsc::Receiver<Result<(), String>>)>,
    dirty: bool,
    updates: updates::Check,
}

impl App {
    fn new(cfg: Config) -> Self {
        let live = firewall::inspect(cfg.games[cfg.current].id);
        Self {
            cfg,
            live,
            page: Page::Servers,
            history: vec![],
            future: vec![],
            region: String::new(),
            query: String::new(),
            tab: 0,
            focus: false,
            dialog: None,
            error: String::new(),
            pending: None,
            dirty: false,
            updates: updates::Check::default(),
        }
    }
    fn game(&self) -> &Game {
        &self.cfg.games[self.cfg.current]
    }
    fn edit(&mut self) -> &mut Game {
        self.dirty = true;
        &mut self.cfg.games[self.cfg.current]
    }
    fn refresh(&mut self) {
        self.live = firewall::inspect(self.game().id);
    }
    fn open(&mut self, d: Dialog) {
        self.error.clear();
        self.dialog = Some(d);
    }
    fn navigate(&mut self, page: Page, index: usize) {
        if self.cfg.current != index || page != self.page {
            self.history.push((self.page, self.cfg.current));
            self.future.clear();
            self.show_page((page, index));
        }
    }
    fn show_page(&mut self, (page, index): (Page, usize)) {
        self.page = page;
        if self.cfg.current != index {
            self.cfg.current = index;
            self.dirty = true;
            self.region.clear();
            self.query.clear();
            self.tab = 0;
        }
        self.refresh();
    }
    fn find(&mut self) {
        self.navigate(Page::Servers, self.cfg.current);
        self.tab = 0;
        self.region.clear();
        self.focus = true;
    }
    fn choose(&mut self) {
        self.open(Dialog::Choose(model::installs(self.game().id), false));
    }
    fn proposed(&self) -> Plan {
        let mut plan = Plan::from_game(self.game());
        if let Some(previous) = self.installed() {
            plan.active = previous.active;
        }
        plan
    }
    fn installed(&self) -> Option<&Plan> {
        self.live.as_ref().ok().and_then(Snapshot::installed)
    }
    fn switch_plan(&self) -> Option<Plan> {
        let mut p = self.installed()?.clone();
        p.active = !p.active;
        Some(p)
    }
    fn review(&mut self) {
        let plan = self.proposed();
        if !plan.targets.is_empty() && !model::valid_exe(&plan.exe) {
            self.open(Dialog::Choose(model::installs(plan.id), true));
        } else {
            self.open(Dialog::Review(plan));
        }
    }
    fn start_change(&mut self, ctx: &Context, plan: Plan, toggle: bool) {
        let (tx, rx) = mpsc::channel();
        self.pending = Some((plan.clone(), rx));
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(firewall::elevate(&plan, toggle));
            ctx.request_repaint();
        });
        self.open(Dialog::Working);
    }
    fn title(&mut self, ui: &mut Ui, t: Theme, w: f32, h: f32) {
        let mid = h / 2.;
        logo(ui.painter(), pos2(16., mid - 13.), 32., t.accent);
        let mut x = 54.;
        if w > 855. {
            text(ui, rect(x, 0., 110., h), "RouteZero", 21., "bold", t.fg);
            x += 113.;
        }
        for (back, label, k) in [(true, "Back", "back"), (false, "Forward", "next")] {
            let disabled = if back {
                self.history.is_empty()
            } else {
                self.future.is_empty()
            };
            let r = rect(x, mid - 16., 30., 32.);
            if disabled {
                icon(ui, r.center(), 17., k, t.muted.gamma_multiply(0.45));
            } else if t.button(ui, r, label, k, "", "quiet") {
                let here = (self.page, self.cfg.current);
                if back {
                    self.future.push(here);
                } else {
                    self.history.push(here);
                }
                let to = if back {
                    self.history.pop()
                } else {
                    self.future.pop()
                };
                if let Some(to) = to {
                    self.show_page(to);
                }
            }
            x += 33.;
        }
        x += 14.;
        for (page, label, k, width) in [
            (Page::Servers, "Servers", "server", 106.),
            (Page::Rules, "Firewall rules", "shield", 140.),
        ] {
            let r = rect(x, 0., width, h);
            let res = t.hit(ui, r, label);
            let active = self.page == page;
            let color = if active || res.hovered() {
                t.accent
            } else {
                t.muted
            };
            icon(ui, pos2(x + 19., mid), 18., k, color);
            text(
                ui,
                rect(x + 36., 0., width - 36., h),
                label,
                14.,
                "semi",
                color,
            );
            if active {
                ui.painter()
                    .rect_filled(rect(x, h - 2., width, 2.), 0, t.accent);
            }
            if res.clicked() {
                self.navigate(page, self.cfg.current);
            }
            x += width + 3.;
        }
        let ctx = ui.ctx().clone();
        let maxed = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
        let mut right = w - 6.;
        for (hint, k, action) in [
            ("Close", "close", ViewportCommand::Close),
            (
                "Maximize or restore",
                "max",
                ViewportCommand::Maximized(!maxed),
            ),
            ("Minimize", "min", ViewportCommand::Minimized(true)),
        ] {
            right -= 40.;
            if t.button(ui, rect(right, mid - 16., 38., 32.), hint, k, "", "quiet") {
                ctx.send_viewport_cmd(action);
            }
        }
        right -= 49.;
        if t.button(
            ui,
            rect(right, mid - 16., 34., 32.),
            "Settings",
            "settings",
            "",
            if self.page == Page::Settings {
                "selected"
            } else {
                "quiet"
            },
        ) {
            self.navigate(Page::Settings, self.cfg.current);
        }
        let width = if w > 970. { 94. } else { 38. };
        right -= width + 3.;
        if t.button(
            ui,
            rect(right, mid - 16., width, 32.),
            "Search servers",
            "search",
            if w > 970. { "Ctrl + F" } else { "" },
            "quiet",
        ) || (self.dialog.is_none() && ui.input_mut(|i| i.consume_key(Modifiers::CTRL, Key::F)))
        {
            self.find();
        }
        let drag = ui.interact(
            rect(x, 5., right - x, h - 5.),
            Id::new("drag"),
            Sense::click_and_drag(),
        );
        if drag.double_clicked() {
            ctx.send_viewport_cmd(ViewportCommand::Maximized(!maxed));
        } else if drag.drag_started() {
            ctx.send_viewport_cmd(ViewportCommand::StartDrag);
        }
        t.line(ui, 0., h, w);
    }
    fn sidebar(&mut self, ui: &mut Ui, t: Theme, r: Rect) {
        let w = r.width();
        let full = w > 64.;
        let top = r.top() + 12.;
        ui.painter().rect_filled(r, 0, t.side);
        ui.painter()
            .vline(w, r.y_range(), Stroke::new(1_f32, t.line));
        if full {
            text(ui, rect(22., top, 108., 28.), "GAMES", 13., "mono", t.muted);
        }
        if ui.max_rect().width() >= 900.
            && !t.compact
            && t.button(
                ui,
                rect(w - 47., top, 30., 28.),
                "Toggle sidebar",
                "collapse",
                "",
                "quiet",
            )
        {
            self.cfg.collapsed = !self.cfg.collapsed;
            self.dirty = true;
        }
        let height = t.size(38., 33.);
        let art = full
            && (self.page != Page::Servers
                || r.height() > 548. + 40. * self.cfg.games.len().saturating_sub(2) as f32);
        if art {
            ridge(ui, rect(0., r.bottom() - 148., w - 1., 148.), t);
        }
        let area = rect(
            9.,
            top + 36.,
            w - 18.,
            r.height() - 54. - if art { 148. } else { 0. },
        );
        let mut child = ui.new_child(UiBuilder::new().max_rect(area));
        ScrollArea::vertical()
            .id_salt("library")
            .show(&mut child, |ui| {
                ui.spacing_mut().item_spacing.y = 2.;
                for index in 0..self.cfg.games.len() {
                    let (row, _) =
                        ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
                    let game = &self.cfg.games[index];
                    let res = t.hit(ui, row, ("game", game.id));
                    let active = index == self.cfg.current && self.page != Page::Settings;
                    if active || res.hovered() {
                        ui.painter().rect_filled(row, 5, t.hover);
                    }
                    let k = match game.id {
                        1 => "car",
                        2 => "target",
                        3 => "focus",
                        4 => "swords",
                        5 => "keyhole",
                        6 => "team",
                        7 => "fort",
                        _ => "pad",
                    };
                    icon(
                        ui,
                        pos2(row.left() + 22., row.center().y),
                        18.,
                        k,
                        if active { t.accent } else { t.muted },
                    );
                    if full {
                        text(
                            ui,
                            row.shrink2(vec2(0., 1.)).with_min_x(row.left() + 43.),
                            &game.name,
                            14.,
                            "semi",
                            if active { t.fg } else { t.muted },
                        );
                    }
                    if res.on_hover_text(&game.name).clicked() {
                        self.navigate(Page::Servers, index);
                    }
                }
                let (row, _) =
                    ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
                let res = t.hit(ui, row, "add-game").on_hover_text("Add game");
                let color = if res.hovered() { t.accent } else { t.muted };
                icon(
                    ui,
                    pos2(row.left() + 22., row.center().y),
                    18.,
                    "plus",
                    color,
                );
                if full {
                    text(
                        ui,
                        row.with_min_x(row.left() + 43.),
                        "Add game",
                        14.,
                        "",
                        color,
                    );
                }
                if res.clicked() {
                    self.open(Dialog::AddGame(String::new(), String::new()));
                }
                if full && self.page == Page::Servers {
                    ui.add_space(14.);
                    t.line(ui, 16., ui.cursor().top(), w - 32.);
                    ui.add_space(14.);
                    let (head, _) =
                        ui.allocate_exact_size(vec2(ui.available_width(), 28.), Sense::hover());
                    text(
                        ui,
                        head.with_min_x(head.left() + 13.),
                        "REGIONS",
                        13.,
                        "mono",
                        t.muted,
                    );
                    let mut regions = vec![("".to_owned(), 0)];
                    for s in self.game().rows() {
                        regions[0].1 += 1;
                        if let Some((_, n)) = regions.iter_mut().find(|(k, _)| k == &s.region) {
                            *n += 1;
                        } else {
                            regions.push((s.region.clone(), 1));
                        }
                    }
                    for (region, n) in regions {
                        let (row, _) = ui.allocate_exact_size(
                            vec2(ui.available_width(), height),
                            Sense::hover(),
                        );
                        let res = t.hit(ui, row, ("region", &region));
                        let active = self.region == region;
                        if res.hovered() {
                            ui.painter().rect_filled(row, 4, t.hover);
                        }
                        let color = if active { t.accent } else { t.muted };
                        if region.is_empty() {
                            icon(
                                ui,
                                pos2(row.left() + 22., row.center().y),
                                18.,
                                "globe",
                                color,
                            );
                        } else {
                            ui.painter().circle_stroke(
                                pos2(row.left() + 22., row.center().y),
                                3.,
                                Stroke::new(1.5_f32, color),
                            );
                        }
                        text(
                            ui,
                            row.with_min_x(row.left() + 43.),
                            if region.is_empty() {
                                "All regions"
                            } else {
                                &region
                            },
                            14.,
                            if active { "semi" } else { "" },
                            color,
                        );
                        text(
                            ui,
                            row.with_min_x(row.right() - 34.),
                            &format!("{n:>2}"),
                            13.,
                            "mono",
                            color,
                        );
                        if res.clicked() {
                            self.region = region;
                            self.tab = 0;
                            self.query.clear();
                        }
                    }
                }
            });
    }
    fn status(&mut self, ui: &mut Ui, t: Theme, r: Rect) {
        ui.painter().rect_filled(r, 0, t.side);
        t.line(ui, 0., r.top(), r.width());
        let (label, color) = match &self.live {
            Err(_) => ("Firewall unavailable", t.error),
            Ok(s) if !s.enabled => ("Firewall profile disabled", t.error),
            Ok(s) if s.count() > 0 && s.installed().is_none() => ("Check firewall rules", t.error),
            Ok(_) => ("Windows Firewall enabled", t.accent),
        };
        ui.painter()
            .circle_filled(pos2(22., r.center().y), 4., color);
        text(ui, r.with_min_x(36.), label, 13., "mono", t.muted);
        let count = self
            .live
            .as_ref()
            .map_or("?".into(), |s| s.count().to_string());
        text(
            ui,
            r.with_min_x(r.right() - 273.),
            &format!(
                "{count} rules   /   {}   /   v{}",
                if self.installed().map_or(self.game().tcp, |p| p.tcp) {
                    "TCP"
                } else {
                    "UDP"
                },
                env!("CARGO_PKG_VERSION")
            ),
            13.,
            "mono",
            t.muted,
        );
        if t.button(
            ui,
            rect(r.right() - 42., r.center().y - 14., 32., 28.),
            "Refresh firewall status",
            "refresh",
            "",
            "quiet",
        ) {
            self.refresh();
        }
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        self.updates.poll();
        let t = Theme::new(&self.cfg);
        t.style(ctx, self.cfg.light);
        if ctx.input(|i| {
            i.events
                .iter()
                .any(|ev| matches!(ev, Event::WindowFocused(true)))
        }) && self.pending.is_none()
        {
            self.refresh();
        }
        if let Some((plan, rx)) = &self.pending {
            let result = match rx.try_recv() {
                Ok(v) => Some(v),
                Err(mpsc::TryRecvError::Disconnected) => {
                    Some(Err("Firewall worker stopped.".into()))
                }
                _ => None,
            };
            if let Some(result) = result {
                let plan = plan.clone();
                self.pending = None;
                self.refresh();
                if let Err(e) = result {
                    self.open(Dialog::Message(e))
                } else if !self.live.as_ref().is_ok_and(|v| v.matches(&plan)) {
                    self.open(Dialog::Message(
                        "Could not verify the new rules. Check Windows Firewall.".into(),
                    ));
                } else {
                    if plan.targets.is_empty() {
                        self.edit().selected.clear();
                    }
                    self.dialog = None;
                    ctx.request_repaint();
                }
            }
        }
        self.draw(ctx, t);
        if self.dirty {
            self.dirty = false;
            if let Err(err) = self.cfg.save() {
                self.open(Dialog::Message(format!("Could not save settings. {err}")));
            }
        }
    }
}

impl App {
    fn draw(&mut self, ctx: &Context, t: Theme) {
        CentralPanel::default()
            .frame(Frame::NONE.fill(t.bg))
            .show(ctx, |ui| {
                let r = ui.max_rect();
                let w = r.width();
                let top = t.size(58., 44.);
                let bottom = r.height() - t.size(38., 32.);
                let side = if w < 900. || self.cfg.collapsed || t.compact {
                    64.
                } else {
                    208.
                };
                self.title(ui, t, w, top);
                self.sidebar(ui, t, rect(0., top + 1., side, bottom - top - 1.));
                let main = rect(
                    side + t.pad,
                    top + t.pad,
                    w - side - t.pad * 2.,
                    bottom - top - t.pad * 2.,
                );
                match self.page {
                    Page::Servers => self.servers(ui, t, main),
                    Page::Rules => self.rules(ui, t, main),
                    Page::Settings => self.settings(ui, t, main),
                }
                self.status(ui, t, rect(0., bottom, w, r.height() - bottom));
                if self.dialog.is_none() {
                    resize(ui, r);
                }
            });
        self.modal(ctx, t);
    }
}

fn resize(ui: &mut Ui, r: Rect) {
    if ui.input(|i| i.viewport().maximized.unwrap_or_default()) {
        return;
    }
    use ResizeDirection::*;
    let Some(p) = ui.input(|i| i.pointer.hover_pos()) else {
        return;
    };
    let (dir, cursor) = match (
        p.x < 5.,
        p.x > r.right() - 5.,
        p.y < 5.,
        p.y > r.bottom() - 5.,
    ) {
        (true, _, true, _) => (NorthWest, CursorIcon::ResizeNwSe),
        (true, _, _, true) => (SouthWest, CursorIcon::ResizeNeSw),
        (_, true, true, _) => (NorthEast, CursorIcon::ResizeNeSw),
        (_, true, _, true) => (SouthEast, CursorIcon::ResizeNwSe),
        (true, _, _, _) => (West, CursorIcon::ResizeHorizontal),
        (_, true, _, _) => (East, CursorIcon::ResizeHorizontal),
        (_, _, true, _) => (North, CursorIcon::ResizeVertical),
        (_, _, _, true) => (South, CursorIcon::ResizeVertical),
        _ => return,
    };
    ui.ctx().set_cursor_icon(cursor);
    if ui.input(|i| i.pointer.primary_pressed()) {
        ui.ctx()
            .send_viewport_cmd(ViewportCommand::BeginResize(dir));
    }
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let cfg = Config::load()?;
    let options = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_inner_size([1180., 820.])
            .with_icon(design::window_icon())
            .with_min_inner_size([740., 560.])
            .with_decorations(false),
        centered: true,
        ..Default::default()
    };
    eframe::run_native(
        "RouteZero",
        options,
        Box::new(move |cc| {
            setup(&cc.egui_ctx)?;
            Ok(Box::new(App::new(cfg)))
        }),
    )?;
    Ok(())
}
fn main() {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.first().is_some_and(|v| v == "--apply") {
        std::process::exit(firewall::helper(&args[1..]));
    }
    if let Err(err) = run() {
        use windows::{
            Win32::UI::WindowsAndMessaging::*,
            core::{HSTRING, w},
        };
        unsafe {
            MessageBoxW(
                None,
                &HSTRING::from(err.to_string()),
                w!("RouteZero"),
                MB_OK | MB_ICONERROR,
            );
        }
    }
}

#[cfg(test)]
mod ui_tests;
