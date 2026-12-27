use super::*;

fn field(ui: &mut Ui, t: Theme, key: &str, title: &str, hint: &str, value: &mut String) {
    ui.label(title);
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 36.), Sense::hover());
    t.field(ui, r, key, value, hint, false, false);
}
fn action(ui: &mut Ui, t: Theme, key: &str, title: &str, kind: &str) -> bool {
    let width = ui
        .painter()
        .layout_no_wrap(title.to_string(), font(13., "semi"), t.fg)
        .size()
        .x
        + 26.;
    let (r, _) = ui.allocate_exact_size(vec2(width, t.button), Sense::hover());
    t.button(ui, r, key, "", title, kind)
}

impl App {
    pub(super) fn modal(&mut self, ctx: &Context, t: Theme) {
        let Some(mut d) = self.dialog.take() else {
            return;
        };
        let mut close = false;
        let mut confirmed = false;
        let mut remove = None;
        let locked = matches!(d, Dialog::Working);
        let (title, ok) = match &d {
            Dialog::Choose(_) => ("Choose game file", "Browse…"),
            Dialog::AddGame(..) => ("Add game", "Add game"),
            Dialog::AddServer(_) => ("Add server", "Add server"),
            Dialog::Review(p) if p.targets.is_empty() => ("Remove firewall rules?", "Remove rules"),
            Dialog::Review(_) => ("Review firewall rules", "Apply rules"),
            Dialog::RemoveGame => ("Remove game?", "Remove game"),
            Dialog::Working => ("Waiting for Windows…", ""),
            Dialog::Message(_) => ("RouteZero", "Close"),
            Dialog::Details(..) => ("Server details", "Done"),
        };
        let id = Id::new(("dialog", title));
        let body = |ui: &mut Ui| {
            ui.set_width(492.);
            ui.spacing_mut().item_spacing.y = 10.;
            ui.label(RichText::new(title).font(font(24., "bold")));
            ui.separator();
            match &mut d {
                Dialog::Choose(found) => {
                    ui.label(format!("Select the {} installation to filter. Only one executable is blocked per game.",self.game().name));
                    ScrollArea::vertical().max_height(180.).show(ui, |ui| {
                        for path in found {
                            let (r, _) = ui.allocate_exact_size(
                                vec2(ui.available_width(), 46.),
                                Sense::hover(),
                            );
                            let res = t.hit(ui, r, path.as_str()).on_hover_text(path.as_str());
                            ui.painter().rect_filled(
                                r,
                                5,
                                if res.hovered() { t.hover } else { t.panel },
                            );
                            text(
                                ui,
                                r.shrink2(vec2(9., 0.)),
                                path,
                                13.,
                                "mono",
                                if path == &self.game().exe {
                                    t.accent
                                } else {
                                    t.fg
                                },
                            );
                            if res.clicked() {
                                self.edit().exe = path.clone();
                                close = true;
                            }
                        }
                    });
                }
                Dialog::AddGame(name, path) => {
                    field(ui, t, "game-name", "Game name", "Game title", name);
                    if action(ui, t, "game-exe", "Choose executable…", "secondary")
                        && let Some(file) = firewall::browse()
                    {
                        *path = file;
                    }
                    ui.label(
                        RichText::new(path.as_str())
                            .font(font(13., "mono"))
                            .color(t.muted),
                    );
                }
                Dialog::AddServer(s) => {
                    field(
                        ui,
                        t,
                        "location",
                        "Location",
                        "City or geographic region",
                        &mut s.city,
                    );
                    field(
                        ui,
                        t,
                        "code",
                        "Server label",
                        "In-game code or a unique name",
                        &mut s.code,
                    );
                    field(
                        ui,
                        t,
                        "hosts",
                        "Remote IPs or CIDRs",
                        "Separate addresses with commas",
                        &mut s.hosts,
                    );
                    ui.colored_label(t.muted,"Use server addresses only. Custom entries use exactly the addresses you enter.");
                }
                Dialog::Details(s, custom) => {
                    ui.label(
                        RichText::new(format!("{}   /   {}", s.city, s.code))
                            .font(font(20., "semi")),
                    );
                    ui.label(if *custom{"Custom entry. Addresses supplied locally."}else if self.game().id==1{"Rocket League region probes, December 2026. The code and location are inferred from log order and cloud geography. Match hosts can differ."}else{"Overwatch custom match observations, February 2026. Blizzard relays can serve multiple regions."});
                    ScrollArea::vertical().max_height(168.).show(ui, |ui| {
                        ui.label(RichText::new(s.hosts.replace(',', "\n")).font(font(13., "mono")));
                        if !s.networks.is_empty() {
                            ui.label("Matching cloud ranges (shared infrastructure)");
                            ui.label(
                                RichText::new(s.networks.replace(',', "\n"))
                                    .font(font(13., "mono")),
                            );
                        }
                    });
                    if action(ui, t, "copy", "Copy targets", "secondary") {
                        ctx.copy_text(s.targets(self.game().broad).to_owned());
                    }
                    if *custom && action(ui, t, "delete", "Delete custom entry", "danger") {
                        remove = Some(s.code.clone());
                        close = true;
                    }
                }
                Dialog::Review(plan) => {
                    ui.label(RichText::new(self.game().name.as_str()).font(font(20., "semi")));
                    if plan.targets.is_empty() {
                        ui.label(
                            "Remove both RouteZero rules for this game and clear the selection?",
                        );
                    } else {
                        ui.label(format!("Block inbound and outbound {} on all firewall profiles. These rules replace this game's previous pair and persist after closing RouteZero.",if plan.tcp{"TCP"}else{"UDP"}));
                        ScrollArea::vertical().max_height(92.).show(ui, |ui| {
                            ui.label(
                                RichText::new(&plan.exe)
                                    .font(font(13., "mono"))
                                    .color(t.muted),
                            );
                            for s in self
                                .game()
                                .rows()
                                .filter(|s| self.game().selected.contains(&s.code))
                            {
                                ui.label(
                                    RichText::new(format!(
                                        "{}   {}   {}",
                                        s.code,
                                        s.city,
                                        s.targets(self.game().broad).replace(',', ", ")
                                    ))
                                    .font(font(13., "mono")),
                                );
                            }
                        });
                        if self.game().id == 1 {
                            ui.label("Rocket League codes are inferred from region probes. Match addresses can differ.");
                        }
                        if self.game().broad {
                            ui.colored_label(t.error,"Shared provider ranges may also block unrelated traffic from this game.");
                        }
                        ui.label("Blocks can cause failed joins or leaver penalties. Matchmaking may still assign a blocked server. Test outside ranked play.");
                    }
                    ui.colored_label(t.muted, "Windows may request administrator permission.");
                }
                Dialog::Working => {
                    ui.label("Approve the Windows prompt to update and verify the rules.");
                }
                Dialog::RemoveGame => {
                    ui.label("Delete this game and all its custom server entries from RouteZero?");
                }
                Dialog::Message(s) => {
                    ui.label(s.as_str());
                }
            }
            if !self.error.is_empty() {
                ui.colored_label(t.error, &self.error);
            }
            if !locked {
                ui.separator();
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    confirmed = action(
                        ui,
                        t,
                        "accept",
                        ok,
                        if ok.starts_with("Remove") {
                            "danger"
                        } else {
                            "primary"
                        },
                    );
                    if !matches!(d, Dialog::Message(_) | Dialog::Details(..)) {
                        close |= action(ui, t, "cancel", "Cancel", "secondary");
                    }
                });
            }
        };
        let modal = Modal::new(id)
            .area(Modal::default_area(id).fade_in(false))
            .frame(
                Frame::NONE
                    .fill(t.bg)
                    .corner_radius(8)
                    .inner_margin(16)
                    .stroke(Stroke::new(1_f32, t.line)),
            )
            .backdrop_color(Color32::from_rgba_unmultiplied(7, 10, 14, 153))
            .show(ctx, body);
        if let Some(code) = remove {
            let g = self.edit();
            g.selected.remove(&code);
            g.custom.retain(|s| s.code != code);
            self.region.clear();
        }
        if !locked && (close || modal.should_close()) {
            return;
        }
        if confirmed {
            match &d {
                Dialog::Choose(_) => {
                    if let Some(file) = firewall::browse() {
                        if model::valid_exe(&file) {
                            self.edit().exe = file;
                            return;
                        }
                        self.error = "Select a local .exe file.".into();
                    }
                }
                Dialog::AddGame(name, path) => {
                    if name.trim().is_empty() || !model::valid_exe(path) {
                        self.error = "Enter a game name and choose a local executable.".into();
                    } else {
                        let id = std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .unwrap_or_default()
                            .as_millis() as u64;
                        self.cfg.games.push(Game {
                            id,
                            name: name.trim().into(),
                            exe: path.clone(),
                            ..Default::default()
                        });
                        self.navigate(Page::Servers, self.cfg.games.len() - 1);
                        return;
                    }
                }
                Dialog::AddServer(s) => match self.edit().add(s.clone()) {
                    Ok(()) => {
                        self.query.clear();
                        self.region.clear();
                        self.tab = 2;
                        return;
                    }
                    Err(e) => self.error = e,
                },
                Dialog::Review(p) => {
                    if let Err(e) = p.validate() {
                        self.error = e;
                    } else {
                        let (tx, rx) = mpsc::channel();
                        self.pending = Some((p.clone(), rx));
                        let ctx = ctx.clone();
                        let plan = p.clone();
                        std::thread::spawn(move || {
                            let _ = tx.send(firewall::elevate(&plan));
                            ctx.request_repaint();
                        });
                        self.open(Dialog::Working);
                        return;
                    }
                }
                Dialog::RemoveGame => {
                    self.cfg.games.remove(self.cfg.current);
                    self.history.clear();
                    self.future.clear();
                    self.show_page((Page::Servers, 0));
                    return;
                }
                _ => return,
            }
        }
        self.dialog = Some(d);
    }
}
