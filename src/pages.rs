use super::*;

fn heading(ui: &Ui, t: Theme, r: Rect, k: &str, title: &str, width: f32) -> f32 {
    let h = t.size(46., 36.);
    icon(ui, pos2(r.left() + 16., r.top() + h / 2.), 30., k, t.accent);
    text(
        ui,
        rect(r.left() + 44., r.top(), width - 44., h),
        title,
        t.size(30., 24.),
        "bold",
        t.fg,
    );
    r.top() + h
}

impl App {
    pub(super) fn servers(&mut self, ui: &mut Ui, t: Theme, r: Rect) {
        let (x, w, right) = (r.left(), r.width(), r.right());
        let narrow = w < 700.;
        let mut y = heading(
            ui,
            t,
            r,
            "pad",
            &self.game().name,
            w - if narrow { 174. } else { 314. },
        );
        let by = (y + r.top() - t.button) / 2.;
        let exe = &self.game().exe;
        let launcher = if exe.is_empty() {
            "Choose game file"
        } else if exe.contains("Steam") {
            "Steam"
        } else if exe.contains("Epic") {
            "Epic Games"
        } else if exe.contains("Battle.net") {
            "Battle.net"
        } else {
            "Game file"
        };
        let bw = if narrow { 36. } else { 148. };
        if t.button(
            ui,
            rect(right - 128. - bw, by, bw, t.button),
            "Choose game executable",
            "folder",
            if narrow { "" } else { launcher },
            "secondary",
        ) {
            self.choose();
        }
        if t.button(
            ui,
            rect(right - 118., by, 118., t.button),
            "new-server",
            "plus",
            "Add server",
            "secondary",
        ) {
            self.open(Dialog::AddServer(Server::default()));
        }
        let tabh = t.size(43., 38.);
        t.line(ui, x, y + tabh, w);
        let mut tx = x;
        for (i, (title, width)) in [("All servers", 102.), ("Selected", 94.), ("Custom", 84.)]
            .into_iter()
            .enumerate()
        {
            let row = rect(tx, y, width, tabh);
            let res = t.hit(ui, row, ("tab", i));
            let active = self.tab == i;
            text(
                ui,
                row.with_min_x(tx + 10.),
                title,
                14.,
                "semi",
                if active || res.hovered() {
                    t.accent
                } else {
                    t.muted
                },
            );
            if active {
                ui.painter()
                    .rect_filled(rect(tx, y + tabh - 2., width, 2.), 0, t.accent);
            }
            if res.clicked() {
                self.tab = i;
                self.region.clear();
                self.query.clear();
            }
            tx += width;
        }
        let broad = self.game().broad;
        if self.game().presets.iter().any(|s| !s.networks.is_empty()) {
            let scope = rect(right - 156., y, 156., tabh);
            let res = t.hit(ui, scope, "scope").on_hover_text(
                "Include the wider shared network ranges shown in server details where available.",
            );
            text(
                ui,
                scope,
                "Wider ranges",
                14.,
                "",
                if broad { t.accent } else { t.muted },
            );
            t.toggle(
                ui,
                pos2(right - 22., scope.center().y),
                res.id.with(self.game().id),
                broad,
            );
            if res.clicked() {
                self.edit().broad = !broad;
            }
        } else if matches!(self.game().id, 3..=7) {
            let label = if self.game().id == 7 {
                "Ping endpoints"
            } else {
                "Steam relays"
            };
            text(
                ui,
                rect(right - 132., y, 132., tabh),
                label,
                13.,
                "mono",
                t.muted,
            );
        }
        y += tabh + t.gap;
        let sh = t.size(50., 39.);
        t.field(
            ui,
            rect(x, y, w, sh),
            "query",
            &mut self.query,
            "Search by location, server code or IP",
            true,
            std::mem::take(&mut self.focus),
        );
        y += sh + t.gap;
        if !self.region.is_empty() || (!self.query.trim().is_empty() && self.tab == 0) {
            let filtered = !self.query.trim().is_empty();
            let has_region = !self.region.is_empty();
            if has_region
                && t.button(
                    ui,
                    rect(x, y, 158., t.button),
                    "clear-region",
                    "close",
                    &self.region,
                    "selected",
                )
            {
                self.region.clear();
            }
            let codes: Vec<_> = self
                .game()
                .rows()
                .filter(|s| (!has_region || s.region == self.region) && s.matches(&self.query))
                .map(|s| s.code.clone())
                .collect();
            let all = codes.iter().all(|c| self.game().selected.contains(c));
            if !codes.is_empty()
                && t.button(
                    ui,
                    rect(x + if has_region { 168. } else { 0. }, y, 144., t.button),
                    "region-selection",
                    "",
                    match (all, filtered) {
                        (true, true) => "Clear results",
                        (false, true) => "Select results",
                        (true, false) => "Clear region",
                        _ => "Select region",
                    },
                    "secondary",
                )
            {
                let selected = &mut self.edit().selected;
                for code in codes {
                    if all {
                        selected.remove(&code);
                    } else {
                        selected.insert(code);
                    }
                }
            }
            y += t.button + 8.;
        }
        let plan = self.proposed();
        let n = self.game().selected.len();
        let changed = self.live.as_ref().is_ok_and(|s| !s.matches(&plan));
        let foot = r.bottom() - t.button;
        t.line(ui, x, foot - t.gap, w);
        self.game_switch(ui, t, rect(x, foot, 154., t.button));
        let info = if self.live.is_err() {
            "Check firewall"
        } else if changed {
            "Pending"
        } else if n > 0 {
            "Saved"
        } else {
            ""
        };
        let count = if info.is_empty() {
            format!("{n} selected")
        } else {
            format!("{n} selected  /  {info}")
        };
        text(
            ui,
            rect(x + 164., foot, w - 410., t.button),
            &count,
            13.,
            "mono",
            if changed { t.accent } else { t.muted },
        );
        if n > 0
            && t.button(
                ui,
                rect(right - 246., foot, 90., t.button),
                "clear",
                "",
                "Clear all",
                "quiet",
            )
        {
            self.edit().selected.clear();
        }
        if t.button(
            ui,
            rect(right - 150., foot, 150., t.button),
            "review",
            "shield",
            if n == 0 && changed {
                "Remove rules"
            } else {
                "Review changes"
            },
            if changed { "primary" } else { "disabled" },
        ) {
            self.review();
        }
        let code = x + w * 0.38;
        let addr = x + w * 0.55;
        for (xx, title) in [
            (x + 12., "LOCATION"),
            (code, "CODE"),
            (addr, "IP / NETWORK"),
            (right - 79., "BLOCK"),
        ] {
            text(ui, rect(xx, y, 119., 28.), title, 13., "mono", t.muted);
        }
        y += 30.;
        t.line(ui, x, y, w);
        let mut child =
            ui.new_child(UiBuilder::new().max_rect(rect(x, y + 1., w, foot - t.gap - y - 3.)));
        let g = self.game();
        let rows: Vec<_> = g
            .rows()
            .filter(|s| {
                (self.region.is_empty() || s.region == self.region)
                    && (self.tab == 0
                        || (self.tab == 1 && g.selected.contains(&s.code))
                        || (self.tab == 2 && s.region == "Custom"))
                    && s.matches(&self.query)
            })
            .collect();
        let mut toggle = None;
        let mut details = None;
        let h = t.size(62., 46.);
        if rows.is_empty() {
            let msg = if self.tab == 1 && n == 0 {
                "Select a server in All servers to stage a block."
            } else if self.query.is_empty() {
                "Use Add server to enter a location and its IPs."
            } else {
                "No servers match your search."
            };
            text(
                &child,
                rect(x + 12., y + 8., w - 24., 46.),
                msg,
                14.,
                "",
                t.muted,
            );
        }
        child.spacing_mut().item_spacing.y = 0.;
        ScrollArea::vertical()
            .id_salt(("rows", g.id, self.tab, &self.region, &self.query))
            .auto_shrink([false, false])
            .show_rows(&mut child, h, rows.len(), |ui, range| {
                for i in range {
                    let s = rows[i];
                    let (row, _) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
                    let on = g.selected.contains(&s.code);
                    let mid = row.center().y;
                    let switch = rect(right - 92., row.top(), 80., h);
                    let res = t
                        .hit(ui, switch, ("toggle", &s.code))
                        .on_hover_text("Stage or clear a block for this server");
                    let detail = t
                        .hit(ui, row.with_max_x(switch.left()), ("detail", &s.code))
                        .on_hover_text("View addresses and source");
                    if res.hovered() || detail.hovered() || on {
                        ui.painter().rect_filled(row, 0, t.hover);
                    } else if i % 2 == 0 {
                        ui.painter().rect_filled(row, 0, t.panel);
                    }
                    icon(
                        ui,
                        pos2(x + 22., mid),
                        18.,
                        "pin",
                        if on { t.accent } else { t.muted },
                    );
                    let sub = if s.country.is_empty() {
                        s.region.clone()
                    } else if narrow || s.region == "Custom" {
                        s.country.clone()
                    } else {
                        format!("{}  ·  {}", s.country, s.region)
                    };
                    text(
                        ui,
                        rect(x + 46., mid - 21., code - x - 48., 22.),
                        &s.city,
                        15.,
                        "semi",
                        t.fg,
                    );
                    text(
                        ui,
                        rect(x + 46., mid + 1., code - x - 48., 19.),
                        &sub,
                        13.,
                        "",
                        t.muted,
                    );
                    text(
                        ui,
                        rect(code, row.top(), addr - code - 5., h),
                        &s.code,
                        14.,
                        "mono",
                        if on { t.accent } else { t.fg },
                    );
                    let mut targets = s.targets(broad).split(',');
                    let first = targets.next().unwrap_or_default();
                    let more = targets.count();
                    let label = if more == 0 {
                        first.to_owned()
                    } else {
                        format!("{first}  +{more}")
                    };
                    text(
                        ui,
                        rect(addr, row.top(), switch.left() - addr, h),
                        &label,
                        13.,
                        "mono",
                        t.muted,
                    );
                    t.toggle(ui, pos2(right - 56., mid), res.id.with("track"), on);
                    if res.clicked() {
                        toggle = Some(s.code.clone());
                    }
                    if detail.clicked() {
                        details = Some(((*s).clone(), s.region == "Custom"));
                    }
                }
            });
        if let Some(code) = toggle {
            let selected = &mut self.edit().selected;
            if !selected.remove(&code) {
                selected.insert(code);
            }
        }
        if let Some((s, custom)) = details {
            self.open(Dialog::Details(s, custom));
        }
    }

    fn game_switch(&mut self, ui: &mut Ui, t: Theme, r: Rect) {
        let installed = self.installed();
        let active = installed.is_some_and(|p| p.active);
        let res = t
            .hit(ui, r, "game-master")
            .on_hover_text(if installed.is_some() {
                "Pause or resume both installed rules. Pending edits stay separate."
            } else if self.game().selected.is_empty() {
                "Select servers and apply changes to turn on blocking."
            } else {
                "Review selected servers and enable blocking."
            });
        if res.hovered() {
            ui.painter().rect_filled(r, 5, t.hover);
        }
        t.toggle(
            ui,
            pos2(r.left() + 22., r.center().y),
            res.id.with(self.game().id),
            active,
        );
        text(
            ui,
            r.with_min_x(r.left() + 52.),
            if active {
                "Blocking on"
            } else if installed.is_some() {
                "Paused"
            } else {
                "Blocking off"
            },
            14.,
            "semi",
            if active { t.accent } else { t.muted },
        );
        if res.clicked() {
            if let Some(plan) = self.switch_plan() {
                self.start_change(ui.ctx(), plan, true);
            } else if self.live.is_err() {
                self.navigate(Page::Rules, self.cfg.current);
            } else if !self.game().selected.is_empty() {
                self.review();
            } else {
                self.navigate(Page::Servers, self.cfg.current);
                self.tab = 0;
                self.query.clear();
                self.region.clear();
                self.open(Dialog::Message("Select the servers you want to block, then choose Review changes. Once saved, this switch pauses and resumes both rules.".into()));
            }
        }
    }
    pub(super) fn rules(&mut self, ui: &mut Ui, t: Theme, r: Rect) {
        let y = heading(ui, t, r, "shield", "Firewall rules", r.width() - 120.);
        if t.button(
            ui,
            rect(r.right() - 112., r.top(), 112., t.button),
            "read",
            "refresh",
            "Refresh",
            "secondary",
        ) {
            self.refresh();
        }
        let mut child = ui.new_child(UiBuilder::new().max_rect(r.with_min_y(y + t.gap)));
        ScrollArea::vertical()
            .id_salt("policy")
            .show(&mut child, |ui| self.policy_body(ui, t));
    }
    fn policy_body(&mut self, ui: &mut Ui, t: Theme) {
        let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), t.button), Sense::hover());
        self.game_switch(ui, t, row.with_min_x(row.right() - 154.));
        text(
            ui,
            row.with_max_x(row.right() - 164.),
            &self.game().name,
            20.,
            "semi",
            t.fg,
        );
        let g = self.game();
        ui.label(
            RichText::new(format!("RouteZero   /   Game {}   /   All profiles", g.id))
                .font(font(13., "mono"))
                .color(t.muted),
        );
        ui.separator();
        let state = match &self.live {
            Err(e) => {
                ui.colored_label(t.error, e);
                return;
            }
            Ok(s) => s,
        };
        if !state.enabled {
            ui.colored_label(
                t.error,
                "Windows Firewall is disabled on an active profile. Rules may have no effect.",
            );
        }
        for (i, title) in ["Inbound", "Outbound"].into_iter().enumerate() {
            ui.add_space(6.);
            ui.label(RichText::new(title).font(font(15., "semi")));
            if let Some(rule) = &state.pair[i] {
                ui.label(
                    RichText::new(format!(
                        "{}   {}",
                        match (rule.tcp, rule.active) {
                            (true, true) => "TCP · On",
                            (true, false) => "TCP · Paused",
                            (false, true) => "UDP · On",
                            (false, false) => "UDP · Paused",
                        },
                        rule.exe
                    ))
                    .font(font(13., "mono"))
                    .color(t.muted),
                );
                if rule.targets.is_empty() {
                    ui.colored_label(t.error, "Modified rule. Review it in Windows Firewall.");
                } else {
                    ui.label(
                        RichText::new(rule.csv().replace(',', ", "))
                            .font(font(13., "mono"))
                            .color(t.accent),
                    );
                }
            } else {
                ui.colored_label(t.muted, "No RouteZero rule installed");
            }
            ui.add_space(6.);
            ui.separator();
        }
        ui.label("Rules persist after RouteZero closes. Only the executable shown in each rule is affected.");
        if state.count() > 0 {
            let (row, _) = ui.allocate_exact_size(vec2(186., t.button), Sense::hover());
            if t.button(ui, row, "remove", "close", "Remove game rules", "danger") {
                let mut p = Plan::from_game(g);
                p.targets.clear();
                self.open(Dialog::Review(p));
            }
        } else {
            let (row, _) = ui.allocate_exact_size(vec2(150., t.button), Sense::hover());
            if t.button(ui, row, "servers", "server", "View servers", "primary") {
                self.navigate(Page::Servers, self.cfg.current);
            }
        }
    }
    pub(super) fn settings(&mut self, ui: &mut Ui, t: Theme, r: Rect) {
        let y = heading(ui, t, r, "settings", "Settings", r.width());
        let mut child = ui.new_child(UiBuilder::new().max_rect(r.with_min_y(y + t.gap)));
        ScrollArea::vertical()
            .id_salt("settings")
            .show(&mut child, |ui| self.settings_body(ui, t));
    }
    fn release_settings(&mut self, ui: &mut Ui, t: Theme) {
        use updates::Check;
        ui.label(RichText::new("RouteZero").font(font(20., "semi")));
        let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), t.button), Sense::hover());
        let version = concat!("v", env!("CARGO_PKG_VERSION"));
        let (message, color) = match &self.updates {
            Check::Idle => (format!("Installed version  {version}"), t.muted),
            Check::Checking(_) => ("Checking GitHub…".into(), t.muted),
            Check::Current => (format!("{version} is up to date"), t.accent),
            Check::Available(new) => (format!("{version}  ·  v{new} available"), t.accent),
            Check::Failed(msg) => (msg.clone(), t.error),
        };
        let show_link = matches!(self.updates, Check::Available(_) | Check::Failed(_));
        let right = row.right();
        let left = right - if show_link { 302. } else { 172. };
        let label = row.with_max_x(left - 8.);
        text(ui, label, &message, 14., "", color);
        ui.interact(label, ui.id().with("version-status"), Sense::hover())
            .on_hover_text(&message);
        if show_link
            && t.button(
                ui,
                rect(left, row.top(), 122., t.button),
                "release-link",
                "external",
                "View release",
                "secondary",
            )
        {
            ui.ctx().open_url(OpenUrl::new_tab(updates::RELEASES));
        }
        let checking = matches!(self.updates, Check::Checking(_));
        if t.button(
            ui,
            rect(right - 172., row.top(), 172., t.button),
            "check-updates",
            "refresh",
            if checking {
                "Checking…"
            } else {
                "Check for updates"
            },
            if checking { "disabled" } else { "secondary" },
        ) {
            self.updates.start(ui.ctx());
        }
        let (projects, _) =
            ui.allocate_exact_size(vec2(ui.available_width(), t.button), Sense::hover());
        text(ui, projects, "Other Projects", 15., "", t.fg);
        if t.button(
            ui,
            rect(projects.right() - 112., projects.top(), 112., t.button),
            "rockykit",
            "external",
            "RockyKit",
            "secondary",
        ) {
            ui.ctx().open_url(OpenUrl::new_tab(updates::ROCKYKIT));
        }
    }

    fn settings_body(&mut self, ui: &mut Ui, t: Theme) {
        ui.label(RichText::new("Appearance").font(font(20., "semi")));
        for (index, label) in ["Light theme", "Compact layout"].into_iter().enumerate() {
            let (row, _) = ui
                .allocate_exact_size(vec2(ui.available_width(), t.size(44., 36.)), Sense::hover());
            let res = t.hit(ui, row, label);
            if res.hovered() {
                ui.painter().rect_filled(row, 4, t.hover);
            }
            text(ui, row, label, 15., "", t.fg);
            let flag = if index == 0 {
                &mut self.cfg.light
            } else {
                &mut self.cfg.compact
            };
            text(
                ui,
                row.with_min_x(row.right() - 96.),
                if *flag { "On" } else { "Off" },
                13.,
                "mono",
                if *flag { t.accent } else { t.muted },
            );
            t.toggle(
                ui,
                pos2(row.right() - 27., row.center().y),
                res.id.with("track"),
                *flag,
            );
            if res.clicked() {
                *flag = !*flag;
                self.dirty = true;
            }
        }
        for (label, items, selected) in [
            (
                "Accent",
                &["Lime", "Ice", "Ember", "Iris"][..],
                &mut self.cfg.accent,
            ),
            (
                "Motion",
                &["Normal", "Reduced", "Off"][..],
                &mut self.cfg.motion,
            ),
        ] {
            let (row, _) =
                ui.allocate_exact_size(vec2(ui.available_width(), t.button), Sense::hover());
            text(ui, row, label, 15., "", t.fg);
            for (j, name) in items.iter().enumerate() {
                let bx = row.right() - (items.len() - j) as f32 * 90.;
                if t.button(
                    ui,
                    rect(bx, row.top(), 82., t.button),
                    name,
                    "",
                    name,
                    if *selected == j {
                        "selected"
                    } else {
                        "secondary"
                    },
                ) {
                    *selected = j;
                    self.dirty = true;
                }
            }
        }
        ui.add_space(t.gap);
        ui.separator();
        self.release_settings(ui, t);
        ui.add_space(t.gap);
        ui.separator();
        ui.label(RichText::new(&self.game().name).font(font(20., "semi")));
        let (protocol, _) =
            ui.allocate_exact_size(vec2(ui.available_width(), t.button), Sense::hover());
        text(ui, protocol, "Game protocol", 15., "", t.fg);
        for (tcp, title, offset) in [(false, "UDP", 180.), (true, "TCP", 90.)] {
            if t.button(
                ui,
                rect(protocol.right() - offset, protocol.top(), 82., t.button),
                title,
                "",
                title,
                if self.game().tcp == tcp {
                    "selected"
                } else {
                    "secondary"
                },
            ) {
                self.edit().tcp = tcp;
            }
        }
        let path = &self.game().exe;
        ui.label(
            RichText::new(if path.is_empty() {
                "No executable selected"
            } else {
                path
            })
            .font(font(13., "mono"))
            .color(t.muted),
        );
        let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), t.button), Sense::hover());
        if t.button(
            ui,
            rect(row.left(), row.top(), 172., t.button),
            "choose",
            "folder",
            "Choose game file",
            "secondary",
        ) {
            self.choose();
        }
        if model::title(self.game().id).is_none()
            && t.button(
                ui,
                rect(row.left() + 184., row.top(), 140., t.button),
                "remove-game",
                "close",
                "Remove game",
                "danger",
            )
        {
            self.refresh();
            if self.live.as_ref().is_ok_and(|s| s.count() == 0) {
                self.open(Dialog::RemoveGame);
            } else {
                self.open(Dialog::Message(
                    "Verify and remove this game's firewall rules first.".into(),
                ));
            }
        }
        ui.add_space(t.gap);
        ui.separator();
        ui.label(RichText::new("Server data").font(font(20., "semi")));
        if self.game().id == 1 {
            let (row, _) = ui.allocate_exact_size(vec2(220., t.button), Sense::hover());
            if t.button(
                ui,
                row,
                "logs",
                "refresh",
                "Refresh from local logs",
                "secondary",
            ) {
                let message = rocket::refresh(self.edit()).unwrap_or_else(|e| e);
                self.open(Dialog::Message(message));
            }
            ui.label("Reads up to five recent Rocket League logs in Documents. Replaces previous local observations. No uploads.");
        }
        ui.label("Rocket League and Fortnite list regional probes. Steam games list Valve relays. Overwatch includes community-reported hosts and relay networks. Addresses can rotate.");
        ui.label("Open a server row to inspect its addresses. Blocking can prevent joining a match and may trigger a leaver penalty. Test outside competitive queues.");
    }
}
