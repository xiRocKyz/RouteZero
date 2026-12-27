use super::*;

fn frame(ctx: &Context, app: &mut App, events: Vec<Event>) {
    let raw = RawInput {
        screen_rect: Some(rect(0., 0., 1180., 820.)),
        events,
        ..Default::default()
    };
    let _ = ctx.run(raw, |ctx| {
        let t = Theme::new(&app.cfg);
        t.style(ctx, false);
        app.draw(ctx, t)
    });
}

fn click(ctx: &Context, app: &mut App, x: f32, y: f32) {
    let pos = pos2(x, y);
    for pressed in [true, false] {
        frame(
            ctx,
            app,
            vec![
                Event::PointerMoved(pos),
                Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                },
            ],
        );
    }
    frame(ctx, app, vec![]);
}

#[test]
fn stage_review_cancel_and_filter() {
    let ctx = Context::default();
    setup(&ctx).unwrap();
    let game = Game {
        id: 1,
        name: "Rocket League".into(),
        exe: std::env::current_exe().unwrap().display().to_string(),
        presets: model::catalog(1),
        ..Default::default()
    };
    let mut app = App::new(Config {
        games: vec![game],
        ..Default::default()
    });
    app.live = Ok(Snapshot {
        enabled: true,
        ..Default::default()
    });
    frame(&ctx, &mut app, vec![]);
    click(&ctx, &mut app, 1098., 313.);
    click(&ctx, &mut app, 1098., 375.);
    assert_eq!(app.game().selected.len(), 2);
    click(&ctx, &mut app, 1090., 739.);
    assert!(matches!(&app.dialog,Some(Dialog::Review(p)) if p.targets.len()==4));
    frame(
        &ctx,
        &mut app,
        vec![Event::Key {
            key: Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        }],
    );
    assert!(app.dialog.is_none());
    assert!(app.pending.is_none());
    frame(&ctx, &mut app, vec![]);
    click(&ctx, &mut app, 76., 346.);
    assert_eq!(app.region, "Middle East");
    click(&ctx, &mut app, 476., 267.);
    assert!(app.game().selected.contains("ME4") && app.game().selected.contains("ME6"));
    click(&ctx, &mut app, 476., 267.);
    assert_eq!(app.game().selected.len(), 2);
    click(&ctx, &mut app, 340., 212.);
    frame(&ctx, &mut app, vec![Event::Text("ME6".into())]);
    assert_eq!(app.query, "ME6");
    click(&ctx, &mut app, 1098., 355.);
    assert!(app.game().selected.contains("ME6"));
    click(&ctx, &mut app, 950., 739.);
    assert!(app.game().selected.is_empty());
}

#[test]
fn pause_resume_uses_installed_addresses_and_preserves_drafts() {
    let mut game = Game {
        id: 1,
        exe: "game.exe".into(),
        presets: model::catalog(1),
        ..Default::default()
    };
    game.selected.insert("ME4".into());
    let saved = Plan::from_game(&game);
    let mut app = App::new(Config {
        games: vec![game],
        ..Default::default()
    });
    let live = |p: &Plan| {
        Ok(Snapshot {
            enabled: true,
            pair: [Some(p.clone()), Some(p.clone())],
        })
    };
    app.live = live(&saved);
    app.edit().selected.insert("EU1".into());
    let paused = app.switch_plan().unwrap();
    assert!(!paused.active);
    assert_eq!(paused.targets, saved.targets);
    app.live = live(&paused);
    assert_eq!(app.switch_plan(), Some(saved));
    assert!(!app.proposed().active);
    assert_eq!(app.proposed().targets.len(), 4);
    assert!(!app.live.as_ref().unwrap().matches(&app.proposed()));
    app.live.as_mut().unwrap().pair[0] = None;
    assert!(app.switch_plan().is_none());
}
