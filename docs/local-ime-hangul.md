# Local: Korean (Hangul) IME input on the slide — manual

Status (2026-12-02): **works**, user-confirmed on the live desktop (X11 + fcitx5 5.1.7 hangul).
Branch `local/ime-hangul` (from `a66053f`), **not committed yet**. Failure history and diagnostics:
[local-ime-hangul-troubleshooting.md](local-ime-hangul-troubleshooting.md) — read it only when
something breaks.

## What the user sees
Double-click a text box (or select one shape) and type Hangul: every composition step appears in the
box at once, like a terminal: `ㅎ → 하 → 한 → 한ㄱ → 한그 → 한글`. Undo history holds only committed
text.

## Three parts are required (all three)
| # | Part | Where | Without it |
|---|---|---|---|
| 1 | DeckCraft asks for an IME and types IME events | `crates/ui-egui/src/canvas.rs` `ime()`, `ime_anchor()`; `crates/ui-egui/src/lib.rs` `keyboard()` `Event::Ime` arms, `ime_restore()`, `ime_type()`, `ImeBase` | 한영키 does nothing in DeckCraft (IME never enabled for the slide) |
| 2 | winit patch: a preedit update without a preceding PreeditStart starts a composition | `vendor/winit-0.30.13/src/platform_impl/linux/x11/event_processor.rs` (comment "DeckCraft patch"), wired by `[patch.crates-io]` at the end of `Cargo.toml` | only the 1st syllable composes inline; later syllables appear one syllable late |
| 3 | fcitx5 XIM on-the-spot | `/home/hcp/.config/fcitx5/conf/xim.conf` = `UseOnTheSpot=True`, then `fcitx5 -r -d` | fcitx5 draws the composition in its own small window next to the caret; the box gets committed syllables only |

Optional: `~/.config/craft-ui-fonts/fallback.ttc -> /usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc`
(read by `apply_user_fonts` in `crates/ui-egui/src/theme.rs`) gives the egui interface (dialogs,
labels) Hangul glyphs. Slide text is rendered by DeckCraft's own font database and does not need it.

## How part 1 works
- egui-winit enables the platform IME only when the frame's `platform_output.ime` is `Some`
  (`egui-winit-0.36.2/src/lib.rs:1138,1153`). egui fills it only for its own `TextEdit`; slide text is
  DeckCraft's own editor, so `ime()` sets it every frame while slide text can be typed (editing, or
  exactly one shape selected — the same condition as `Event::Text`), unless an egui widget has focus,
  a modal dialog or the palette is open.
- `IMEOutput.rect` is the caret, not the shape box: egui-winit passes `rect` to
  `set_ime_cursor_area` (`egui-winit` lib.rs:1171), which is where an IME window is placed.
- Preedit: on the first preedit the document, selection, undo length and redo stack are saved
  (`ImeBase`). Every later preedit and the commit first restore that snapshot, then type the new text
  with `Session::type_text`. Empty preedit = cancelled → restore, forget snapshot. If typing moves
  elsewhere mid-composition, what is in the box is kept.
- `DECKCRAFT_IME_LOG=1` prints every `Event::Ime` / `Event::Text` to stderr (diagnostics only).

## Build, install, switch
```
cd /home/hcp/deckcraft && PKG_CONFIG_PATH=/home/hcp/.local/opt/alsa-shim/lib/pkgconfig cargo build --release -p deckcraft
```
Installed binaries never overwrite each other (`cp --update=none`, new dated name). Current one:
`/home/hcp/apps/deckcraft/deckcraft-cooper-ime-hangul-onthespot-20261202` (sha256 prefix
`c9d6fa21ffac12b497c3`). Launchers (`/home/hcp/.local/share/applications/ai.storyteller.deckcraft.desktop`,
`/home/hcp/Desktop/ai.storyteller.deckcraft.desktop`) were switched to this binary by the user at
2026-12-02 18:58 KST (backups `*.bak-before-ime-20261202` hold the previous `deckcraft-cooper-pptx-fix-20261021`
line). Switch command used (for the next binary, change both names):
```
cp --update=none /home/hcp/.local/share/applications/ai.storyteller.deckcraft.desktop /home/hcp/.local/share/applications/ai.storyteller.deckcraft.desktop.bak-before-ime-20261202 && sed -i 's|^Exec=/home/hcp/apps/deckcraft/deckcraft-cooper-pptx-fix-20261021 %F$|Exec=/home/hcp/apps/deckcraft/deckcraft-cooper-ime-hangul-onthespot-20261202 %F|' /home/hcp/.local/share/applications/ai.storyteller.deckcraft.desktop
cp --update=none /home/hcp/Desktop/ai.storyteller.deckcraft.desktop /home/hcp/Desktop/ai.storyteller.deckcraft.desktop.bak-before-ime-20261202 && sed -i 's|^Exec=/home/hcp/apps/deckcraft/deckcraft-cooper-pptx-fix-20261021 %F$|Exec=/home/hcp/apps/deckcraft/deckcraft-cooper-ime-hangul-onthespot-20261202 %F|' /home/hcp/Desktop/ai.storyteller.deckcraft.desktop
grep -n '^Exec=' /home/hcp/.local/share/applications/ai.storyteller.deckcraft.desktop /home/hcp/Desktop/ai.storyteller.deckcraft.desktop
```
Lesson from October: a fixed binary is useless until the launcher's `Exec=` points at it — always
check `grep -n '^Exec='` after installing.

## Test
1. Unit (synthetic egui events; proves part 1 only):
   `PKG_CONFIG_PATH=/home/hcp/.local/opt/alsa-shim/lib/pkgconfig cargo test --release -p deckcraft-ui-egui --lib`
   → 15 passed; IME test `ime_is_requested_only_while_slide_text_can_be_typed_and_commits_are_typed`.
   Use `--release`: the debug `target/` was removed to free disk (20 GiB) and rebuilding it costs that again.
2. End-to-end with real fcitx5 (proves parts 1–3) on an isolated display, never `:0`:
   ```
   bash /home/hcp/codex/sysops_logs/261021_claude_deckcraft_pptx_open_sniff_fix/tmp/start_xvfb.sh
   XIM_CONF='UseOnTheSpot=True' timeout 120 bash /home/hcp/codex/sysops_logs/261202_claude_deckcraft_ime_hangul/tmp/e2e.sh /home/hcp/deckcraft/target/release/deckcraft mytag 2>/dev/null | grep '^after'
   ```
   Expected: `ㅎ 하 한 한ㄱ 한그 한글`, then `한글 ` after space. Screenshots land in
   `/home/hcp/codex/sysops_logs/261202_claude_deckcraft_ime_hangul/shots/mytag_<n>.png`, GUI log with
   `ime-log` lines in `.../logs/gui_mytag.log`. The harness runs fcitx5 in its own dbus session and
   config copy, so the user's fcitx5 is untouched. Clean up only processes whose environ has
   `DISPLAY=:98` (`/home/hcp/codex/sysops_logs/261021_claude_deckcraft_pptx_open_sniff_fix/tmp/cleanup98.sh`).

## Before committing
- `cargo xtask ci` stops at fmt on files this work did not touch (`crates/ui-egui/examples/click_probe.rs`,
  `crates/ui-egui/src/theme.rs` `apply_user_fonts` header) — pre-existing, recorded in
  `/home/hcp/codex/sysops_logs/261021_claude_deckcraft_pptx_open_sniff_fix/REPORT.md` §0.3.
- `vendor/winit-0.30.13` is an unmodified copy of crates.io winit 0.30.13 (Apache-2.0) except the one
  hunk in `/home/hcp/codex/sysops_logs/261202_claude_deckcraft_ime_hangul/winit_patch.diff`. It
  produces one `unreachable pattern` warning (the `_ => continue` arm). Repo rule `unsafe_code = "forbid"`
  covers DeckCraft crates, not dependencies.
- Commit only when the user asks (they have not yet).
