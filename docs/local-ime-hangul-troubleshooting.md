# Local: Hangul IME — troubleshooting and failure history

Reference only. Read when Hangul input misbehaves or before changing the IME code. The working setup
is in [local-ime-hangul.md](local-ime-hangul.md). Raw evidence (diffs, logs, screenshots):
`/home/hcp/codex/sysops_logs/261202_claude_deckcraft_ime_hangul/` (REPORT.md has the timeline).

## Symptom → cause → check
| Symptom | Cause found | Check |
|---|---|---|
| 한영키 does nothing in DeckCraft, works in other apps | IME never enabled: `platform_output.ime` is `None` (old binary, or an egui widget/modal holds focus, or not editing and ≠1 shape selected) | binary in use: `tr '\0' '\n' < /proc/$(pgrep -n -f deckcraft-cooper)/cmdline`; env: `tr '\0' '\n' < /proc/$(pgrep -n -f deckcraft-cooper)/environ \| grep -E 'XMODIFIERS\|IM_MODULE'` (expect `XMODIFIERS=@im=fcitx`) |
| Composition appears in a small separate box near the caret; box gets text one syllable late | fcitx5 XIM over-the-spot (default). `UseOnTheSpot` not set or fcitx5 not restarted | `cat /home/hcp/.config/fcitx5/conf/xim.conf` → `UseOnTheSpot=True`; `fcitx5 -r -d` |
| Small box appears at the shape's top-left, not the caret | `IMEOutput.rect` set to the shape box (egui-winit places the IME window at `rect`) | `ime()` in `crates/ui-egui/src/canvas.rs` must pass `rect: cursor_rect` |
| 1st syllable composes inline, later syllables late | unpatched winit drops preedit updates after PreeditDone | `grep -n 'DeckCraft patch' /home/hcp/deckcraft/vendor/winit-0.30.13/src/platform_impl/linux/x11/event_processor.rs`; `cargo build` output must show `Compiling winit v0.30.13 (/home/hcp/deckcraft/vendor/...)` |
| Preedit/commit order unclear | — | run with `DECKCRAFT_IME_LOG=1`; stderr lines `ime-log Ime(Preedit{..})`, `ime-log Ime(Commit(..))` |
| Hangul shows as boxes in dialogs/labels (not slide) | interface fonts (Cooper, Inter, BIZ UDPGothic) lack Hangul | `ls -l ~/.config/craft-ui-fonts/fallback.ttc` |
| Saved .pptx opens as broken zip elsewhere (Oct 2026) | launcher ran a pre-fix binary that saved `.deckcraft` (native zip) by default | `grep -n '^Exec=' /home/hcp/.local/share/applications/ai.storyteller.deckcraft.desktop /home/hcp/Desktop/ai.storyteller.deckcraft.desktop` |

## Failure history (what was tried, why it did not work)
1. **2026-10-21, pptx saved as zip.** Fixes `4807d64` (save as pptx by default) and `218b219` (open pptx
   whose `[Content_Types].xml` is not first) were built into `deckcraft-cooper-pptx-fix-20261021`, but
   the launcher switch script was never run, so the user kept the 2026-10-13 binary until 2026-12-02.
   Evidence: `/home/hcp/codex/sysops_logs/261021_claude_deckcraft_pptx_save_test/REPORT.md`,
   `/home/hcp/codex/sysops_logs/261021_claude_deckcraft_pptx_open_sniff_fix/REPORT.md`.
2. **v1 `deckcraft-cooper-ime-hangul-20261202`: IME request + commit typing + preedit overlay drawn by
   DeckCraft.** 한영키 started working (user-confirmed). But typing looked one syllable late.
   Root cause found later: with fcitx5's default XIM style no `Preedit` event ever reaches the app, so
   the overlay never drew; only commits arrived.
3. **v2 `deckcraft-cooper-ime-hangul-inline-20261202`: preedit typed into the box (snapshot/restore).**
   Passed unit tests with synthetic `Event::Ime`, handed over **without a real-IME test** — the user saw
   no change. Lesson: synthetic egui events prove only DeckCraft's handling; the fcitx5 → XIM → winit
   path must be tested with the E2E harness. Real-IME results (`g k s r m f`):
   default config `'' '' '' 한 한 한`; with `UseOnTheSpot=True` `ㅎ 하 한 한 한 한`.
   `DECKCRAFT_IME_LOG` showed `Preedit("") Commit("한")` and then no preedit for `ㄱ/그/글` →
   winit 0.30.13 `event_processor.rs:112` `ImeEvent::Update(..) if self.is_composing` drops them,
   because fcitx5 sends PreeditDone + commit and then draws the next syllable without PreeditStart.
4. **v3 `deckcraft-cooper-ime-hangul-onthespot-20261202`** (current): winit patch + caret as
   `IMEOutput.rect` + `UseOnTheSpot=True` → `ㅎ 하 한 한ㄱ 한그 한글`; user confirmed on `:0`.

## Not verified
- Wayland session, IBus, or IME engines other than fcitx5 hangul.
- Table cells and notes: the caret anchor falls back to the shape box; inline composition there was
  not E2E-tested.
- wasm build (`cargo xtask wasm` fails before and after: `wasm32-unknown-unknown` target not installed).
