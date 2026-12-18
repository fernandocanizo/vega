# Configurable TUI Symbols Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Every symbol the TUI draws comes from one symbol set that `config.toml` can change and that falls back to ASCII when the terminal cannot draw non-ASCII.

**Architecture:** `vega-core` parses a `[tui]` table into plain data. A new `tui/symbols.rs` in the binary turns that data plus the detected mode into a `Symbols` value, built once at startup and stored in `App`. Drawing code reads symbols from `App`; static hint and help templates are translated through `Symbols::text`.

**Tech Stack:** Rust 2021, ratatui 0.30.2, serde + toml, unicode-width 0.2 (already in `Cargo.lock`), anyhow in the binary.

**Spec:** `docs/superpowers/specs/2026-12-18-tui-symbols-design.md`. Read it first: the symbol table there (key, Unicode, ASCII) is the source of every value below.

## Global Constraints

- Project rules are in `AGENTS.md`. `just check` must pass at the end of every task.
- Do not run `git commit`. At the end of each task overwrite `commit-msg.txt` with the message given in the task; the maintainer commits with `git commit -F commit-msg.txt` before the next task starts.
- Commit subjects: `tag: imperative summary`, at most 72 characters, no plan or task references.
- No `unwrap`/`expect` outside tests.
- A symbol is exactly one `char` whose display width is 1 and that is not a control character. This is narrower than the spec's "one cell" (it rejects combining sequences) because `clip` and `field_text` in `tui/ui.rs` count `char`s, not cells.
- Config keys are snake_case. Values: `charset` is `auto | unicode | ascii`, default `auto`; `borders` is `plain | rounded | double | thick | ascii`, default `plain`.
- With no `[tui]` table and a UTF-8 terminal the screen must not change, except the running-text ellipsis in Task 4.
- Vega never rewrites text that is not its own: server responses, variable values, typed text, error messages from the server.
- The CLI prints warnings to stderr only; this work adds no CLI output.
- Tests never use the real network or the real environment: detection takes its inputs as arguments.

## Review Focus

Inputs the spec implies that are easy to miss. Each has a test in the task named.

1. `selected = ""` and `selected = "ab"`: the TUI refuses to start and the message names `selected` (Task 2).
2. A wide or combining value (`"你"`, `"e\u{301}"`): same refusal (Task 2).
3. `LC_ALL=""` with `LANG=en_US.UTF-8`: an empty variable is skipped, so the mode is Unicode; `LC_ALL=C` with `LANG=en_US.UTF-8` is ASCII (Task 2).
4. A server response or variable value that contains `·` or `→` in ASCII mode: drawn unchanged (Task 4).
5. `charset = "unicode"` with `TERM=linux`, and `charset = "ascii"` with a non-ASCII configured symbol next to an ASCII one: forced mode wins; only the ASCII override is used (Task 2).

---

## File Structure

- `crates/vega-core/src/config.rs` (modify): `TuiConfig`, `Charset`, `BorderStyle`, `SymbolOverrides`; `FileConfig.tui`.
- `crates/vega/src/tui/symbols.rs` (create): `Symbols`, `Mode`, `detect`, `resolve`. Fields are added task by task, each with its first use, so no commit has dead code.
- `crates/vega/src/tui/mod.rs` (modify): `pub mod symbols;`, `Startup.symbols`.
- `crates/vega/src/main.rs` (modify): always load `config.toml` for the TUI; build `Symbols`.
- `crates/vega/src/tui/app.rs`, `ui.rs`, `connection.rs` (modify): read symbols from the set.
- `crates/vega/Cargo.toml` (modify): `unicode-width = "0.2"`.
- `README.md` (modify): configuration section.

---

### Task 1: The `[tui]` table in `vega-core`

**Files:**
- Modify: `crates/vega-core/src/config.rs` (`FileConfig` at line 17, tests at the end)

**Interfaces:**
- Produces, all `pub` in `vega_core::config`:
  - `enum Charset { Auto, Unicode, Ascii }`: `Debug, Clone, Copy, PartialEq, Eq, Default (Auto), Deserialize`, `#[serde(rename_all = "lowercase")]`.
  - `enum BorderStyle { Plain, Rounded, Double, Thick, Ascii }`: same derives, default `Plain`.
  - `struct SymbolOverrides`: `Debug, Clone, Default, PartialEq, Eq, Deserialize`, `#[serde(deny_unknown_fields)]`, one `pub <key>: Option<String>` per key of the spec table, in the table's order: `selected, unselected, required, bullet, fold_closed, fold_open, recursive, radio_on, radio_off, mask, cursor, truncated, separator, quote_open, quote_close, points_at, key_up, key_down, key_left, key_right`.
  - `struct TuiConfig { pub charset: Charset, pub borders: BorderStyle, pub symbols: SymbolOverrides }`: same derives as `SymbolOverrides`, `deny_unknown_fields`, every field `#[serde(default)]`.
  - `FileConfig.tui: TuiConfig` with `#[serde(default)]`.

- [ ] **Step 1: Write the failing tests** in `config.rs` `mod tests`, using the existing tempdir pattern of `config_file_uri_is_read`:

```rust
fn load(text: &str) -> Result<FileConfig, ConfigError> {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("config.toml"), text).unwrap();
    load_file_config(dir.path())
}

#[test]
fn a_config_without_a_tui_table_has_the_defaults() {
    let file = load("uri = \"https://x/graphql\"\n").unwrap();
    assert_eq!(file.tui, TuiConfig::default());
    assert_eq!(file.tui.charset, Charset::Auto);
    assert_eq!(file.tui.borders, BorderStyle::Plain);
}

#[test]
fn the_tui_table_is_read() {
    let file = load(
        "[tui]\ncharset = \"ascii\"\nborders = \"rounded\"\n\n[tui.symbols]\nselected = \"■\"\nkey_right = \">\"\n",
    )
    .unwrap();
    assert_eq!(file.tui.charset, Charset::Ascii);
    assert_eq!(file.tui.borders, BorderStyle::Rounded);
    assert_eq!(file.tui.symbols.selected.as_deref(), Some("■"));
    assert_eq!(file.tui.symbols.key_right.as_deref(), Some(">"));
    assert_eq!(file.tui.symbols.unselected, None);
}

#[test]
fn unknown_tui_keys_and_values_are_parse_errors_that_list_the_valid_ones() {
    for (text, valid) in [
        ("[tui]\ncolour = \"x\"\n", "charset"),
        ("[tui.symbols]\nselectd = \"x\"\n", "selected"),
        ("[tui]\ncharset = \"utf8\"\n", "unicode"),
        ("[tui]\nborders = \"dotted\"\n", "rounded"),
    ] {
        let error = load(text).unwrap_err();
        assert!(matches!(error, ConfigError::Parse { .. }), "{text}");
        assert!(error.to_string().contains(valid), "{error}");
    }
}
```

If `ConfigError::Parse`'s `Display` does not include the `toml` source message, the last assertion fails: then include the source in that variant's message (it holds no secret; `config.toml` has none).

- [ ] **Step 2: Run** `cargo test -p vega-core config::tests` — expected: compile failure, `TuiConfig` not found.
- [ ] **Step 3: Implement** the types above. Serde's `deny_unknown_fields` and unit-variant errors already list the valid names.
- [ ] **Step 4: Run** `just check` — expected: pass.
- [ ] **Step 5:** Also add a `[tui]` table to the input of `saving_keeps_comments_and_other_entries` in `crates/vega-core/src/profile.rs:349` and assert it is still in the file text after the two saves. Run `just check`.
- [ ] **Step 6: Commit message** in `commit-msg.txt`: `feat: read a [tui] table from config.toml`

---

### Task 2: The symbol set, the mode, and the tree markers

**Files:**
- Create: `crates/vega/src/tui/symbols.rs`
- Modify: `crates/vega/Cargo.toml`, `crates/vega/src/tui/mod.rs` (`Startup` at line 51, `run` at line 59), `crates/vega/src/main.rs` (line 77, `start_tui` at line 190), `crates/vega/src/tui/app.rs` (`App` at line 330), `crates/vega/src/tui/ui.rs` (`tree_item` at line 772)

**Interfaces:**
- Consumes: `vega_core::config::{TuiConfig, Charset, SymbolOverrides}`.
- Produces, in `crate::tui::symbols`:
  - `#[derive(Debug, Clone, PartialEq, Eq)] pub struct Symbols` with `pub` `char` fields. This task adds `selected, unselected, required, bullet, fold_closed, fold_open, recursive`. Later tasks add the rest.
  - `impl Symbols { pub fn unicode() -> Self; pub fn ascii() -> Self }`, values from the spec table; `impl Default` returns `unicode()`.
  - `#[derive(Debug, Clone, Copy, PartialEq, Eq)] pub enum Mode { Unicode, Ascii }`.
  - `pub fn detect(lc_all: Option<&str>, lc_ctype: Option<&str>, lang: Option<&str>, term: Option<&str>) -> Mode`.
  - `pub fn resolve(config: &TuiConfig, detected: Mode) -> anyhow::Result<Symbols>`.
  - `App::with_symbols(self, symbols: Symbols) -> Self` and `App::symbols(&self) -> &Symbols`; `Startup.symbols: Symbols`.

- [ ] **Step 1: Write the failing tests** in `symbols.rs`:

```rust
use vega_core::config::{Charset, TuiConfig};

fn config(charset: Charset) -> TuiConfig {
    TuiConfig { charset, ..Default::default() }
}

#[test]
fn detection_follows_the_locale_and_the_terminal() {
    let utf8 = Some("en_US.UTF-8");
    for (lc_all, lc_ctype, lang, term, expected) in [
        (None, None, utf8, Some("xterm-kitty"), Mode::Unicode),
        (None, None, Some("C.utf8"), Some("xterm"), Mode::Unicode),
        (Some(""), None, utf8, Some("xterm"), Mode::Unicode),
        (Some("C"), None, utf8, Some("xterm"), Mode::Ascii),
        (None, Some("POSIX"), utf8, Some("xterm"), Mode::Ascii),
        (None, None, None, Some("xterm"), Mode::Ascii),
        (None, None, utf8, Some("linux"), Mode::Ascii),
        (None, None, utf8, Some("dumb"), Mode::Ascii),
        (None, None, utf8, None, Mode::Unicode),
    ] {
        assert_eq!(detect(lc_all, lc_ctype, lang, term), expected, "{lc_all:?} {lc_ctype:?} {lang:?} {term:?}");
    }
}

#[test]
fn the_charset_setting_beats_the_detection() {
    assert_eq!(resolve(&config(Charset::Auto), Mode::Ascii).unwrap(), Symbols::ascii());
    assert_eq!(resolve(&config(Charset::Auto), Mode::Unicode).unwrap(), Symbols::unicode());
    assert_eq!(resolve(&config(Charset::Unicode), Mode::Ascii).unwrap(), Symbols::unicode());
    assert_eq!(resolve(&config(Charset::Ascii), Mode::Unicode).unwrap(), Symbols::ascii());
}

#[test]
fn the_built_in_sets_match_the_documented_markers() {
    let (u, a) = (Symbols::unicode(), Symbols::ascii());
    assert_eq!((u.selected, u.unselected, u.required, u.bullet), ('✓', '·', '▪', '•'));
    assert_eq!((u.fold_closed, u.fold_open, u.recursive), ('▸', '▾', '↻'));
    assert_eq!((a.selected, a.unselected, a.required, a.bullet), ('x', '.', '*', '-'));
    assert_eq!((a.fold_closed, a.fold_open, a.recursive), ('>', 'v', '@'));
}

#[test]
fn configured_symbols_replace_the_built_in_ones() {
    let mut config = config(Charset::Unicode);
    config.symbols.selected = Some("■".to_string());
    let symbols = resolve(&config, Mode::Unicode).unwrap();
    assert_eq!(symbols.selected, '■');
    assert_eq!(symbols.unselected, '·');
}

#[test]
fn ascii_mode_uses_only_ascii_configured_symbols() {
    let mut config = config(Charset::Ascii);
    config.symbols.selected = Some("■".to_string());
    config.symbols.unselected = Some("_".to_string());
    let symbols = resolve(&config, Mode::Unicode).unwrap();
    assert_eq!(symbols.selected, 'x');
    assert_eq!(symbols.unselected, '_');
}

#[test]
fn a_symbol_that_is_not_one_cell_is_an_error_that_names_its_key() {
    for value in ["", "ab", "你", "e\u{301}", "\t"] {
        for charset in [Charset::Unicode, Charset::Ascii] {
            let mut config = config(charset);
            config.symbols.fold_open = Some(value.to_string());
            let error = resolve(&config, Mode::Unicode).unwrap_err().to_string();
            assert!(error.contains("fold_open"), "{value:?}: {error}");
            assert!(error.contains("one cell"), "{value:?}: {error}");
        }
    }
}
```

And in `ui.rs` `mod tests` (helpers `design_app_on`, `render`, `screen`, `press_key` exist there):

```rust
#[test]
fn the_tree_draws_the_markers_of_the_symbol_set() {
    let mut app = design_app_on("user").with_symbols(Symbols::ascii());
    let text = screen(&render(&app, 1_000));
    assert!(text.contains(". id: ID!"), "{text}");
    press_key(&mut app, KeyCode::Char(' '));
    assert!(screen(&render(&app, 1_000)).contains("x id: ID!"));
}
```

Use the same query and cursor position as the existing test at `ui.rs:1338` that asserts `"· id: ID!"`, so the row under the cursor is `id`.

- [ ] **Step 2: Run** `cargo test -p vega symbols` — expected: compile failure.
- [ ] **Step 3: Implement `symbols.rs`.**
  - `detect`: locale = first non-empty of `lc_all`, `lc_ctype`, `lang`; ASCII when there is none, when it does not contain `utf-8` or `utf8` (case-insensitive), or when `term` is `linux` or `dumb`.
  - `resolve`: mode is `Unicode`/`Ascii` when forced, else `detected`. Start from the built-in set of that mode. For every key of `config.symbols` that is set, in both modes, first check it is one `char` with `unicode_width::UnicodeWidthChar::width == Some(1)` and not a control character, else `bail!` with a message that names the key and contains `one cell`. Then apply it, except in ASCII mode when the char is not ASCII. In this task only the seven tree keys exist as fields; still validate all twenty so a bad value in any key fails now. Write the key list once (a macro or a table of `(&'static str, &Option<String>, &mut char)`), so later tasks add a field in one place.
  - Add `unicode-width = "0.2"` to `crates/vega/Cargo.toml`.
- [ ] **Step 4: Wire it.**
  - `App`: private field `symbols: Symbols`, `Symbols::default()` in `new` and `empty`; `with_symbols` and `symbols()`.
  - `Startup`: add `pub symbols: Symbols`; `run` applies it with `.with_symbols(startup.symbols)`.
  - `main.rs`: load `config.toml` also when the TUI will start, by adding `|| !one_shot` to the guard at line 77. Before `file_config` is consumed, keep `let tui_config = file_config.tui.clone();`. On the TUI path build the set with `symbols::resolve(&tui_config, symbols::detect(...))?`, reading `LC_ALL`, `LC_CTYPE`, `LANG`, `TERM` through the existing `env_var` helper, and put it in `Startup`. One-shot commands never call `resolve`.
  - `tree_item`: build the row from `app.symbols()` instead of the seven literals, each followed by one space as today.
- [ ] **Step 5: Run** `just check` — expected: pass, with every existing `ui.rs` test unchanged.
- [ ] **Step 6: Commit message:**

```
feat: choose the tree markers from a configurable symbol set

The set is built once at startup: Unicode or ASCII from the charset
setting or, on auto, from the locale and TERM, then the symbols
configured in [tui.symbols]. The TUI now reads config.toml on every
start.
```

---

### Task 3: Modal, picker, cursor, clipping and variable symbols

**Files:**
- Modify: `crates/vega/src/tui/symbols.rs`, `crates/vega/src/tui/connection.rs:85`, `crates/vega/src/tui/ui.rs` (lines 258, 294-318, 374-390, 673-724), `crates/vega/src/tui/app.rs:1723`

**Interfaces:**
- Consumes: `Symbols`, `App::symbols()` from Task 2.
- Produces: `Symbols` fields `radio_on, radio_off, mask, cursor, truncated, quote_open, quote_close, points_at`; `Field::display(&self, mask: char) -> String`; `clip(text: &str, width: usize, truncated: char) -> String`. Drawing functions that take a `&Modal` or `&Picker` and draw one of these symbols gain a `symbols: &Symbols` parameter.

- [ ] **Step 1: Write the failing tests.** In `symbols.rs`, extend `the_built_in_sets_match_the_documented_markers`:

```rust
assert_eq!((u.radio_on, u.radio_off, u.mask, u.cursor), ('●', '○', '•', '▏'));
assert_eq!((u.truncated, u.quote_open, u.quote_close, u.points_at), ('…', '‹', '›', '←'));
assert_eq!((a.radio_on, a.radio_off, a.mask, a.cursor), ('*', 'o', '*', '_'));
assert_eq!((a.truncated, a.quote_open, a.quote_close, a.points_at), ('~', '<', '>', '<'));
```

In `connection.rs` tests, change the existing assertion at line 516 to `display('•')` and add `assert_eq!(modal.fields()[1].display('*'), "*******");` on the same secret field. In `ui.rs` tests:

```rust
#[test]
fn the_connection_modal_draws_no_unicode_symbol_in_ascii() {
    // Same setup as the existing test `custom_headers_show_every_row`, with
    // `.with_symbols(Symbols::ascii())` on the app.
    let text = screen(&render(&app, 1_000));
    for symbol in ['●', '○', '•', '▏', '…'] {
        assert!(!text.contains(symbol), "{symbol} in {text}");
    }
    assert!(text.contains("* Custom headers"));
    assert!(text.contains("o Bearer"));
}

#[test]
fn clipped_text_ends_with_the_truncated_symbol() {
    assert_eq!(clip("abcdef", 4, '~'), "abc~");
    assert_eq!(clip("abc", 4, '~'), "abc");
    assert_eq!(clip("abcdef", 0, '~'), "");
}
```

- [ ] **Step 2: Run** `cargo test -p vega` — expected: compile failure.
- [ ] **Step 3: Implement.** Add the eight fields to both built-in sets and to the key list in `resolve`. Replace every literal of these symbols outside `mod tests` in `ui.rs`, `connection.rs` and the find line of `app.rs:1723` (the `▏` only; its `·` belongs to Task 4). The width arithmetic stays as it is: each symbol is still one `char`.
- [ ] **Step 4: Run** `just check` — expected: pass; existing tests change only where they call `display()` or `clip()`.
- [ ] **Step 5: Commit message:** `feat: draw modal, cursor and clipping symbols from the set`

---

### Task 4: Separators, key names and the running-text ellipsis

**Files:**
- Modify: `crates/vega/src/tui/symbols.rs`, `crates/vega/src/tui/app.rs` (key tables from line 101, `pane_hints` at 1637, `status` at 1697 to 1775), `crates/vega/src/tui/ui.rs` (lines 206-209, 287, 418, 553-563, and where hints, help keys and titles are drawn)

**Interfaces:**
- Consumes: `Symbols`, `App::symbols()`.
- Produces: `Symbols` fields `separator, key_up, key_down, key_left, key_right`; `Symbols::text(&self, template: &str) -> String`, which replaces `·` with `separator` and `↑ ↓ ← →` with the four key symbols and leaves every other character alone.

`text` is only for Vega's own static templates (the key tables, `pane_hints`, the hint lines and titles written as literals in `ui.rs`). The templates stay written with the Unicode defaults. Any string that mixes a template with data (the status line with the server label or an error, the find line, the `Response · HTTP 200 · 12 ms` title) must be built from `symbols.separator` directly and must not pass through `text`.

- [ ] **Step 1: Write the failing tests.** In `symbols.rs`:

```rust
#[test]
fn templates_are_rewritten_with_the_set() {
    let ascii = Symbols::ascii();
    assert_eq!(ascii.text("↑↓ move · Enter edit"), "^v move | Enter edit");
    assert_eq!(ascii.text("← / →"), "< / >");
    assert_eq!(Symbols::unicode().text("↑↓ move · Enter edit"), "↑↓ move · Enter edit");
    assert_eq!(ascii.text("• ✓ … plain"), "• ✓ … plain");
}
```

Extend `the_built_in_sets_match_the_documented_markers` with `separator '·' / '|'` and keys `'↑' '↓' '←' '→'` / `'^' 'v' '<' '>'`. In `ui.rs` tests:

```rust
#[test]
fn ascii_mode_draws_only_ascii_from_vega_itself() {
    // Render, with `.with_symbols(Symbols::ascii())`: the browse screen, a design
    // screen with a selected field and the Variables pane focused, the help modal,
    // the connection modal and the profile picker. Reuse the setups of existing tests.
    for text in screens {
        let stray: String = text.chars().filter(|c| !c.is_ascii() && !is_box_drawing(*c)).collect();
        assert!(stray.is_empty(), "{stray:?}");
    }
}

#[test]
fn data_is_not_rewritten_in_ascii_mode() {
    // A design app with a response whose body contains "a · b → c" (build the
    // ResponseView the way `graphql_errors_and_data_are_both_shown` does).
    let text = screen(&render(&app.with_symbols(Symbols::ascii()), 1_000));
    assert!(text.contains("a · b → c"), "{text}");
}

#[test]
fn running_text_ends_with_three_dots_in_both_modes() {
    // The setup of the existing test that renders the running response.
    assert!(text.contains("running..."));
    assert!(!text.contains('…'));
}
```

`is_box_drawing` is a test helper: `('\u{2500}'..='\u{257F}').contains(&c)`. Task 5 removes it from this test.

- [ ] **Step 2: Run** `cargo test -p vega` — expected: failures in the new tests.
- [ ] **Step 3: Implement.** Add the five fields. Pass templates through `text` where they are drawn. Build mixed strings from the fields. Replace the prose `…` with `...` in `Response · running…`, `Waiting for the server…`, `· refreshing…` and `· loading the schema…`. If `ascii_mode_draws_only_ascii_from_vega_itself` reports a symbol the spec table lacks, add a key for it in `SymbolOverrides` (Task 1's struct), both sets and the README table of Task 6.
- [ ] **Step 4: Run** `just check` — expected: pass. Existing tests that assert `running…` or `refreshing…` change to `...`; no other expectation changes.
- [ ] **Step 5: Commit message:**

```
feat: draw separators and key names from the symbol set

The ellipsis that ends a phrase such as "running" is now three plain
dots in every mode: it is prose, and only the clipping mark is a
symbol.
```

---

### Task 5: Borders

**Files:**
- Modify: `crates/vega/src/tui/symbols.rs`, `crates/vega/src/tui/ui.rs` (every `Block::default().borders(...)`: lines 142, 164, 228, 444, 482, 534, and any other)

**Interfaces:**
- Consumes: `vega_core::config::BorderStyle`, `TuiConfig.borders`.
- Produces: `Symbols.border`, of ratatui's `symbols::border::Set` type; `resolve` fills it.

- [ ] **Step 1: Write the failing tests.** In `symbols.rs`:

```rust
use ratatui::symbols::border;
use vega_core::config::BorderStyle;

#[test]
fn the_border_style_selects_a_complete_set() {
    for (style, expected) in [
        (BorderStyle::Plain, border::PLAIN),
        (BorderStyle::Rounded, border::ROUNDED),
        (BorderStyle::Double, border::DOUBLE),
        (BorderStyle::Thick, border::THICK),
    ] {
        let config = TuiConfig { charset: Charset::Unicode, borders: style, ..Default::default() };
        assert_eq!(resolve(&config, Mode::Unicode).unwrap().border, expected);
    }
}

#[test]
fn ascii_borders_are_plus_minus_and_bar_and_are_forced_in_ascii_mode() {
    let unicode = TuiConfig { charset: Charset::Unicode, borders: BorderStyle::Ascii, ..Default::default() };
    let forced = TuiConfig { charset: Charset::Ascii, borders: BorderStyle::Double, ..Default::default() };
    for config in [unicode, forced] {
        let set = resolve(&config, Mode::Unicode).unwrap().border;
        assert_eq!((set.top_left, set.top_right, set.bottom_left, set.bottom_right), ("+", "+", "+", "+"));
        assert_eq!((set.horizontal_top, set.horizontal_bottom), ("-", "-"));
        assert_eq!((set.vertical_left, set.vertical_right), ("|", "|"));
    }
}
```

In `ui.rs`, remove the `is_box_drawing` exception from `ascii_mode_draws_only_ascii_from_vega_itself`, so the assertion is `text.is_ascii()` on every screen.

- [ ] **Step 2: Run** `cargo test -p vega` — expected: the three tests fail.
- [ ] **Step 3: Implement.** `Symbols::unicode()` uses `border::PLAIN`, `Symbols::ascii()` the `+ - |` set. `resolve` sets the border from `config.borders` in Unicode mode and keeps the ASCII set in ASCII mode. Every `Block` gets `.border_set(...)` from the symbol set. If ratatui draws anything else non-ASCII on these screens (a scrollbar, a list highlight), the tightened test names it: give it an ASCII form through the set.
- [ ] **Step 4: Run** `just check` — expected: pass.
- [ ] **Step 5: Commit message:** `feat: choose the window borders from five complete styles`

---

### Task 6: Documentation and version

**Files:**
- Modify: `README.md` (configuration section, around lines 82-100), `Cargo.toml` (line 6), `crates/vega/Cargo.toml` (the `vega-core` dependency version), `Cargo.lock`

- [ ] **Step 1:** In `README.md`, after the example `config.toml`, add a "Symbols and borders" part: the example `[tui]` block from the spec, the symbol table (key, default, ASCII, where), and these rules in one line each: one cell per symbol or the TUI does not start; unknown keys are errors; what `auto` detects; in ASCII mode only ASCII configured symbols are used and borders are always `ascii`; a terminal cannot report a missing glyph, so a symbol that looks wrong is fixed here.
- [ ] **Step 2:** Run `just check`. Commit message: `doc: describe the [tui] settings of config.toml`. The maintainer commits.
- [ ] **Step 3:** Set the version to `0.10.0` in `Cargo.toml` and in the `vega-core` dependency of `crates/vega/Cargo.toml`; run `cargo check` so `Cargo.lock` follows; run `just check`. Commit message: `chore: bump the version to 0.10.0`
