//! The symbols the UI draws, chosen once at startup: a built-in Unicode or ASCII set,
//! then the symbols configured in `[tui.symbols]`.

use anyhow::bail;
use ratatui::symbols::border;
use unicode_width::UnicodeWidthChar;
use vega_core::config::{BorderStyle, Charset, SymbolOverrides, TuiConfig};

/// Declares the symbols once: the field, its Unicode form and its ASCII form. The field
/// name is also the key in `[tui.symbols]`.
macro_rules! symbols {
    ($($field:ident: $unicode:literal, $ascii:literal;)*) => {
        /// Every symbol is one `char` that takes one terminal cell, so the layout never
        /// depends on which set is in use.
        #[derive(Debug, Clone, PartialEq, Eq)]
        pub struct Symbols {
            $(pub $field: char,)*
            /// The window borders: always a complete, matching set.
            pub border: border::Set<'static>,
        }

        impl Symbols {
            pub fn unicode() -> Self {
                Self { $($field: $unicode,)* border: border::ROUNDED }
            }

            pub fn ascii() -> Self {
                Self { $($field: $ascii,)* border: ASCII_BORDER }
            }

            /// Replaces the built-in symbols by the configured ones. Each one is checked
            /// first, also one that `ascii_only` then leaves out, so the same file fails
            /// the same way on every terminal.
            fn configure(
                &mut self,
                configured: &SymbolOverrides,
                ascii_only: bool,
            ) -> anyhow::Result<()> {
                $(
                    if let Some(value) = &configured.$field {
                        let symbol = one_cell(stringify!($field), value)?;
                        if symbol.is_ascii() || !ascii_only {
                            self.$field = symbol;
                        }
                    }
                )*
                Ok(())
            }
        }
    };
}

symbols! {
    selected: '✓', 'x';
    unselected: '·', '.';
    required: '▪', '*';
    bullet: '•', '-';
    fold_closed: '▸', '>';
    fold_open: '▾', 'v';
    recursive: '↻', '@';
    radio_on: '●', '*';
    radio_off: '○', 'o';
    mask: '•', '*';
    cursor: '▏', '_';
    truncated: '…', '~';
    quote_open: '‹', '<';
    quote_close: '›', '>';
    points_at: '←', '<';
    separator: '·', '|';
    key_up: '↑', '^';
    key_down: '↓', 'v';
    key_left: '←', '<';
    key_right: '→', '>';
}

/// Borders for a terminal that draws no box characters.
const ASCII_BORDER: border::Set<'static> = border::Set {
    top_left: "+",
    top_right: "+",
    bottom_left: "+",
    bottom_right: "+",
    vertical_left: "|",
    vertical_right: "|",
    horizontal_top: "-",
    horizontal_bottom: "-",
};

impl Symbols {
    /// One of the UI's own texts (a hint, a key name, a title), written with the Unicode
    /// separator and arrow keys, redrawn with this set. Never pass text that holds data:
    /// what a server or the user wrote is shown as it is.
    pub fn text(&self, template: &str) -> String {
        template
            .chars()
            .map(|c| match c {
                '·' => self.separator,
                '↑' => self.key_up,
                '↓' => self.key_down,
                '←' => self.key_left,
                '→' => self.key_right,
                other => other,
            })
            .collect()
    }
}

impl Default for Symbols {
    fn default() -> Self {
        Self::unicode()
    }
}

/// Which built-in set the terminal can draw.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Unicode,
    Ascii,
}

/// ASCII when the locale is not UTF-8 or the terminal is one that draws no symbols. The
/// locale is the first non-empty of `LC_ALL`, `LC_CTYPE` and `LANG`; none means ASCII.
/// A terminal cannot say which glyphs its font has, so this is all that can be known.
pub fn detect(
    lc_all: Option<&str>,
    lc_ctype: Option<&str>,
    lang: Option<&str>,
    term: Option<&str>,
) -> Mode {
    let locale = [lc_all, lc_ctype, lang]
        .into_iter()
        .flatten()
        .find(|value| !value.is_empty())
        .unwrap_or_default()
        .to_ascii_lowercase();
    let utf8 = locale.contains("utf-8") || locale.contains("utf8");
    if utf8 && !matches!(term, Some("linux" | "dumb")) {
        Mode::Unicode
    } else {
        Mode::Ascii
    }
}

/// The set to draw with: the built-in one for the mode (`charset`, or `detected` on
/// auto), then the configured symbols and border style. In ASCII mode only ASCII
/// symbols are used.
pub fn resolve(config: &TuiConfig, detected: Mode) -> anyhow::Result<Symbols> {
    let mode = match config.charset {
        Charset::Auto => detected,
        Charset::Unicode => Mode::Unicode,
        Charset::Ascii => Mode::Ascii,
    };
    let mut symbols = match mode {
        Mode::Unicode => Symbols::unicode(),
        Mode::Ascii => Symbols::ascii(),
    };
    symbols.configure(&config.symbols, mode == Mode::Ascii)?;
    // In ASCII mode the borders stay ASCII, whatever style is configured.
    if mode == Mode::Unicode {
        symbols.border = match config.borders {
            BorderStyle::Plain => border::PLAIN,
            BorderStyle::Rounded => border::ROUNDED,
            BorderStyle::Double => border::DOUBLE,
            BorderStyle::Thick => border::THICK,
            BorderStyle::Ascii => ASCII_BORDER,
        };
    }
    Ok(symbols)
}

/// The single character of `value`, which must take exactly one cell. Several characters
/// are refused even when they draw in one cell: the clipping code counts characters.
fn one_cell(key: &str, value: &str) -> anyhow::Result<char> {
    let mut chars = value.chars();
    match (chars.next(), chars.next()) {
        (Some(symbol), None) if !symbol.is_control() && symbol.width() == Some(1) => Ok(symbol),
        _ => bail!(
            "`{key}` in [tui.symbols] of config.toml must be a single character that is one cell wide, not {value:?}"
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use vega_core::config::{Charset, TuiConfig};

    fn config(charset: Charset) -> TuiConfig {
        TuiConfig {
            charset,
            ..Default::default()
        }
    }

    /// The symbols the documented `config.toml` shows: each line there is
    /// `# key = "default"   # where it is drawn (ASCII: fallback)`.
    fn documented(ascii: bool) -> TuiConfig {
        let mut text = String::from("[tui.symbols]\n");
        for line in vega_core::template::text().lines() {
            let Some((setting, note)) = line
                .strip_prefix("# ")
                .and_then(|line| line.split_once("  # "))
            else {
                continue;
            };
            match note.rsplit_once("(ASCII: ") {
                Some((_, fallback)) if ascii => {
                    let key = setting.split(' ').next().unwrap();
                    let fallback = fallback.strip_suffix(')').unwrap();
                    text.push_str(&format!("{key} = \"{fallback}\"\n"));
                }
                Some(_) => text.push_str(&format!("{setting}\n")),
                None => {}
            }
        }
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("config.toml"), text).unwrap();
        vega_core::config::load_file_config(dir.path()).unwrap().tui
    }

    #[test]
    fn the_documented_config_shows_the_built_in_symbols() {
        let unicode = documented(false);
        assert_eq!(
            resolve(&unicode, Mode::Unicode).unwrap(),
            Symbols::unicode()
        );
        // Every symbol is documented, so the defaults alone would not pass this.
        let ascii = Symbols {
            border: border::ROUNDED,
            ..Symbols::ascii()
        };
        assert_eq!(resolve(&documented(true), Mode::Unicode).unwrap(), ascii);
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
            assert_eq!(
                detect(lc_all, lc_ctype, lang, term),
                expected,
                "{lc_all:?} {lc_ctype:?} {lang:?} {term:?}"
            );
        }
    }

    #[test]
    fn the_charset_setting_beats_the_detection() {
        let resolved = |charset, detected| resolve(&config(charset), detected).unwrap();
        assert_eq!(resolved(Charset::Auto, Mode::Ascii), Symbols::ascii());
        assert_eq!(resolved(Charset::Auto, Mode::Unicode), Symbols::unicode());
        assert_eq!(resolved(Charset::Unicode, Mode::Ascii), Symbols::unicode());
        assert_eq!(resolved(Charset::Ascii, Mode::Unicode), Symbols::ascii());
    }

    #[test]
    fn the_built_in_sets_match_the_documented_markers() {
        let (u, a) = (Symbols::unicode(), Symbols::ascii());
        assert_eq!(
            (u.selected, u.unselected, u.required, u.bullet),
            ('✓', '·', '▪', '•')
        );
        assert_eq!((u.fold_closed, u.fold_open, u.recursive), ('▸', '▾', '↻'));
        assert_eq!(
            (a.selected, a.unselected, a.required, a.bullet),
            ('x', '.', '*', '-')
        );
        assert_eq!((a.fold_closed, a.fold_open, a.recursive), ('>', 'v', '@'));
        assert_eq!(
            (u.radio_on, u.radio_off, u.mask, u.cursor),
            ('●', '○', '•', '▏')
        );
        assert_eq!(
            (u.truncated, u.quote_open, u.quote_close, u.points_at),
            ('…', '‹', '›', '←')
        );
        assert_eq!(
            (a.radio_on, a.radio_off, a.mask, a.cursor),
            ('*', 'o', '*', '_')
        );
        assert_eq!(
            (a.truncated, a.quote_open, a.quote_close, a.points_at),
            ('~', '<', '>', '<')
        );
        assert_eq!(
            (u.separator, u.key_up, u.key_down, u.key_left, u.key_right),
            ('·', '↑', '↓', '←', '→')
        );
        assert_eq!(
            (a.separator, a.key_up, a.key_down, a.key_left, a.key_right),
            ('|', '^', 'v', '<', '>')
        );
        assert_eq!(Symbols::default(), u);
    }

    #[test]
    fn templates_are_rewritten_with_the_set() {
        let ascii = Symbols::ascii();
        assert_eq!(ascii.text("↑↓ move · Enter edit"), "^v move | Enter edit");
        assert_eq!(ascii.text("← / →"), "< / >");
        assert_eq!(
            Symbols::unicode().text("↑↓ move · Enter edit"),
            "↑↓ move · Enter edit"
        );
        assert_eq!(ascii.text("• ✓ … plain"), "• ✓ … plain");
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

    #[test]
    fn the_border_style_selects_a_complete_set() {
        use ratatui::symbols::border;
        use vega_core::config::BorderStyle;
        for (style, expected) in [
            (BorderStyle::Plain, border::PLAIN),
            (BorderStyle::Rounded, border::ROUNDED),
            (BorderStyle::Double, border::DOUBLE),
            (BorderStyle::Thick, border::THICK),
        ] {
            let config = TuiConfig {
                charset: Charset::Unicode,
                borders: style,
                ..Default::default()
            };
            assert_eq!(resolve(&config, Mode::Unicode).unwrap().border, expected);
        }
    }

    #[test]
    fn ascii_borders_are_plus_minus_and_bar_and_are_forced_in_ascii_mode() {
        use vega_core::config::BorderStyle;
        let unicode = TuiConfig {
            charset: Charset::Unicode,
            borders: BorderStyle::Ascii,
            ..Default::default()
        };
        let forced = TuiConfig {
            charset: Charset::Ascii,
            borders: BorderStyle::Double,
            ..Default::default()
        };
        for config in [unicode, forced] {
            let set = resolve(&config, Mode::Unicode).unwrap().border;
            assert_eq!(
                (
                    set.top_left,
                    set.top_right,
                    set.bottom_left,
                    set.bottom_right
                ),
                ("+", "+", "+", "+")
            );
            assert_eq!((set.horizontal_top, set.horizontal_bottom), ("-", "-"));
            assert_eq!((set.vertical_left, set.vertical_right), ("|", "|"));
        }
    }

    #[test]
    fn every_key_is_checked() {
        let mut config = config(Charset::Unicode);
        config.symbols.key_right = Some("->".to_string());
        let error = resolve(&config, Mode::Unicode).unwrap_err().to_string();
        assert!(error.contains("key_right"), "{error}");
    }
}
