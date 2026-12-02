//! Interface languages (Local: English and 한국어). Strings in code stay English and are the lookup
//! keys; a per-language catalog maps them to display text at draw time. Command ids, ribbon tab
//! keys, dialog ids, the control channel, the CLI and MCP never see translated text, so agents,
//! scripts and tests are unaffected. A string without a translation is shown in English.
//!
//! Catalog format (same as storytold/craft-i18n `locales/<lang>/*.tsv`, Apache-2.0 OR MIT):
//! `context <TAB> English <TAB> translation`, `#` comments, `\n` `\t` `\\` escapes; an empty
//! context is a plain string, `@id` keys a command id, `@msg` a status message, `@plural` is
//! not used here. Korean looks in `ko/local.tsv` (DeckCraft-local additions) first, then the
//! upstream `ko/deckcraft.tsv` and `ko/common.tsv` (craft-i18n 967f9b2a, copied verbatim).
//!
//! Lookup: [`t`] (plain string, current language), [`t_ctx`] (with a disambiguating context),
//! [`t_cmd`] (a command label: `@id` row first, then the plain label), [`fmt`] for `{name}`
//! placeholders after [`t`].

use std::collections::HashMap;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU8, Ordering};

/// A language the interface can be drawn in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lang {
    En,
    Ko,
}

impl Lang {
    pub const ALL: [Lang; 2] = [Lang::En, Lang::Ko];

    /// BCP 47 code; also the `interfaceLanguage` preference value.
    pub fn code(self) -> &'static str {
        match self {
            Lang::En => "en",
            Lang::Ko => "ko",
        }
    }

    /// The language's name in itself (Preferences dropdown).
    pub fn name(self) -> &'static str {
        match self {
            Lang::En => "English",
            Lang::Ko => "한국어",
        }
    }

    pub fn from_code(code: &str) -> Option<Lang> {
        Lang::ALL.into_iter().find(|l| l.code().eq_ignore_ascii_case(code))
    }

    /// The `interfaceLanguage` preference: a code, or `auto` (or anything unknown) for the
    /// system locale.
    pub fn from_pref(pref: &str) -> Lang {
        Lang::from_code(pref).unwrap_or_else(system_lang)
    }

    fn catalogs(self) -> &'static [Catalog] {
        static KO: OnceLock<Vec<Catalog>> = OnceLock::new();
        match self {
            Lang::En => &[],
            Lang::Ko => KO.get_or_init(|| {
                [include_str!("ko/local.tsv"), include_str!("ko/deckcraft.tsv"), include_str!("ko/common.tsv")]
                    .into_iter()
                    .map(Catalog::parse)
                    .collect()
            }),
        }
    }
}

/// One parsed catalog file.
#[derive(Default)]
pub(crate) struct Catalog {
    plain: HashMap<String, String>,
    /// `context \u{1} source`
    contextual: HashMap<String, String>,
    ids: HashMap<String, String>,
    messages: HashMap<String, String>,
}

fn unescape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut it = s.chars();
    while let Some(c) = it.next() {
        if c == '\\' {
            match it.next() {
                Some('n') => out.push('\n'),
                Some('t') => out.push('\t'),
                Some('\\') => out.push('\\'),
                Some(o) => {
                    out.push('\\');
                    out.push(o);
                }
                None => out.push('\\'),
            }
        } else {
            out.push(c);
        }
    }
    out
}

impl Catalog {
    pub(crate) fn parse(src: &str) -> Catalog {
        let mut c = Catalog::default();
        for line in src.lines() {
            if line.trim().is_empty() || line.starts_with('#') {
                continue;
            }
            let mut cols = line.splitn(3, '\t');
            let (Some(ctx), Some(source), Some(tr)) = (cols.next(), cols.next(), cols.next()) else { continue };
            let (source, tr) = (unescape(source), unescape(tr));
            if source.is_empty() || tr.is_empty() {
                continue;
            }
            let map = match ctx {
                "" => &mut c.plain,
                "@id" => &mut c.ids,
                "@msg" => &mut c.messages,
                "@plural" => continue,
                other => {
                    c.contextual.entry(format!("{other}\u{1}{source}")).or_insert(tr);
                    continue;
                }
            };
            // The first row for a key wins (a later duplicate is a catalog mistake).
            map.entry(source).or_insert(tr);
        }
        c
    }

    pub(crate) fn plain_len(&self) -> usize {
        self.plain.len()
    }
}

/// Candidate codes for a locale tag (`ko_KR.UTF-8` → `ko-kr`, `ko`).
fn candidates(tag: &str) -> Vec<String> {
    let base = tag.split(['.', '@']).next().unwrap_or("").replace('_', "-").to_ascii_lowercase();
    let parts: Vec<&str> = base.split('-').filter(|p| !p.is_empty()).collect();
    (1..=parts.len()).rev().map(|n| parts[..n].join("-")).collect()
}

/// The language for a locale tag (`ko_KR.UTF-8`, `en-US`); `None` if not offered. `C`/`POSIX`
/// mean English.
pub fn lang_from_tag(tag: &str) -> Option<Lang> {
    let c = candidates(tag);
    if matches!(c.first().map(String::as_str), Some("c" | "posix")) {
        return Some(Lang::En);
    }
    c.iter().find_map(|c| Lang::from_code(c))
}

/// The system language: `DECKCRAFT_LOCALE`, then `LC_ALL`, `LC_MESSAGES`, `LANG`, `LANGUAGE`
/// (the first that names an offered language); English otherwise. Always English in unit tests,
/// which drive the interface by its English labels.
pub fn system_lang() -> Lang {
    static SYSTEM: OnceLock<Lang> = OnceLock::new();
    if cfg!(test) {
        return Lang::En;
    }
    *SYSTEM.get_or_init(|| {
        for var in ["DECKCRAFT_LOCALE", "LC_ALL", "LC_MESSAGES", "LANG", "LANGUAGE"] {
            let Some(v) = std::env::var(var).ok().filter(|v| !v.is_empty()) else { continue };
            if let Some(l) = v.split(':').find_map(lang_from_tag) {
                return l;
            }
        }
        Lang::En
    })
}

static CURRENT: AtomicU8 = AtomicU8::new(0);

/// Set the language the interface is drawn in (the app calls it every frame from the preference).
pub fn set_current(lang: Lang) {
    CURRENT.store(lang as u8, Ordering::Relaxed);
}

/// The language the interface is drawn in.
pub fn current() -> Lang {
    if CURRENT.load(Ordering::Relaxed) == Lang::Ko as u8 { Lang::Ko } else { Lang::En }
}

/// `s` in `lang` (unchanged when there is no entry).
pub fn tr(lang: Lang, s: &str) -> &str {
    lang.catalogs().iter().find_map(|c| c.plain.get(s)).map_or(s, String::as_str)
}

/// Does `lang` translate the plain string `s`?
pub fn has(lang: Lang, s: &str) -> bool {
    lang.catalogs().iter().any(|c| c.plain.contains_key(s))
}

/// A plain interface string in the current language.
pub fn t(s: &str) -> &str {
    tr(current(), s)
}

/// A label in the current language, tolerant of layout in the English key: a two-line ribbon
/// label (`"New\nSlide"`) also matches the one-line row (`New Slide`), and padding spaces
/// (`"  Present  "`) are kept around the translation of the trimmed text.
pub fn t_label(s: &str) -> std::borrow::Cow<'_, str> {
    use std::borrow::Cow;
    let lang = current();
    if lang == Lang::En || has(lang, s) {
        return Cow::Borrowed(tr(lang, s));
    }
    let trimmed = s.trim();
    if trimmed.len() != s.len() && has(lang, trimmed) {
        let lead = &s[..s.len() - s.trim_start().len()];
        let tail = &s[s.trim_end().len()..];
        return Cow::Owned(format!("{lead}{}{tail}", tr(lang, trimmed)));
    }
    if s.contains('\n') {
        let one = s.replace('\n', " ");
        if has(lang, &one) {
            return Cow::Owned(tr(lang, &one).to_string());
        }
    }
    Cow::Borrowed(s)
}

/// Like [`t`] for an English word that needs a context to tell two meanings apart; falls back
/// to the plain entry.
pub fn t_ctx<'a>(context: &str, s: &'a str) -> &'a str {
    let lang = current();
    let key = format!("{context}\u{1}{s}");
    lang.catalogs().iter().find_map(|c| c.contextual.get(&key)).map_or_else(|| tr(lang, s), String::as_str)
}

/// A command's label: the `@id` row for the command id first, then the plain label.
pub fn t_cmd<'a>(id: &str, label: &'a str) -> &'a str {
    let lang = current();
    lang.catalogs().iter().find_map(|c| c.ids.get(id)).map_or_else(|| tr(lang, label), String::as_str)
}

/// A status or error message: a whole-message `@msg` row, else a plain row, else unchanged.
pub fn t_msg(s: &str) -> String {
    let lang = current();
    lang.catalogs().iter().find_map(|c| c.messages.get(s).or_else(|| c.plain.get(s))).cloned().unwrap_or_else(|| s.to_string())
}

/// Fill `{name}` placeholders (after [`t`], so translators can move them).
pub fn fmt(template: &str, args: &[(&str, &str)]) -> String {
    let mut out = template.to_string();
    for (k, v) in args {
        out = out.replace(&format!("{{{k}}}"), v);
    }
    out
}

/// Every catalog's plain-row count for `lang` (local first), for reports and tests.
pub fn catalog_sizes(lang: Lang) -> Vec<usize> {
    lang.catalogs().iter().map(Catalog::plain_len).collect()
}

#[cfg(test)]
mod tests;
