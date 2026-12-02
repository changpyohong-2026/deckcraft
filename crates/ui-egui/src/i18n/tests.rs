use super::*;

#[test]
fn catalogs_parse_and_look_up() {
    let c = Catalog::parse("# c\n\tFile\t파일\n@id\tfile.new\t새로 만들기\nctx\tLayout\t레이아웃\n\tA\\nB\t가\\n나\n");
    assert_eq!(c.plain.get("File").map(String::as_str), Some("파일"));
    assert_eq!(c.plain.get("A\nB").map(String::as_str), Some("가\n나"));
    assert_eq!(c.ids.get("file.new").map(String::as_str), Some("새로 만들기"));
    assert!(c.contextual.contains_key("ctx\u{1}Layout"));
    assert_eq!(tr(Lang::En, "File"), "File");
    assert_eq!(tr(Lang::Ko, "No such string, ever"), "No such string, ever");
    assert!(catalog_sizes(Lang::Ko).iter().skip(1).all(|n| *n > 0), "{:?}", catalog_sizes(Lang::Ko));
}

#[test]
fn locale_tags_resolve() {
    assert_eq!(lang_from_tag("ko_KR.UTF-8"), Some(Lang::Ko));
    assert_eq!(lang_from_tag("ko"), Some(Lang::Ko));
    assert_eq!(lang_from_tag("en_US.UTF-8"), Some(Lang::En));
    assert_eq!(lang_from_tag("C"), Some(Lang::En));
    assert_eq!(lang_from_tag("de_DE"), None);
    assert_eq!(Lang::from_pref("ko"), Lang::Ko);
    assert_eq!(Lang::from_pref("en"), Lang::En);
    // `auto` follows the system, which is English under test.
    assert_eq!(Lang::from_pref("auto"), Lang::En);
}

/// Placeholders survive translation in every Korean row.
#[test]
fn korean_rows_keep_placeholders() {
    for src in [include_str!("ko/local.tsv"), include_str!("ko/deckcraft.tsv"), include_str!("ko/common.tsv")] {
        for line in src.lines().filter(|l| !l.starts_with('#') && !l.trim().is_empty()) {
            let cols: Vec<&str> = line.splitn(3, '\t').collect();
            assert_eq!(cols.len(), 3, "{line:?}");
            let holes = |s: &str| {
                let mut v: Vec<String> = s.split('{').skip(1).filter_map(|p| p.split_once('}').map(|(a, _)| a.to_string())).collect();
                v.sort();
                v
            };
            if cols[0] != "@plural" {
                assert_eq!(holes(cols[1]), holes(cols[2]), "{line:?}");
            }
        }
    }
}

/// Every menu, UI-command and engine-command label has a Korean entry (`@id` or plain); the
/// test prints the ones that don't (only the allowed English names may be left).
#[test]
fn korean_covers_menus_and_command_labels() {
    let ko = |id: &str, label: &str| {
        Lang::Ko.catalogs().iter().any(|c| c.ids.contains_key(id)) || has(Lang::Ko, label) || has(Lang::Ko, &label.replace('\n', " "))
    };
    // Names kept in English on purpose.
    let keep = ["DeckCraft", "About DeckCraft", "WordArt", "SmartArt"];
    let mut missing = Vec::new();
    for (menu, items) in crate::menus::menu_tree() {
        if !has(Lang::Ko, menu) {
            missing.push(format!("menu {menu}"));
        }
        for (label, id) in items {
            if label != "-" && !keep.contains(&label) && !ko(id, label) {
                missing.push(format!("{id} {label}"));
            }
        }
    }
    for c in crate::UI_COMMANDS {
        if !keep.contains(&c.1) && !ko(c.0, c.1) {
            missing.push(format!("{} {}", c.0, c.1));
        }
    }
    let s = deckcraft_engine::Session::with_new();
    let cmds = s.commands();
    for c in &cmds {
        if !keep.contains(&c.label) && !ko(c.id, c.label) {
            missing.push(format!("{} {}", c.id, c.label));
        }
    }
    eprintln!("engine commands: {}, UI commands: {}, missing Korean: {missing:?}", cmds.len(), crate::UI_COMMANDS.len());
    assert!(missing.is_empty(), "{missing:?}");
}

/// The language preference is saved in `ui.json` as `interfaceLanguage`; older files without it
/// read as `auto`.
#[test]
fn interface_language_preference_round_trips() {
    let old: crate::UiState = serde_json::from_str("{}").unwrap();
    assert_eq!(old.interface_language, "auto");
    let mut ui = crate::UiState::default();
    ui.interface_language = "ko".into();
    let v = serde_json::to_value(&ui).unwrap();
    assert_eq!(v["interfaceLanguage"], "ko");
    let back: crate::UiState = serde_json::from_value(v).unwrap();
    assert_eq!(Lang::from_pref(&back.interface_language), Lang::Ko);
}
