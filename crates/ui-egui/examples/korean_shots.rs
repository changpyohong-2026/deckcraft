//! Local: headless screenshots of the Korean interface (kittest + wgpu, no window).
//! `cargo run --release -p deckcraft-ui-egui --example korean_shots -- <out_dir> [lang]`
//! Writes `<out_dir>/<lang>_{home,insert,preferences,palette,editing}.png`; `lang` is `ko` (default) or `en`.
//! With `KOREAN_SHOTS_ALL=1` also `<lang>_tab_<tab>.png` for every ribbon tab and `<lang>_dialog_<id>.png`.

use deckcraft_ui_egui::{Services, SlideApp, dialogs::Dialog};
use serde_json::json;

fn main() -> Result<(), String> {
    let a: Vec<String> = std::env::args().collect();
    let out = std::path::PathBuf::from(a.get(1).ok_or("usage: korean_shots <out_dir> [ko|en]")?);
    let lang = a.get(2).cloned().unwrap_or_else(|| "ko".into());
    std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
    let mut app = SlideApp::new(deckcraft_engine::Session::with_new(), Services::default());
    app.ui.interface_language = lang.clone();
    let mut h = egui_kittest::Harness::builder()
        .with_size(egui::vec2(1440.0, 900.0))
        .with_pixels_per_point(1.0)
        .with_max_steps(1_000_000)
        .wgpu()
        .build_ui_state(
            |ui, app: &mut SlideApp| {
                let ctx = ui.ctx().clone();
                app.logic(&ctx);
                app.ui(ui);
            },
            app,
        );
    let shot = |h: &mut egui_kittest::Harness<'_, SlideApp>, name: &str| -> Result<(), String> {
        for _ in 0..12 {
            h.step();
        }
        let p = out.join(format!("{lang}_{name}.png"));
        h.render().map_err(|e| e.to_string())?.save(&p).map_err(|e| e.to_string())?;
        println!("{}", p.display());
        Ok(())
    };
    shot(&mut h, "home")?;
    h.state_mut().ui.tab = "Insert".into();
    shot(&mut h, "insert")?;
    if std::env::var_os("KOREAN_SHOTS_ALL").is_some() {
        // Every main ribbon tab, the contextual tabs a selection brings up, and every dialog.
        for tab in ["Home", "Insert", "Draw", "Design", "Transitions", "Animations", "Slide Show", "Record", "Review", "View"] {
            h.state_mut().ui.tab = tab.into();
            shot(&mut h, &format!("tab_{}", tab.replace(' ', "_")))?;
        }
        let _ = h.state_mut().run("insert.chart", json!({}));
        for tab in ["Chart Design", "Shape Format"] {
            h.state_mut().ui.tab = tab.into();
            shot(&mut h, &format!("tab_{}", tab.replace(' ', "_")))?;
        }
        let _ = h.state_mut().run("insert.table", json!({"rows": 2, "cols": 3}));
        for tab in ["Table Design", "Layout"] {
            h.state_mut().ui.tab = tab.into();
            shot(&mut h, &format!("tab_{}", tab.replace(' ', "_")))?;
        }
        let _ = h.state_mut().run("edit.undo", json!({}));
        let _ = h.state_mut().run("edit.undo", json!({}));
        let _ = h.state_mut().run("view.slideMaster", json!({}));
        h.state_mut().ui.tab = "Slide Master".into();
        shot(&mut h, "tab_Slide_Master")?;
        let _ = h.state_mut().run("view.closeMaster", json!({}));
        for id in [
            "table",
            "slideSize",
            "headerFooter",
            "hyperlink",
            "setupShow",
            "zoom",
            "comment",
            "altText",
            "outline",
            "renameSection",
            "renameShape",
            "renameLayout",
            "paragraph",
            "about",
            "export",
            "symbol",
            "equation",
            "spelling",
            "accessibility",
            "language",
            "customShow",
            "smartart",
        ] {
            h.state_mut().dialog = Some(Dialog::new(id));
            shot(&mut h, &format!("dialog_{id}"))?;
        }
        h.state_mut().dialog = None;
    }
    h.state_mut().ui.tab = "Home".into();
    h.state_mut().dialog = Some(Dialog::new("preferences"));
    shot(&mut h, "preferences")?;
    h.state_mut().dialog = None;
    h.state_mut().palette = Some(("슬라이드".into(), 0));
    shot(&mut h, "palette")?;
    h.state_mut().palette = None;
    // Slide text typed through the IME path (preedit, then commit) into the title placeholder.
    let title = h.state().session.doc().ok().and_then(|d| d.current_slide()).and_then(|s| s.shapes.first()).map(|s| s.id.0).ok_or("no title")?;
    h.state_mut().session.execute("edit.select", &json!({"ids": [title]})).map_err(|e| e.to_string())?;
    for ev in [
        egui::Event::Ime(egui::ImeEvent::Preedit { text: "한".into(), active_range_chars: None }),
        egui::Event::Ime(egui::ImeEvent::Commit("한".into())),
        egui::Event::Ime(egui::ImeEvent::Preedit { text: "글".into(), active_range_chars: None }),
        egui::Event::Ime(egui::ImeEvent::Commit("글".into())),
        egui::Event::Text(" 슬라이드".into()),
    ] {
        h.input_mut().events.push(ev);
        h.step();
    }
    let text = h.state_mut().session.execute("text.get", &json!({"id": title})).map_err(|e| e.to_string())?;
    println!("title text: {}", text["text"]);
    shot(&mut h, "editing")?;
    Ok(())
}
