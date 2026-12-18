# Configurable TUI symbols with an ASCII fallback

Related: issue 0011 (colors and themes), which will build on the same symbol set.

## Why

The TUI draws about 17 non-ASCII symbols (`✓ · ▸ ▾ ↻ ▪ • ● ○ … ▏ ‹ › ← → ↑ ↓`) plus box-drawing borders. Two things go wrong with them today:

- A UTF-8 terminal whose font lacks a symbol takes it from a fallback font, which can draw it wider than a cell or off its position. This happened with `☑` and `▣` in kitty with Terminess Nerd Font Mono. Only the user can see and fix this, so the user needs a way to choose the symbols.
- A terminal that cannot draw non-ASCII at all (the Linux console, a non-UTF-8 locale) shows garbage. Vega can detect this case and should cope by itself.

A terminal cannot report which glyphs its font has, so the first case is not detectable. Configuration covers it; detection covers the second.

## Goals

- Every symbol Vega draws is named and can be replaced from `config.toml`.
- Vega starts in ASCII by itself when the terminal clearly cannot draw non-ASCII, and the user can force either mode.
- The borders can be switched between a few complete styles.
- With no `[tui]` table and a UTF-8 terminal, the screen is unchanged, apart from the running-text ellipsis described below.

## Non-goals

- No TUI screen for these settings. They are read from the file at startup only.
- No command line flag or environment variable for them.
- No detection of a font that lacks a glyph.
- No colors or themes (issue 0011).
- No change to CLI output. The CLI prints none of these symbols.
- No per-profile symbols.

## Anti-goals

- A configured symbol must never be able to break the layout. That is why every symbol is exactly one cell.
- A symbol the user configured for their good terminal must never break a session on a terminal that cannot draw it (the same `config.toml` used over SSH or on the console).
- Vega must not rewrite text that is not its own. A `→` inside a server response or a typed value is data and stays as it is, in both modes.

## Approaches

1. **A symbol set chosen at startup (chosen).** One struct with a named field per symbol and two built-in values, Unicode and ASCII. Startup picks one, then the configured symbols replace their fields. Every symbol literal in the TUI becomes a read from that set. It touches about 100 places and their tests, but all symbols end up listed in one place, which themes and further configuration need, and only Vega's own symbols are affected.
2. **Translate the screen before drawing.** Keep rendering in Unicode and swap known symbols for ASCII in a last pass over the screen buffer. Small, but it also rewrites those symbols when they are data from the server or the user, and it does nothing for configuration. Rejected for the third anti-goal.
3. **Only the two selection markers configurable.** The original request. Dropped by the maintainer in favor of making every symbol configurable, so that someone can later provide a better-looking set.

The maintainer picked approach 1, with every symbol configurable.

## The configuration

In the existing `$XDG_CONFIG_HOME/vega/config.toml`, keys in snake_case:

```toml
[tui]
charset = "auto"        # auto | unicode | ascii
borders = "plain"       # plain | rounded | double | thick | ascii

[tui.symbols]
selected = "■"
unselected = "□"
```

Everything is optional. The defaults are `charset = "auto"`, `borders = "plain"` and the built-in symbols.

### Symbols

| Key | Unicode | ASCII | Where it is drawn |
|---|---|---|---|
| `selected` | `✓` | `x` | a selected field or optional argument in the tree |
| `unselected` | `·` | `.` | an unselected one |
| `required` | `▪` | `*` | a required argument in an editable tree |
| `bullet` | `•` | `-` | a row in a read-only tree |
| `fold_closed` | `▸` | `>` | a collapsed node, and a field whose `args` group is closed |
| `fold_open` | `▾` | `v` | an expanded node, and a field whose `args` group is open |
| `recursive` | `↻` | `@` | a recursive type |
| `radio_on` | `●` | `*` | the chosen entry in the profile and authentication type lists |
| `radio_off` | `○` | `o` | the other entries |
| `mask` | `•` | `*` | one per character of a hidden secret |
| `cursor` | `▏` | `_` | the find cursor and the modal input cursor |
| `truncated` | `…` | `~` | where text was clipped to fit |
| `separator` | `·` | `\|` | between hints, and in titles and the status bar |
| `quote_open` | `‹` | `<` | before a shown variable value |
| `quote_close` | `›` | `>` | after it |
| `points_at` | `←` | `<` | before the reason shown next to a variable |
| `key_up` | `↑` | `^` | the Up key in hints and help |
| `key_down` | `↓` | `v` | the Down key |
| `key_left` | `←` | `<` | the Left key |
| `key_right` | `→` | `>` | the Right key |

The Unicode column is what Vega draws today, so the default look does not change.

### Rules

- **One cell.** A symbol is a single character that the terminal draws in exactly one cell: display width 1, not a control character. A sequence of several characters is rejected even when it draws in one cell (a letter plus a combining accent), because the clipping code counts characters. A configured symbol that is not makes the TUI refuse to start, with a message that names the key and says it must be one cell wide. The message may show the offending value; a symbol is not a secret. The check runs on every configured symbol in both modes, also on one that ASCII mode would replace, so the same file fails the same way on every terminal.
- **Unknown keys are errors.** An unknown key in `[tui]` or `[tui.symbols]`, or an unknown value for `charset` or `borders`, is a parse error of `config.toml` that lists the valid ones. A typo must not be silently ignored.
- **Mode.** `charset = "unicode"` and `"ascii"` force the mode. `"auto"` uses ASCII when the locale is not UTF-8 or `TERM` is `linux` or `dumb`, and Unicode otherwise. The locale is the first non-empty of `LC_ALL`, `LC_CTYPE`, `LANG`; it is UTF-8 when it contains `utf-8` or `utf8`, ignoring case. With none of the three set, the locale is not UTF-8.
- **Configured symbols in ASCII mode.** In ASCII mode a configured symbol is used only when it is itself ASCII; otherwise the ASCII built-in is used, silently. In Unicode mode every configured symbol is used.
- **Borders.** `borders` selects a complete set: `plain`, `rounded`, `double` and `thick` are ratatui's built-in sets, and `ascii` is `+` for corners, `-` horizontal, `|` vertical. There are no keys for single border pieces, so a set cannot be mismatched. In ASCII mode the borders are always `ascii`, whatever `borders` says.
- **Running-text ellipsis.** The `…` that ends a phrase (`Response · running…`, `Waiting for the server…`, `refreshing…`, `loading the schema…`) becomes a literal `...` in both modes. It is prose, not a symbol, and its width does not affect layout. Only the clipping ellipsis is the `truncated` symbol.

### Errors and the CLI

`[tui]` is part of the one `config.toml`, so a wrong type or unknown key there is a parse error wherever the file is loaded, the CLI included, as any other malformed entry is today. The one-cell check runs only when the TUI starts. Saving a profile already keeps unrelated tables, so it keeps `[tui]`.

## Where things live

- `vega-core` (`config.rs`): the `[tui]` table as plain data on `FileConfig`: the charset choice, the border style and the optional symbol strings. No UI code and no width logic.
- `vega` (`tui/`): a new module that owns the symbol set: the two built-in sets, the detection as a pure function of the environment values, the one-cell check, and the function that builds the final set from mode, built-ins and configured symbols. All of it is testable without a terminal.
- The TUI must load `[tui]` on every start. Today `config.toml` is loaded only for profiles or when no endpoint is given (`main.rs`), and again lazily for the profile picker (`tui/mod.rs`).
- `tui/app.rs`, `tui/ui.rs` and `tui/connection.rs` read every symbol from the set. The pure state machines stay pure: the set is plain state handed in at construction, with Unicode as the default so existing tests keep their expectations.

## Decided by the maintainer

- Settings go in the existing `config.toml`, snake_case, not in a new INI file.
- Approach 1, with every symbol configurable.
- Every symbol has an ASCII fallback, each exactly one cell; the layout is not reshuffled for wider replacements.
- The symbol table, the two rules on `charset` and on configured symbols in ASCII mode, and `borders` as five complete styles with no per-piece keys.
- The default selection markers are `✓` and `·`.

## Calls made while writing this (not confirmed by the maintainer)

- Unknown keys and values are errors, not warnings.
- An unset locale counts as not UTF-8, so the safe mode wins.
- In ASCII mode a non-ASCII configured symbol is replaced silently, with no notice in the status bar.
- The `[tui]` data lives in `vega-core`; the symbol set, detection and width check live in the binary.
- The one-cell check runs only in the TUI, so a bad symbol does not stop CLI commands.
- The one-cell check runs in both modes, before the ASCII-mode replacement.
- Several ASCII fallbacks share a character across roles (`>`, `<`, `*`, `v`). The roles never sit next to each other, so this is accepted.

## Left to the builder

- Names and shapes of the types and functions, and how the set reaches the drawing code.
- How to measure display width (ratatui already depends on `unicode-width`).
- The exact wording of error messages.
- The split into commits, each passing `just check`.
- Tests: the detection table, the one-cell check, the ASCII-mode rule, each border style, one render in ASCII mode that contains no non-ASCII character from Vega itself, and one render with configured markers.
- Any non-ASCII symbol found in the TUI that the table misses: add a key for it, or fold it into the border set if it is box drawing. The ASCII render test is there to catch these.
- Documentation: the configuration section of `README.md` with the symbol table, and the help text if it names any symbol.
