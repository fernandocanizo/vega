//! The documented `config.toml`: every setting commented out, showing its default.
//! The terminal UI writes it at startup, so a user finds the settings in the file.

use std::{fs, io, path::Path};

use crate::config::{config_path, write_config, ConfigError, FileConfig};

const HEAD: &str = r#"# Vega configuration. Every setting is commented out and shows its default:
# uncomment a line to change it.

# The GraphQL endpoint, used when neither --uri nor VEGA_GRAPHQL_URI is given.
# uri = "https://example.com/graphql"
"#;

/// The only part added to a file that already exists: tables can go at the end of a
/// file, top-level keys cannot.
const TUI: &str = r#"# How the terminal UI draws. Every setting is commented out and shows its
# default: uncomment a line to change it. Keep the two table headers to avoid
# this section being recreated on the next run.
[tui]
# Which built-in symbols to use. With "auto" it is ASCII when the locale is
# not UTF-8 or TERM is "linux" or "dumb", and Unicode otherwise.
# charset = "auto"        # auto | unicode | ascii
# The window borders. With the ASCII symbols they are always "ascii".
# borders = "rounded"     # plain | rounded | double | thick | ascii

# Each symbol is a single character that is one cell wide. If one looks wrong
# in your terminal (too wide, shifted, or a box), replace it here. With the
# ASCII symbols, only the ones set here that are ASCII are used.
[tui.symbols]
# selected = "✓"          # a selected field or optional argument (ASCII: x)
# unselected = "·"        # an unselected one (ASCII: .)
# required = "▪"          # a required argument (ASCII: *)
# bullet = "•"            # a row of a tree that is only for reading (ASCII: -)
# fold_closed = "▸"       # a collapsed node (ASCII: >)
# fold_open = "▾"         # an expanded node (ASCII: v)
# recursive = "↻"         # a recursive type (ASCII: @)
# radio_on = "●"          # the current profile, the chosen authentication (ASCII: *)
# radio_off = "○"         # the other authentication types (ASCII: o)
# mask = "•"              # each character of a hidden secret (ASCII: *)
# cursor = "▏"            # the cursor of the find line and connection fields (ASCII: _)
# truncated = "…"         # where text was cut to fit (ASCII: ~)
# separator = "·"         # between hints, in titles and in the status bar (ASCII: |)
# quote_open = "‹"        # before the choice shown for a variable (ASCII: <)
# quote_close = "›"       # after it (ASCII: >)
# points_at = "←"         # before the reason a value is not valid (ASCII: <)
# key_up = "↑"            # the Up key in hints and help (ASCII: ^)
# key_down = "↓"          # the Down key (ASCII: v)
# key_left = "←"          # the Left key (ASCII: <)
# key_right = "→"         # the Right key (ASCII: >)
"#;

const PROFILES: &str = r#"# Saved servers. Vega writes one table for each profile saved in the
# connection window. The credentials are in the OS keyring, never in this file.
# [profiles.example]
# uri = "https://example.com/graphql"
# kind = "api_key"        # none | api_key | headers
# key_header = "X-API-Key"
"#;

/// The whole documented file, as written when there is no `config.toml`.
pub fn text() -> String {
    format!("{HEAD}\n{TUI}\n{PROFILES}")
}

/// Makes sure `<config_dir>/config.toml` documents the settings: writes the whole
/// template when there is no file, adds the `[tui]` part to a file that lacks it, and
/// leaves any other file alone. Returns whether the file was written.
pub fn ensure(config_dir: &Path) -> Result<bool, ConfigError> {
    let path = config_path(config_dir);
    let io_error = |source: io::Error| ConfigError::Io {
        path: path.clone(),
        source,
    };
    let existing = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(e) if e.kind() == io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(io_error(e)),
    };
    let Some(documented) = documented(&existing) else {
        return Ok(false);
    };
    write_config(config_dir, &path, &documented).map_err(io_error)?;
    Ok(true)
}

/// The new contents of a file that holds `existing`, or `None` when it stays as it is.
/// What is already in the file is never changed: the `[tui]` part goes after it.
fn documented(existing: &str) -> Option<String> {
    if existing.trim().is_empty() {
        return Some(text());
    }
    // A file that is not valid TOML is the user's to fix; adding to it would not help.
    let table: toml::Table = existing.parse().ok()?;
    if table.contains_key("tui") || mentions_tui(existing) {
        return None;
    }
    let mut documented = existing.to_string();
    if !documented.ends_with('\n') {
        documented.push('\n');
    }
    documented.push('\n');
    documented.push_str(TUI);
    // Never write a file that Vega could not read back.
    toml::from_str::<FileConfig>(&documented).ok()?;
    Some(documented)
}

/// True when a line is a `[tui]` or `[tui.…]` header, also a commented-out one: the
/// user has seen the settings, or has them from an earlier run.
fn mentions_tui(text: &str) -> bool {
    text.lines().any(|line| {
        let line = line.trim_start_matches(|c: char| c == '#' || c.is_whitespace());
        line.starts_with("[tui]") || line.starts_with("[tui.")
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{load_file_config, BorderStyle, Charset, TuiConfig};

    const OLDER: &str = "[profiles.staging]\nuri = \"https://a.example.com/graphql\"\nkind = \"api_key\"\nkey_header = \"X-API-Key\"\n";

    /// The template with every commented-out setting and table header switched on.
    fn uncommented(text: &str) -> String {
        let is_key =
            |key: &str| !key.is_empty() && key.chars().all(|c| c.is_ascii_lowercase() || c == '_');
        text.lines()
            .map(|line| match line.strip_prefix("# ") {
                Some(rest)
                    if rest.starts_with('[')
                        || rest.split_once(" = ").is_some_and(|(key, _)| is_key(key)) =>
                {
                    rest
                }
                _ => line,
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    fn read(dir: &Path) -> String {
        fs::read_to_string(dir.join("config.toml")).unwrap()
    }

    #[test]
    fn the_template_changes_no_setting() {
        let file: FileConfig = toml::from_str(&text()).unwrap();
        assert_eq!(file.uri, None);
        assert!(file.profiles.is_empty());
        assert_eq!(file.tui, TuiConfig::default());
    }

    #[test]
    fn every_documented_setting_is_one_vega_reads() {
        let file: FileConfig = toml::from_str(&uncommented(&text())).unwrap();
        assert_eq!(file.uri.as_deref(), Some("https://example.com/graphql"));
        assert!(file.profiles.contains_key("example"));
        assert_eq!(file.tui.charset, Charset::Auto);
        assert_eq!(file.tui.borders, BorderStyle::Rounded);
        let s = file.tui.symbols;
        let symbols = [
            s.selected,
            s.unselected,
            s.required,
            s.bullet,
            s.fold_closed,
            s.fold_open,
            s.recursive,
            s.radio_on,
            s.radio_off,
            s.mask,
            s.cursor,
            s.truncated,
            s.separator,
            s.quote_open,
            s.quote_close,
            s.points_at,
            s.key_up,
            s.key_down,
            s.key_left,
            s.key_right,
        ];
        assert!(symbols.iter().all(Option::is_some), "{symbols:?}");
    }

    #[test]
    fn a_missing_file_is_created_with_the_whole_template() {
        let home = tempfile::tempdir().unwrap();
        let dir = home.path().join("vega");
        assert!(ensure(&dir).unwrap());
        assert_eq!(read(&dir), text());
    }

    #[test]
    fn an_empty_file_gets_the_whole_template() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("config.toml"), "\n").unwrap();
        assert!(ensure(dir.path()).unwrap());
        assert_eq!(read(dir.path()), text());
    }

    #[test]
    fn an_older_file_keeps_its_contents_and_gets_the_tui_part() {
        for older in [OLDER.to_string(), OLDER.trim_end().to_string()] {
            let dir = tempfile::tempdir().unwrap();
            fs::write(dir.path().join("config.toml"), &older).unwrap();
            assert!(ensure(dir.path()).unwrap());

            let written = read(dir.path());
            assert!(written.starts_with(&older), "{written}");
            assert_eq!(written, format!("{}\n\n{TUI}", older.trim_end()));
            // No top-level setting is added: after a table it would land inside it.
            assert!(!written.contains("# uri ="), "{written}");
            let file = load_file_config(dir.path()).unwrap();
            assert_eq!(
                file.profiles["staging"].uri,
                "https://a.example.com/graphql"
            );
            assert_eq!(file.tui, TuiConfig::default());
        }
    }

    #[test]
    fn a_file_that_has_the_tui_part_is_left_alone() {
        for tui in [
            "[tui]\ncharset = \"ascii\"\n",
            "[tui.symbols]\nselected = \"x\"\n",
            "# [tui]\n",
            "#[tui.symbols]\n",
            "  #  [tui] # mine\n",
            "tui.charset = \"ascii\"\n",
            "tui = { charset = \"ascii\" }\n",
        ] {
            let dir = tempfile::tempdir().unwrap();
            // Top-level keys go before the first table.
            let contents = format!("{tui}\n{OLDER}");
            fs::write(dir.path().join("config.toml"), &contents).unwrap();
            assert!(!ensure(dir.path()).unwrap(), "{tui}");
            assert_eq!(read(dir.path()), contents);
        }
    }

    #[test]
    fn a_second_run_writes_nothing() {
        let created = tempfile::tempdir().unwrap();
        let extended = tempfile::tempdir().unwrap();
        fs::write(extended.path().join("config.toml"), OLDER).unwrap();
        for dir in [created.path(), extended.path()] {
            assert!(ensure(dir).unwrap());
            let first = read(dir);
            assert!(!ensure(dir).unwrap());
            assert_eq!(read(dir), first);
        }
    }

    #[test]
    fn a_file_that_is_not_valid_toml_is_left_alone() {
        let dir = tempfile::tempdir().unwrap();
        let broken = "[profiles.staging\nuri = 1\n";
        fs::write(dir.path().join("config.toml"), broken).unwrap();
        assert!(!ensure(dir.path()).unwrap());
        assert_eq!(read(dir.path()), broken);
    }

    #[test]
    fn a_directory_that_cannot_be_made_is_an_error_and_writes_nothing() {
        let home = tempfile::tempdir().unwrap();
        let blocker = home.path().join("blocker");
        fs::write(&blocker, "a file, not a directory").unwrap();
        assert!(ensure(&blocker.join("vega")).is_err());
        assert_eq!(
            fs::read_to_string(&blocker).unwrap(),
            "a file, not a directory"
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_symlinked_file_is_written_where_it_points() {
        let home = tempfile::tempdir().unwrap();
        let dotfiles = home.path().join("dotfiles");
        let dir = home.path().join("vega");
        fs::create_dir_all(&dotfiles).unwrap();
        fs::create_dir_all(&dir).unwrap();
        fs::write(dotfiles.join("config.toml"), OLDER).unwrap();
        std::os::unix::fs::symlink(dotfiles.join("config.toml"), dir.join("config.toml")).unwrap();

        assert!(ensure(&dir).unwrap());
        assert!(fs::symlink_metadata(dir.join("config.toml"))
            .unwrap()
            .file_type()
            .is_symlink());
        assert!(fs::read_to_string(dotfiles.join("config.toml"))
            .unwrap()
            .ends_with(TUI));
        assert_eq!(
            fs::read_dir(&dotfiles).unwrap().count(),
            1,
            "no temporary file stays"
        );
    }
}
