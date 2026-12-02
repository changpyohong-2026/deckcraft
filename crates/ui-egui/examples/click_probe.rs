//! Local probe: clicks points in the headless window, times frames after each click, saves shots.
//! `cargo run --release -p deckcraft-ui-egui --example click_probe -- <out_prefix> [x,y]...`

use deckcraft_ui_egui::{SlideApp, Services};

static READY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let out = a[1].clone();
    let app = SlideApp::new(deckcraft_engine::Session::new(), Services::default());
    let mut h = egui_kittest::Harness::builder()
        .with_size(egui::vec2(1440.0, 900.0))
        .with_pixels_per_point(1.0)
        .with_max_steps(1_000_000)
        .wgpu()
        .build_ui_state(
            |ui, app: &mut SlideApp| {
                if !READY.load(std::sync::atomic::Ordering::Relaxed) {
                    return;
                }
                let ctx = ui.ctx().clone();
                app.logic(&ctx);
                app.ui(ui);
            },
            app,
        );
    READY.store(true, std::sync::atomic::Ordering::Relaxed);
    for _ in 0..10 {
        h.step();
    }
    h.render().unwrap().save(format!("{out}.0.png")).unwrap();
    for (k, xy) in a[2..].iter().enumerate() {
        if let Some(t) = xy.strip_prefix("type:") {
            h.input_mut().events.push(egui::Event::Text(t.to_string()));
            for _ in 0..30 {
                h.step();
            }
            continue;
        }
        if xy == "selectall" {
            let m = egui::Modifiers { ctrl: true, command: true, ..Default::default() };
            h.input_mut().events.push(egui::Event::Key { key: egui::Key::A, physical_key: None, pressed: true, repeat: false, modifiers: m });
            h.step();
            h.input_mut().events.push(egui::Event::Key { key: egui::Key::A, physical_key: None, pressed: false, repeat: false, modifiers: Default::default() });
            for _ in 0..10 {
                h.step();
            }
            continue;
        }
        let dbl = xy.starts_with("dbl:");
        let xy = xy.trim_start_matches("dbl:");
        let (x, y) = xy.split_once(',').unwrap();
        let pos = egui::pos2(x.parse().unwrap(), y.parse().unwrap());
        h.input_mut().events.push(egui::Event::PointerMoved(pos));
        h.step();
        for _ in 0..(if dbl { 2 } else { 1 }) {
            for pressed in [true, false] {
                h.input_mut().events.push(egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() });
                h.step();
            }
        }
        let t0 = std::time::Instant::now();
        let mut worst = 0.0f64;
        for _ in 0..120 {
            let t = std::time::Instant::now();
            h.step();
            worst = worst.max(t.elapsed().as_secs_f64() * 1e3);
        }
        println!("click {} at {xy}: 120 frames in {:.2} s, slowest frame {worst:.1} ms", k + 1, t0.elapsed().as_secs_f64());
        h.render().unwrap().save(format!("{out}.{}.png", k + 1)).unwrap();
    }
}
