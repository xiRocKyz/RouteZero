use crate::model::Config;
use eframe::egui::*;

pub const ACCENTS: [(&str, u32, u32); 4] = [
    ("Lime", 0xc3fa5c, 0x416d04),
    ("Ice", 0x69d8ff, 0x00698e),
    ("Ember", 0xff9067, 0xb14010),
    ("Iris", 0xc1a6ff, 0x6c40c2),
];
pub fn rgb(v: u32) -> Color32 {
    Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
}
pub fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_min_size(pos2(x, y), vec2(w, h))
}
pub fn font(px: f32, face: &str) -> FontId {
    FontId::new(
        px,
        match face {
            "mono" => FontFamily::Monospace,
            "bold" | "semi" => FontFamily::Name(face.into()),
            _ => FontFamily::Proportional,
        },
    )
}
pub fn setup(ctx: &Context) -> std::io::Result<()> {
    let mut fonts = FontDefinitions::empty();
    let base = std::path::PathBuf::from(std::env::var_os("WINDIR").unwrap_or("C:\\Windows".into()))
        .join("Fonts");
    for (face, file) in [
        ("normal", "segoeui"),
        ("bold", "segoeuib"),
        ("semi", "seguisb"),
        ("mono", "consola"),
    ] {
        let family = font(14., face).family;
        let data = std::fs::read(base.join(format!("{file}.ttf")))?;
        fonts
            .font_data
            .insert(face.into(), FontData::from_owned(data).into());
        fonts.families.insert(family, vec![face.into()]);
    }
    ctx.set_fonts(fonts);
    Ok(())
}
#[derive(Clone, Copy)]
pub struct Theme {
    pub bg: Color32,
    pub panel: Color32,
    pub side: Color32,
    pub fg: Color32,
    pub muted: Color32,
    pub line: Color32,
    pub hover: Color32,
    pub error: Color32,
    pub accent: Color32,
    pub ink: Color32,
    pub compact: bool,
    pub gap: f32,
    pub pad: f32,
    pub button: f32,
    pub motion: f32,
}

impl Theme {
    pub fn new(cfg: &Config) -> Self {
        let c = cfg.compact;
        let (_, dark, light) = ACCENTS[cfg.accent];
        let [bg, panel, side, fg, muted, line, hover, error, accent, ink] = if cfg.light {
            [
                0xf5f7f9, 0xffffff, 0xe9eef2, 0x121c25, 0x51606e, 0xd4dce3, 0xdae3eb, 0xb22e22,
                light, 0xffffff,
            ]
        } else {
            [
                0x171a1d, 0x22272b, 0x101315, 0xf1f4f5, 0xa6b1b7, 0x343a40, 0x2c343b, 0xff9687,
                dark, 0x101315,
            ]
        }
        .map(rgb);
        Self {
            bg,
            panel,
            side,
            fg,
            muted,
            line,
            hover,
            error,
            accent,
            ink,
            compact: c,
            gap: if c { 8. } else { 14. },
            pad: if c { 14. } else { 26. },
            button: if c { 30. } else { 34. },
            motion: [0.12, 0.045, 0.][cfg.motion],
        }
    }
    pub fn size(self, normal: f32, small: f32) -> f32 {
        if self.compact { small } else { normal }
    }
    pub fn style(self, ctx: &Context, light: bool) {
        let mut v = if light {
            Visuals::light()
        } else {
            Visuals::dark()
        };
        v.override_text_color = Some(self.fg);
        v.panel_fill = self.bg;
        v.window_fill = self.bg;
        v.extreme_bg_color = self.panel;
        v.faint_bg_color = self.side;
        v.selection.bg_fill = self.accent.gamma_multiply(0.32);
        v.selection.stroke = Stroke::new(1_f32, self.accent);
        v.widgets.noninteractive.fg_stroke.color = self.muted;
        v.widgets.inactive.bg_fill = self.panel;
        v.widgets.inactive.fg_stroke.color = self.muted;
        v.widgets.inactive.bg_stroke = Stroke::new(1_f32, self.line);
        for w in [
            &mut v.widgets.hovered,
            &mut v.widgets.active,
            &mut v.widgets.open,
        ] {
            w.bg_fill = self.hover;
            w.fg_stroke.color = self.accent;
            w.bg_stroke = Stroke::new(1_f32, self.accent);
            w.expansion = 0.;
        }
        ctx.style_mut(|s| {
            s.visuals = v;
            s.animation_time = self.motion;
            s.spacing.item_spacing = vec2(8., 8.);
            s.text_styles.insert(TextStyle::Body, font(14., ""));
            s.text_styles.insert(TextStyle::Button, font(13., ""));
        });
    }
    pub fn line(self, ui: &Ui, x: f32, y: f32, w: f32) {
        ui.painter()
            .hline(x..=x + w, y, Stroke::new(1_f32, self.line));
    }
    pub fn hit(self, ui: &mut Ui, r: Rect, key: impl std::hash::Hash) -> Response {
        let res = ui
            .interact(r, ui.id().with(key), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand);
        if res.has_focus() {
            ui.painter()
                .rect_stroke(r, 4, Stroke::new(1_f32, self.accent), StrokeKind::Outside);
        }
        res
    }
    pub fn button(
        self,
        ui: &mut Ui,
        r: Rect,
        key: &str,
        icon_name: &str,
        label: &str,
        kind: &str,
    ) -> bool {
        let disabled = kind == "disabled";
        let res = (!disabled).then(|| self.hit(ui, r, key));
        let hot = res.as_ref().is_some_and(|v| v.hovered());
        let primary = kind == "primary" || disabled;
        let quiet = kind == "quiet";
        let color = if primary {
            self.ink
        } else if hot || kind == "selected" {
            self.accent
        } else if kind == "danger" {
            self.error
        } else if quiet {
            self.muted
        } else {
            self.fg
        };
        let fill = if primary {
            self.accent.gamma_multiply(if disabled {
                0.45
            } else if hot {
                0.88
            } else {
                1.
            })
        } else if hot || kind == "selected" {
            self.hover
        } else if quiet {
            Color32::TRANSPARENT
        } else {
            self.panel
        };
        ui.painter().rect_filled(r, 5, fill);
        if !primary && !quiet {
            ui.painter()
                .rect_stroke(r, 5, Stroke::new(1_f32, self.line), StrokeKind::Inside);
        }
        if label.is_empty() {
            icon(ui, r.center(), 18., icon_name, color);
            if let Some(res) = &res {
                res.clone().on_hover_text(key);
            }
        } else {
            let face = if primary || kind == "selected" {
                "semi"
            } else {
                ""
            };
            let offset = if icon_name.is_empty() { 0. } else { 24. };
            let width = ui
                .painter()
                .layout_no_wrap(label.into(), font(13., face), color)
                .size()
                .x;
            let x = r.left() + ((r.width() - width - offset) / 2.).max(5.);
            if offset > 0. {
                icon(ui, pos2(x + 8., r.center().y), 17., icon_name, color);
            }
            text(
                ui,
                rect(x + offset, r.top(), r.right() - x - offset - 3., r.height()),
                label,
                13.,
                face,
                color,
            );
        }
        res.is_some_and(|r| r.clicked())
    }
    pub fn toggle(self, ui: &Ui, center: Pos2, id: Id, on: bool) {
        let f = if self.motion == 0. {
            on as u8 as f32
        } else {
            ui.ctx().animate_bool_with_time_and_easing(
                id,
                on,
                self.motion,
                emath::easing::quadratic_out,
            )
        };
        ui.painter().rect_filled(
            Rect::from_center_size(center, vec2(38., 21.)),
            11,
            if on { self.accent } else { self.muted },
        );
        ui.painter()
            .circle_filled(center + vec2(-8.5 + 17. * f, 0.), 7.5, self.ink);
    }
    #[allow(clippy::too_many_arguments)]
    pub fn field(
        self,
        ui: &mut Ui,
        r: Rect,
        key: &str,
        value: &mut String,
        hint: &str,
        search: bool,
        focus: bool,
    ) -> Response {
        let id = ui.id().with(key);
        if focus {
            ui.memory_mut(|m| m.request_focus(id))
        }
        let focused = ui.memory(|m| m.has_focus(id));
        ui.painter().rect(
            r,
            6,
            self.panel,
            Stroke::new(1_f32, if focused { self.accent } else { self.line }),
            StrokeKind::Inside,
        );
        let mut edit = r.shrink2(vec2(10., 1.));
        if search {
            icon(
                ui,
                pos2(r.left() + 24., r.center().y),
                20.,
                "search",
                if focused { self.accent } else { self.muted },
            );
            edit.min.x = r.left() + 46.;
            edit.max.x = r.right() - 44.;
            if !value.is_empty()
                && self.button(
                    ui,
                    rect(r.right() - 39., r.center().y - 15., 30., 30.),
                    "Clear search",
                    "close",
                    "",
                    "quiet",
                )
            {
                value.clear();
            }
        }
        ui.put(
            edit,
            TextEdit::singleline(value)
                .id(id)
                .frame(false)
                .font(font(if search { 17. } else { 14. }, ""))
                .hint_text(RichText::new(hint).color(self.muted))
                .vertical_align(Align::Center)
                .margin(0)
                .desired_width(edit.width())
                .char_limit(if key == "hosts" { 4096 } else { 100 }),
        )
    }
}

pub fn text(ui: &Ui, r: Rect, s: &str, px: f32, face: &str, color: Color32) {
    if r.width() <= 0. || !ui.is_rect_visible(r) {
        return;
    }
    let mut job =
        eframe::egui::text::LayoutJob::simple_singleline(s.to_owned(), font(px, face), color);
    job.wrap.max_width = r.width();
    job.wrap.max_rows = 1;
    let galley = ui.painter().layout_job(job);
    ui.painter().galley(
        pos2(r.left(), r.center().y - galley.size().y / 2.),
        galley,
        color,
    );
}

pub fn window_icon() -> IconData {
    let mut rgba = Vec::with_capacity(64 * 64 * 4);
    let theme = Theme::new(&Config::default());
    for y in 0..64 {
        for x in 0..64 {
            let x = x as f32 / 2.0;
            let y = (y as f32 - 6.0) / 2.0;
            let left = x >= 14.0 - (y - 1.0) * 14.0 / 23.0
                && x <= 14.0 + (y - 1.0) * 4.0 / 7.0
                && x <= 8.0 + (24.0 - y) * 10.0 / 16.0;
            let right = (x - 22.0).abs() <= (y - 8.0) * 10.0 / 16.0
                && (x - 22.0).abs() >= (y - 19.0) * 3.0 / 5.0;
            let color = if (left || right) && y <= 24.0 {
                theme.accent
            } else {
                theme.side
            };
            rgba.extend(color.to_array());
        }
    }
    IconData {
        rgba,
        width: 64,
        height: 64,
    }
}
pub fn logo(p: &Painter, origin: Pos2, size: f32, c: Color32) {
    for shape in [
        &[(0., 24.), (14., 1.), (18., 8.), (8., 24.)][..],
        &[
            (12., 24.),
            (22., 8.),
            (32., 24.),
            (25., 24.),
            (22., 19.),
            (19., 24.),
        ][..],
    ] {
        let pts: Vec<_> = shape
            .iter()
            .map(|(x, y)| origin + vec2(*x, *y) * (size / 32.))
            .collect();
        if pts.len() == 4 {
            p.add(Shape::convex_polygon(pts, c, Stroke::NONE));
        } else {
            for ids in [[0, 1, 4, 5], [1, 2, 3, 4]] {
                p.add(Shape::convex_polygon(
                    ids.map(|i| pts[i]).to_vec(),
                    c,
                    Stroke::NONE,
                ));
            }
        }
    }
}
pub fn icon(ui: &Ui, at: Pos2, size: f32, k: &str, c: Color32) {
    let p = ui.painter();
    let sc = size / 24.;
    let pt = |x: f32, y: f32| at + vec2(x - 12., y - 12.) * sc;
    let pen = Stroke::new(if size >= 26. { 2. } else { 1.5_f32 }, c);
    let path = |points: &[(i32, i32)]| {
        p.add(Shape::line(
            points
                .iter()
                .map(|(x, y)| pt(*x as f32, *y as f32))
                .collect(),
            pen,
        ));
    };
    let circle = |x, y, r: f32| {
        p.circle_stroke(pt(x, y), sc * r, pen);
    };
    match k {
        "close" => {
            path(&[(5, 5), (19, 19)]);
            path(&[(19, 5), (5, 19)])
        }
        "min" => path(&[(4, 12), (20, 12)]),
        "max" => path(&[(5, 5), (19, 5), (19, 19), (5, 19), (5, 5)]),
        "back" => path(&[(15, 5), (8, 12), (15, 19)]),
        "next" => path(&[(9, 5), (16, 12), (9, 19)]),
        "collapse" => {
            path(&[(9, 4), (9, 20)]);
            path(&[(3, 4), (21, 4), (21, 20), (3, 20), (3, 4)]);
        }
        "check" => path(&[(3, 12), (9, 18), (21, 5)]),
        "plus" => {
            path(&[(3, 12), (21, 12)]);
            path(&[(12, 3), (12, 21)])
        }
        "folder" => path(&[
            (2, 6),
            (2, 20),
            (22, 20),
            (22, 7),
            (11, 7),
            (9, 4),
            (2, 4),
            (2, 6),
            (2, 10),
            (22, 10),
        ]),
        "search" => {
            circle(10., 10., 7.);
            path(&[(15, 15), (21, 21)])
        }
        "info" => {
            circle(12., 12., 9.5);
            path(&[(12, 11), (12, 17)]);
            path(&[(12, 7), (12, 8)])
        }
        "shield" => {
            path(&[
                (12, 2),
                (21, 6),
                (20, 15),
                (17, 19),
                (12, 22),
                (7, 19),
                (4, 15),
                (3, 6),
                (12, 2),
            ]);
            path(&[(8, 12), (11, 15), (16, 9)])
        }
        "server" => {
            for y in [4, 14] {
                path(&[(2, y), (22, y), (22, y + 6), (2, y + 6), (2, y)]);
                path(&[(5, y + 3), (7, y + 3)])
            }
        }
        "pin" => {
            circle(12., 10., 3.);
            path(&[
                (12, 22),
                (6, 15),
                (4, 10),
                (5, 6),
                (8, 3),
                (12, 2),
                (16, 3),
                (19, 6),
                (20, 10),
                (18, 15),
                (12, 22),
            ])
        }
        "focus" => {
            for (x, y) in [(1, 1), (-1, 1), (1, -1), (-1, -1)] {
                path(&[
                    (12 + x * 4, 12 + y * 9),
                    (12 + x * 9, 12 + y * 9),
                    (12 + x * 9, 12 + y * 4),
                ]);
            }
            circle(12., 12., 3.);
        }
        "swords" => {
            path(&[(5, 20), (10, 15), (16, 9), (20, 4), (16, 4), (13, 7)]);
            path(&[(19, 20), (4, 5), (4, 3), (8, 4), (18, 14)]);
            path(&[(3, 14), (10, 21)]);
            path(&[(14, 21), (21, 14)]);
        }
        "keyhole" => {
            circle(12., 12., 9.5);
            circle(12., 10., 2.5);
            path(&[(12, 12), (12, 17)]);
        }
        "team" => {
            path(&[
                (9, 3),
                (15, 3),
                (15, 9),
                (21, 9),
                (21, 15),
                (15, 15),
                (15, 21),
                (9, 21),
                (9, 15),
                (3, 15),
                (3, 9),
                (9, 9),
                (9, 3),
            ]);
        }
        "fort" => {
            path(&[
                (3, 4),
                (7, 4),
                (7, 8),
                (10, 8),
                (10, 4),
                (14, 4),
                (14, 8),
                (17, 8),
                (17, 4),
                (21, 4),
                (21, 11),
                (19, 13),
                (19, 21),
                (5, 21),
                (5, 13),
                (3, 11),
                (3, 4),
            ]);
            path(&[(10, 21), (10, 16), (14, 16), (14, 21)]);
        }
        "target" => {
            circle(12., 12., 8.);
            for (x, y) in [(1, 0), (0, 1), (-1, 0), (0, -1)] {
                path(&[(12 + x * 5, 12 + y * 5), (12 + x * 11, 12 + y * 11)])
            }
            circle(12., 12., 1.);
        }
        "car" => {
            path(&[
                (3, 16),
                (2, 15),
                (2, 12),
                (6, 11),
                (10, 7),
                (16, 7),
                (19, 11),
                (22, 12),
                (22, 16),
                (20, 16),
            ]);
            path(&[(8, 16), (15, 16)]);
            circle(5.6, 16.3, 2.3);
            circle(17.6, 16.3, 2.3);
            path(&[(9, 11), (16, 11)])
        }
        "pad" => {
            path(&[
                (2, 18),
                (4, 7),
                (7, 5),
                (17, 5),
                (20, 7),
                (22, 18),
                (20, 20),
                (15, 15),
                (9, 15),
                (4, 20),
                (2, 18),
            ]);
            path(&[(6, 10), (10, 10)]);
            path(&[(8, 8), (8, 12)]);
            circle(15., 11., 0.55);
            circle(17.5, 9., 0.55)
        }
        "settings" => {
            circle(12., 12., 3.4);
            path(&[
                (10, 2),
                (14, 2),
                (15, 5),
                (18, 6),
                (20, 6),
                (22, 10),
                (20, 12),
                (22, 15),
                (20, 19),
                (17, 18),
                (15, 19),
                (14, 22),
                (10, 22),
                (9, 19),
                (7, 18),
                (4, 19),
                (2, 15),
                (4, 12),
                (2, 9),
                (4, 5),
                (7, 6),
                (9, 5),
                (10, 2),
            ])
        }
        "refresh" => {
            path(&[(3, 11), (5, 6), (10, 3), (15, 3), (21, 8), (21, 3)]);
            path(&[(21, 8), (15, 8)]);
            path(&[(21, 13), (19, 18), (14, 21), (9, 21), (3, 16), (3, 21)]);
            path(&[(3, 16), (9, 16)])
        }
        "globe" => {
            circle(12., 12., 10.);
            path(&[(2, 12), (22, 12)]);
            path(&[
                (12, 2),
                (8, 8),
                (8, 16),
                (12, 22),
                (16, 16),
                (16, 8),
                (12, 2),
            ])
        }
        _ => {}
    }
}

// An original wireframe ridge, drawn at the sidebar's width in logical pixels.
pub fn ridge(ui: &Ui, r: Rect, t: Theme) {
    let p = ui.painter().with_clip_rect(r);
    let map = |x: f32, y: f32| r.left_bottom() + vec2(x, -y);
    let peaks = [
        (0., 58.),
        (24., 74.),
        (48., 53.),
        (89., 86.),
        (108., 73.),
        (147., 118.),
        (174., 82.),
        (184., 91.),
        (208., 64.),
    ];
    for i in 0..12 {
        let z = i as f32 / 12.;
        let points = peaks
            .iter()
            .map(|&(x, y)| {
                map(
                    x + (x * 0.06 + z * 3.).sin() * 16. * z,
                    y * (1. - z) - z * 13.,
                )
            })
            .collect();
        p.add(Shape::line(points, Stroke::new(1_f32, t.line)));
    }
    let route = [(0., 38.), (42., 47.), (76., 33.), (111., 52.), (147., 118.)];
    p.add(Shape::line(
        route.map(|(x, y)| map(x, y)).to_vec(),
        Stroke::new(1_f32, t.accent),
    ));
    for (x, y) in route.into_iter().skip(1) {
        p.circle_filled(map(x, y), 3., t.side);
        p.circle_stroke(map(x, y), 2.5, Stroke::new(1_f32, t.accent));
    }
    p.circle_stroke(map(147., 118.), 7., Stroke::new(1_f32, t.accent));
}
