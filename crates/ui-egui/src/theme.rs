//! Design tokens (light, PowerPoint-like; and dark) and fonts for the UI.

use egui::{Color32, CornerRadius, FontData, FontDefinitions, FontFamily, Stroke, Visuals};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Brightness {
    #[default]
    Light,
    Dark,
}

/// Every colour the chrome uses.
#[derive(Clone, Copy, Debug)]
pub struct Tokens {
    pub dark: bool,
    /// Window background (title bar, tab row, side panes).
    pub chrome: Color32,
    /// The ribbon card and popovers.
    pub card: Color32,
    pub card_border: Color32,
    /// Canvas around the slide.
    pub canvas: Color32,
    pub text: Color32,
    pub text_dim: Color32,
    pub text_faint: Color32,
    pub border: Color32,
    pub separator: Color32,
    pub hover: Color32,
    pub pressed: Color32,
    pub selected: Color32,
    /// DeckCraft's accent (tabs underline, selected thumbnail, primary buttons).
    pub accent: Color32,
    pub accent_text: Color32,
    pub contextual: Color32,
    pub selection: Color32,
    pub handle_fill: Color32,
    pub handle_stroke: Color32,
    pub guide: Color32,
    pub caret: Color32,
    pub text_selection: Color32,
    pub field_bg: Color32,
    pub shadow: Color32,
}

impl Tokens {
    pub fn light() -> Self {
        Tokens {
            dark: false,
            chrome: Color32::from_rgb(0xF5, 0xF5, 0xF5),
            card: Color32::WHITE,
            card_border: Color32::from_rgb(0xE3, 0xE3, 0xE3),
            canvas: Color32::from_rgb(0xF0, 0xF0, 0xF0),
            text: Color32::from_rgb(0x24, 0x24, 0x24),
            text_dim: Color32::from_rgb(0x5C, 0x5C, 0x5C),
            text_faint: Color32::from_rgb(0x99, 0x99, 0x99),
            border: Color32::from_rgb(0xD6, 0xD6, 0xD6),
            separator: Color32::from_rgb(0xE1, 0xE1, 0xE1),
            hover: Color32::from_rgb(0xEB, 0xEB, 0xEB),
            pressed: Color32::from_rgb(0xDE, 0xDE, 0xDE),
            selected: Color32::from_rgb(0xE6, 0xE6, 0xE6),
            accent: Color32::from_rgb(0xD9, 0x5A, 0x1A),
            accent_text: Color32::WHITE,
            contextual: Color32::from_rgb(0xC2, 0x4E, 0x14),
            selection: Color32::from_rgb(0x7A, 0x7A, 0x7A),
            handle_fill: Color32::WHITE,
            handle_stroke: Color32::from_rgb(0x6E, 0x6E, 0x6E),
            guide: Color32::from_rgb(0xE8, 0x5D, 0x2A),
            caret: Color32::BLACK,
            text_selection: Color32::from_rgba_unmultiplied(0x5A, 0x8F, 0xE0, 90),
            field_bg: Color32::WHITE,
            shadow: Color32::from_black_alpha(28),
        }
    }
    pub fn dark() -> Self {
        Tokens {
            dark: true,
            chrome: Color32::from_rgb(0x26, 0x26, 0x26),
            card: Color32::from_rgb(0x33, 0x33, 0x33),
            card_border: Color32::from_rgb(0x44, 0x44, 0x44),
            canvas: Color32::from_rgb(0x1E, 0x1E, 0x1E),
            text: Color32::from_rgb(0xEE, 0xEE, 0xEE),
            text_dim: Color32::from_rgb(0xBB, 0xBB, 0xBB),
            text_faint: Color32::from_rgb(0x88, 0x88, 0x88),
            border: Color32::from_rgb(0x4A, 0x4A, 0x4A),
            separator: Color32::from_rgb(0x48, 0x48, 0x48),
            hover: Color32::from_rgb(0x40, 0x40, 0x40),
            pressed: Color32::from_rgb(0x4C, 0x4C, 0x4C),
            selected: Color32::from_rgb(0x47, 0x47, 0x47),
            accent: Color32::from_rgb(0xF2, 0x6B, 0x1D),
            accent_text: Color32::WHITE,
            contextual: Color32::from_rgb(0xF5, 0x8A, 0x4B),
            selection: Color32::from_rgb(0xAA, 0xAA, 0xAA),
            handle_fill: Color32::WHITE,
            handle_stroke: Color32::from_rgb(0x6E, 0x6E, 0x6E),
            guide: Color32::from_rgb(0xF2, 0x8A, 0x4B),
            caret: Color32::BLACK,
            text_selection: Color32::from_rgba_unmultiplied(0x5A, 0x8F, 0xE0, 90),
            field_bg: Color32::from_rgb(0x2A, 0x2A, 0x2A),
            shadow: Color32::from_black_alpha(90),
        }
    }
    pub fn for_brightness(b: Brightness) -> Self {
        match b {
            Brightness::Light => Self::light(),
            Brightness::Dark => Self::dark(),
        }
    }
    pub fn get(ctx: &egui::Context) -> Self {
        if ctx.global_style().visuals.dark_mode { Self::dark() } else { Self::light() }
    }
}

/// Apply tokens to egui's style.
pub fn apply(ctx: &egui::Context, t: &Tokens) {
    let mut v = if t.dark { Visuals::dark() } else { Visuals::light() };
    v.panel_fill = t.chrome;
    v.window_fill = t.card;
    v.extreme_bg_color = t.field_bg;
    v.faint_bg_color = t.hover;
    v.window_stroke = Stroke::new(1.0, t.card_border);
    v.window_corner_radius = CornerRadius::same(10);
    v.menu_corner_radius = CornerRadius::same(8);
    v.selection.bg_fill = t.accent.gamma_multiply(0.85);
    v.selection.stroke = Stroke::new(1.0, t.accent_text);
    v.hyperlink_color = t.accent;
    v.override_text_color = Some(t.text);
    for w in [&mut v.widgets.noninteractive, &mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
        w.corner_radius = CornerRadius::same(5);
    }
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, t.separator);
    v.widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
    v.widgets.inactive.bg_fill = t.field_bg;
    v.widgets.inactive.bg_stroke = Stroke::NONE;
    v.widgets.hovered.weak_bg_fill = t.hover;
    v.widgets.hovered.bg_fill = t.hover;
    v.widgets.hovered.bg_stroke = Stroke::NONE;
    v.widgets.active.weak_bg_fill = t.pressed;
    v.widgets.active.bg_fill = t.pressed;
    v.widgets.open.weak_bg_fill = t.pressed;
    v.window_shadow = egui::epaint::Shadow { offset: [0, 4], blur: 18, spread: 0, color: t.shadow };
    v.popup_shadow = egui::epaint::Shadow { offset: [0, 3], blur: 12, spread: 0, color: t.shadow };
    ctx.set_visuals(v);
    ctx.global_style_mut(|s| {
        s.spacing.item_spacing = egui::vec2(6.0, 4.0);
        s.spacing.button_padding = egui::vec2(6.0, 3.0);
        s.spacing.interact_size.y = 22.0;
        s.text_styles.insert(egui::TextStyle::Body, egui::FontId::proportional(13.0));
        s.text_styles.insert(egui::TextStyle::Button, egui::FontId::proportional(13.0));
        s.text_styles.insert(egui::TextStyle::Small, egui::FontId::proportional(11.0));
        s.text_styles.insert(egui::TextStyle::Heading, egui::FontId::proportional(18.0));
    });
}

/// UI fonts: Inter (from craft-fonts) when embedded, a Japanese UI face for CJK, then egui's.
pub fn install_fonts(ctx: &egui::Context) {
    let mut defs = FontDefinitions::default();
    let mut names = vec![];
    for (i, f) in deckcraft_fonts::CRAFT_FONTS.iter().enumerate() {
        let wanted = (f.family == "Inter" && (f.style == "Regular" || f.style == "SemiBold" || f.style == "Bold"))
            || (f.family == "BIZ UDPGothic" && f.style == "Regular")
            || (f.family == "Noto Sans Arabic");
        if !wanted {
            continue;
        }
        let name = format!("craft-{i}-{}-{}", f.family, f.style);
        defs.font_data.insert(name.clone(), std::sync::Arc::new(FontData::from_static(f.bytes)));
        names.push((f.family, f.style, name));
    }
    let regular: Vec<String> = names.iter().filter(|(fam, st, _)| !(*fam == "Inter" && *st != "Regular")).map(|(_, _, n)| n.clone()).collect();
    if let Some(list) = defs.families.get_mut(&FontFamily::Proportional) {
        for (k, n) in regular.iter().enumerate() {
            list.insert(k, n.clone());
        }
    }
    // A bold family for headings and selected tabs.
    let mut bold: Vec<String> = names.iter().filter(|(fam, st, _)| *fam == "Inter" && *st == "SemiBold").map(|(_, _, n)| n.clone()).collect();
    bold.extend(defs.families.get(&FontFamily::Proportional).cloned().unwrap_or_default());
    defs.families.insert(FontFamily::Name("bold".into()), bold);
    let hangul = system_hangul_face();
    apply_user_fonts(
        &mut defs,
        &[("regular", FontFamily::Proportional), ("bold", FontFamily::Name("bold".into()))],
        hangul.as_ref().map(|(p, _)| p.as_path()),
    );
    if let Some((path, index)) = hangul {
        add_hangul_fallback(&mut defs, &path, index);
    }
    ctx.set_fonts(defs);
}

/// Korean interface text (menus in 한국어, Hangul typed into dialogs): the installed Noto Sans
/// CJK KR face (or Noto Sans KR), found at runtime and never embedded. The user's interface
/// fonts may lack Hangul (Cooper BT has none), so it goes last in every family: they keep every
/// glyph they have and Hangul comes from here. `CRAFT_UI_HANGUL=0` turns it off.
fn system_hangul_face() -> Option<(std::path::PathBuf, u32)> {
    if std::env::var_os("CRAFT_UI_HANGUL").is_some_and(|v| v == "0") {
        return None;
    }
    const HINTS: &[&str] = &["notosanscjk", "notosanskr", "noto-sans-cjk", "noto_sans_cjk"];
    ["Noto Sans CJK KR", "Noto Sans KR"].iter().find_map(|fam| deckcraft_fonts::find_system_face(fam, "Regular", HINTS))
}

/// Append face `index` of the font file at `path` to every family (see [`system_hangul_face`]).
fn add_hangul_fallback(fonts: &mut FontDefinitions, path: &std::path::Path, index: u32) {
    let Ok(meta) = std::fs::metadata(path) else { return };
    if !meta.is_file() || meta.len() > 64 << 20 {
        return;
    }
    let Ok(bytes) = std::fs::read(path) else { return };
    let name = "system-hangul".to_string();
    log::info!("interface Hangul fallback: {} (face {index})", path.display());
    let mut data = FontData::from_owned(bytes);
    data.index = index;
    fonts.font_data.insert(name.clone(), std::sync::Arc::new(data));
    for family in fonts.families.values_mut() {
        family.push(name.clone());
    }
}

/// Interface faces the user chose, read at runtime from `~/.config/craft-ui-fonts/` (or
/// `$XDG_CONFIG_HOME/craft-ui-fonts/`, shared by the Crafting Apps): `<slot>.ttf` for each
/// slot, each optional (symlinks work); never embedded. `CRAFT_UI_FONTS=0` turns them off.
/// Each face goes first in its families; the existing stack stays behind it for missing glyphs.
/// `same_as_hangul`: the system Hangul face's file; a `fallback.*` that is that file is skipped
/// (it is added once, with the Korean face, by [`add_hangul_fallback`]).
fn apply_user_fonts(fonts: &mut FontDefinitions, slots: &[(&str, FontFamily)], same_as_hangul: Option<&std::path::Path>) {
    if std::env::var_os("CRAFT_UI_FONTS").is_some_and(|v| v == "0") {
        return;
    }
    let Some(base) = std::env::var_os("XDG_CONFIG_HOME")
        .map(std::path::PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| std::path::Path::new(&h).join(".config")))
    else {
        return;
    };
    let dir = base.join("craft-ui-fonts");
    for (slot, family) in slots {
        let path = dir.join(format!("{slot}.ttf"));
        let Ok(meta) = std::fs::metadata(&path) else { continue };
        if !meta.is_file() || meta.len() > 32 << 20 {
            continue;
        }
        let Ok(bytes) = std::fs::read(&path) else { continue };
        let name = format!("user-{slot}");
        if !fonts.font_data.contains_key(&name) {
            log::info!("interface font {slot}: {}", path.display());
            fonts.font_data.insert(name.clone(), std::sync::Arc::new(FontData::from_owned(bytes)));
        }
        fonts.families.entry(family.clone()).or_default().insert(0, name);
    }
    // `fallback.{ttf,otf,ttc}`: last in every family, for scripts the faces above lack
    // (e.g. Hangul; a .ttc uses its first face).
    for ext in ["ttf", "otf", "ttc"] {
        let path = dir.join(format!("fallback.{ext}"));
        let Ok(meta) = std::fs::metadata(&path) else { continue };
        if !meta.is_file() || meta.len() > 32 << 20 {
            continue;
        }
        if let Some(h) = same_as_hangul
            && std::fs::canonicalize(&path).ok() == std::fs::canonicalize(h).ok()
        {
            break;
        }
        let Ok(bytes) = std::fs::read(&path) else { continue };
        let name = "user-fallback".to_string();
        log::info!("interface fallback font: {}", path.display());
        fonts.font_data.insert(name.clone(), std::sync::Arc::new(FontData::from_owned(bytes)));
        for family in fonts.families.values_mut() {
            family.push(name.clone());
        }
        break;
    }
}

pub fn bold(size: f32) -> egui::FontId {
    egui::FontId::new(size, FontFamily::Name("bold".into()))
}

pub fn font(size: f32) -> egui::FontId {
    egui::FontId::proportional(size)
}

pub fn to_color32(c: deckcraft_color::Rgba) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r, c.g, c.b, c.a)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// With Noto Sans CJK KR installed, every interface family draws Hangul (after the user's
    /// faces, which may lack it).
    #[test]
    fn interface_families_draw_hangul_when_a_korean_face_is_installed() {
        let Some((path, index)) = system_hangul_face() else {
            eprintln!("no Noto Sans CJK KR / Noto Sans KR installed: nothing to check");
            return;
        };
        eprintln!("Hangul face: {} #{index}", path.display());
        let ctx = egui::Context::default();
        install_fonts(&ctx);
        let _ = ctx.run_ui(egui::RawInput::default(), |_| {});
        for f in [font(13.0), bold(13.0)] {
            assert!(ctx.fonts_mut(|fonts| fonts.has_glyphs(&f, "파일 홈 삽입 한글")), "{f:?}");
        }
    }
}
