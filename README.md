# Vega

Vega is a terminal GraphQL client for exploring a server's schema. It asks the server for its schema through introspection, caches it on disk, and lets you search and navigate operations and types without leaving the terminal.

It is a general GraphQL tool: it works with any server that allows introspection and, optionally, authenticates with an API key, a bearer token, basic authentication or custom HTTP headers (see [Authentication](docs/authentication.md)).

## What it does

- Search queries, mutations, subscriptions and types by part of their name.
- Open any result to read its documentation, arguments and return type, and follow a field to its type to keep exploring.
- Interactive TUI, plus command line flags (`--search`, `--describe`, `--json`) so scripts and coding agents can use the same features.
- Caches the schema per server, shows how old the cache is, and refreshes it on demand.
- Build a query by picking fields from a tree: expand with → (→ again, or on a field that cannot expand, opens the definition of its type, and Esc, or ← on its first row, comes back to the query as you left it), select with Space (optional arguments too; the cursor moves on to the next field, opening collapsed objects on the way), edit the typed variables with Tab (Shift-Tab goes back through the panes) and Enter, and watch the generated query update, press r to run it and read the response (mutations ask first).
- Copy the query being built as a GraphQL document with Ctrl-C, or with its variables as the JSON body of a request with Ctrl-J, and paste a query from outside (GraphQL or a JSON body) to rebuild it from the schema.

Building, editing and running queries works; subscriptions can be built but not run.

## Features

- compose flawless queries by selecting fields directly from the documentation, Vega handles missing required parents, syntax and prettiness.
- runs entirely in the terminal, so you can explore and query a server over SSH or on a machine with no desktop or browser.
- every feature is also available as a command line flag with `--json` output, so scripts and coding agents can search the schema, describe types and generate or run queries without a UI.
- search operations and types by part of their name, then follow a field to its type to keep exploring, without opening a separate documentation panel.
- keeps the schema cached on disk and tells you how old it is, so browsing and `--search` work instantly and offline after the first fetch.
- credentials come from the environment or from the connection modal (API key, bearer token, basic authentication or any HTTP headers, see [Authentication](docs/authentication.md)): they are never written to disk, the cache or logs, and they never appear in the response pane or in `--run` output.
- starts with nothing configured: enter the endpoint and credentials in the connection modal, opened with Ctrl-K. What you type stays in memory for the session only.
- saved server profiles: keep an endpoint and its credentials under a name (the secret goes to the OS keyring) and switch between them with Ctrl-P or `--profile`.
- mutations ask for confirmation before they run.
- `/` in the Details pane searches the tree: the cursor jumps to the first row whose text matches as you type (case does not matter), `Enter` or `Esc` ends the search, and `Ctrl-G` goes to the next match. Past the last match the status bar warns there are no more and the same `Ctrl-G` wraps to the first.
- Ctrl-A selects every field that needs no variable, three levels deep, and Alt-A also the fields that take required arguments and opts in every optional argument (they all become variables), to build a full query for testing; pressing it again clears the fields. It does not follow a field back into a type already above it, and stops at 1,000 fields, shallowest first; the status bar says when the limit was reached.
- Ctrl-C copies the query as plain GraphQL, and Ctrl-J copies it with the variables you set as a JSON request body you can feed to `curl`, and Ctrl-C in the Response pane copies the response; pasting a query brings it in, keeping only what the schema knows, and shows it exactly as if you had selected the fields yourself.
- generates the query and its typed variables from the selected fields, and the same query can be printed from the command line with `--query` and `--select`.

### Planned - NOT DONE YET

- interactive logins such as OAuth 2.0.
- skip schema refetches when the server reports that its version has not changed.
- keep the selected row centered while scrolling long lists and field trees.
- a position indicator (line count and percentage) when moving through long queries and responses.
- better colors, a switch to turn them off, and themes you can configure.
- export results to a file, with a download-like folder picker.

## Download

Each [release](https://github.com/fernandocanizo/vega/releases) has a compiled binary for Linux, for `x86_64` and for `aarch64` (ARM 64-bit). Download the archive for your machine, unpack it and copy `vega` to a directory in your `PATH`:

```sh
tar -xzf vega-v1.0.0-x86_64-unknown-linux-gnu.tar.gz
cp vega-v1.0.0-x86_64-unknown-linux-gnu/vega ~/.local/bin/
vega --version
```

The release also has a `SHA256SUMS` file: `sha256sum -c SHA256SUMS --ignore-missing` checks what you downloaded. The binaries need glibc 2.35 or newer (Ubuntu 22.04, Debian 12 and later). On other systems, build Vega from source as described below.

## Requirements

To build and install Vega you need:

- A recent stable [Rust](https://www.rust-lang.org/) toolchain (`cargo` and `rustc`). The easiest way to get one is [rustup](https://rustup.rs/); a package from your operating system works too. Vega is developed with Rust 1.99.
- A C linker (`gcc` or `clang`), which Rust uses to link binaries. It is usually already installed.
- [just](https://github.com/casey/just), a command runner used for the build, install and check recipes.
- [Git](https://git-scm.com/), to get the source.
- GNU [coreutils](https://www.gnu.org/software/coreutils/) `install`, used by `just install` (standard on Linux). On systems without it, copy the built binary by hand, see below.

Vega itself has no runtime dependencies: the TLS support is built in, so it does not need OpenSSL.

## Installation

```sh
git clone https://github.com/fernandocanizo/vega.git
cd vega
just install
```

`just install` builds a release binary and copies it to `~/.local/bin/vega`. Make sure `~/.local/bin` is in your `PATH`, then check:

```sh
vega --version
```

Without `just`, or without GNU `install`, build and copy the binary yourself:

```sh
cargo build --release -p vega
cp target/release/vega ~/.local/bin/    # or any directory in your PATH
```

## Configuration

Settings are read in this order: command line flag, environment variable, then config file.

| Setting         | Flag           | Environment variable      | Config file            |
| --------------- | -------------- | ------------------------- | ---------------------- |
| Endpoint URL    | `--uri`        | `VEGA_GRAPHQL_URI`        | `uri` in `config.toml` |
| API key         | none           | `VEGA_GRAPHQL_KEY`        | not supported          |
| API key header  | `--key-header` | `VEGA_GRAPHQL_KEY_HEADER` | not supported          |
| Other headers   | none           | `VEGA_GRAPHQL_HEADERS`    | not supported          |

Secrets have no flag on purpose, and `VEGA_GRAPHQL_HEADERS` holds one `Name: value` per line. See [Authentication](docs/authentication.md) for the recipes.

Files follow the [XDG base directory specification](https://specifications.freedesktop.org/basedir/latest/):

- Config: `$XDG_CONFIG_HOME/vega/config.toml` (default `~/.config/vega/config.toml`)
- Schema cache: `$XDG_CACHE_HOME/vega/` (default `~/.cache/vega/`)

Example `config.toml`:

```toml
uri = "https://example.com/graphql"
```

You do not have to write the file by hand. When the terminal UI starts and there is no `config.toml`, Vega creates one that lists every setting, commented out and showing its default: uncomment a line to change it. A file from an older version that has no `[tui]` table gets that part added at the end; what was in the file is not changed. Vega leaves the file alone once it has a `[tui]` table (also a commented-out one), so keep that line if you do not want the part back. The `--search`, `--describe`, `--query` and `--run` commands never write the file.

Saving or deleting a profile keeps the comments of the file where they are. A new profile is written at the end of the file.

### Symbols and borders

The terminal UI draws markers, separators and borders with symbols that not every terminal or font can show. The `[tui]` table of `config.toml` changes them. It is read when the terminal UI starts; there is no flag or environment variable for it.

```toml
[tui]
charset = "auto"        # auto | unicode | ascii
borders = "rounded"     # plain | rounded | double | thick | ascii

[tui.symbols]
selected = "■"
unselected = "□"
```

- `charset`: which built-in symbols to use. `auto` (the default) uses ASCII when the locale (`LC_ALL`, `LC_CTYPE` or `LANG`, the first one set) is not UTF-8 or `TERM` is `linux` or `dumb`, and Unicode otherwise. `unicode` and `ascii` force one.
- `borders`: the style of the window borders, always a complete set. The default is `rounded`. In ASCII mode the borders are `ascii` whatever this says.
- `[tui.symbols]`: replaces single symbols. In ASCII mode only the ones that are ASCII are used, so the same file works on every terminal.

A terminal cannot tell Vega whether its font has a symbol. If one looks wrong (too wide, shifted, or a box), replace it here.

| Key | Default | ASCII | Where it is drawn |
| --- | --- | --- | --- |
| `selected` | `✓` | `x` | a selected field or optional argument |
| `unselected` | `·` | `.` | an unselected one |
| `required` | `▪` | `*` | a required argument |
| `bullet` | `•` | `-` | a row of a tree that is only for reading |
| `fold_closed` | `▸` | `>` | a collapsed node |
| `fold_open` | `▾` | `v` | an expanded node |
| `recursive` | `↻` | `@` | a recursive type |
| `radio_on` | `●` | `*` | the current profile and the chosen authentication type |
| `radio_off` | `○` | `o` | the other authentication types |
| `mask` | `•` | `*` | each character of a hidden secret |
| `cursor` | `▏` | `_` | the cursor of the find line and of the connection fields |
| `truncated` | `…` | `~` | where text was cut to fit |
| `separator` | `·` | `\|` | between hints, in titles and in the status bar |
| `quote_open` | `‹` | `<` | before the choice shown for a variable |
| `quote_close` | `›` | `>` | after it |
| `points_at` | `←` | `<` | before the reason a variable value is not valid |
| `key_up` | `↑` | `^` | the Up key in hints and help |
| `key_down` | `↓` | `v` | the Down key |
| `key_left` | `←` | `<` | the Left key |
| `key_right` | `→` | `>` | the Right key |

A symbol must be a single character that takes one cell; with anything else the terminal UI does not start and says which key is wrong. An unknown key, or an unknown value for `charset` or `borders`, is an error that lists the valid ones.

## Profiles

A profile is a named server: an endpoint plus its credentials. The endpoint and the authentication kind are stored in `config.toml`; the secret goes to the OS keyring, never to a file. Saving needs a keyring (Secret Service on Linux, such as GNOME Keyring or KWallet).

- `Ctrl-P`: open the profile picker. `Enter` connects, `e` edits, `n` adds, `d` deletes (after `y`), `Esc` closes. Vega starts on the picker when no endpoint is configured and profiles are saved; `Ctrl-P` also works inside the connection modal.
- `Ctrl-S` in the connection modal (`Ctrl-K`): save the connection under the name typed in "Save as" and connect.
- `--profile NAME` or `VEGA_PROFILE=NAME`: start with that profile, also for `--search`, `--describe`, `--query` and `--run`.

See [Authentication](docs/authentication.md#saved-profiles) for the details.

## Usage

```sh
export VEGA_GRAPHQL_URI="https://example.com/graphql"
export VEGA_GRAPHQL_KEY="your-api-key"

vega                              # interactive browser
vega --search user                # operations and types whose name contains "user"
vega --describe Query.userRead    # definition, docs, arguments and return type
vega --search user --json         # machine readable output
vega --query Query.userRead --select id,name   # print the generated query and its variables
vega --query Query.users --select id,arg:role --var role=ADMIN   # opt in an optional argument and set a variable
vega --query Query.userRead --select id,name --var id=42 --run   # run it and print the response
vega --refresh                    # refetch the schema instead of using the cache
```

The first run fetches the schema; later runs use the cache. The cache age is shown in the status bar of the interactive browser (red after 24 hours) and as a warning on stderr for the command line flags. Press `?` or `F1` inside the browser to see the keys of the pane you are in, followed by the ones that work everywhere. The focused pane also shows its main keys in the top right corner of its border, and they change while you edit a variable. While you type a value the cursor moves inside it: `←`/`→` by character, `Alt-B`/`Alt-F` by word, `Home`/`End` to the ends; `Ctrl-W` deletes back to the previous space, `Alt-D` to the end of the word and `Ctrl-U` the whole value. `F1` lists these keys (`?` is typed into the value there). The foot of the Variables pane says how to write the highlighted variable (for an input object, its fields and their types) and, in red, why the value typed so far cannot be sent.

### Copy and paste

`Ctrl-C` copies the query you are building as a plain GraphQL document, with real line breaks, ready to paste into an editor. `Ctrl-J` copies it with the variables you have set as the JSON body of a GraphQL request. JSON cannot hold raw line breaks inside a string, so the query appears there with `\n` escapes:

```json
{
  "query": "query UserRead($id: ID!) {\n  userRead(id: $id) {\n    id\n  }\n}",
  "variables": {
    "id": "42"
  }
}
```

Paste it into a file and send it with `curl -H 'Content-Type: application/json' -H "X-API-Key: $VEGA_GRAPHQL_KEY" -d @body.json "$VEGA_GRAPHQL_URI"`. With the Response pane focused (after running a query), `Ctrl-C` copies the response as the pane shows it: the errors first, then the data. A response over 10,000 lines is copied capped, and the status bar says so. Headers are never part of any copy. In the JSON copy, variables that are unset or invalid are left out, and the status bar says how many; the plain copy has no variables.

To bring a query in, paste it with your terminal's paste (usually `Ctrl-Shift-V`, or a middle click) while you are composing a query or looking at the results. It can be a bare GraphQL operation or a JSON body with `query`, `variables` and `operationName`. Vega keeps only what the schema knows, fills the variables by where they are used, and regenerates the query, so it looks like one you built by selecting fields. The first root field that exists in the schema is used, aliases and directives are dropped, and the status bar counts what was discarded. If it would replace a selection, Vega asks first. Anything that is not a query keeps going to the search box, or into the variable you are editing.

### Caveats

- Copying uses the OSC 52 escape sequence: the terminal puts the text on the clipboard, which is what makes it work over SSH. A terminal that ignores OSC 52 copies nothing, and Vega cannot tell. [kitty, Alacritty, WezTerm and foot support it](https://github.com/ojroques/vim-oscyank/blob/main/README.md); some terminals only do in recent versions or when a setting allows it, so check yours. You can test it with `printf '\e]52;c;%s\a' "$(printf hello | base64)"` and then paste.
- In tmux, set `set -g set-clipboard on` in `~/.tmux.conf`, otherwise tmux drops the sequence.
- The clipboard is outside Vega: variable values you copy with `Ctrl-J` can end up in a clipboard manager's history, so be careful with values that are secrets.
- Pasting into Vega relies on your terminal's own paste (bracketed paste), so it works the same locally, over SSH and in tmux. Vega never reads the clipboard itself.

### Try it with a public server!

Vega needs no configuration to start, so you can point it at a public GraphQL API. Here's a couple that work without credentials:

```sh
# Countries: small and easy to browse
vega --uri https://countries.trevorblades.com/graphql
vega --uri https://countries.trevorblades.com/graphql --search country
vega --uri https://countries.trevorblades.com/graphql --query Query.country --select name,capital --var code=AR --run

# Rick and Morty: a larger schema with pagination and filters
vega --uri https://rickandmortyapi.com/graphql
vega --uri https://rickandmortyapi.com/graphql --search character
vega --uri https://rickandmortyapi.com/graphql --query Query.character --select name,species --var id=1 --run
```

[APIs-guru/graphql-apis](https://github.com/APIs-guru/graphql-apis) keeps a longer list of public GraphQL APIs. It does not say which ones need a key or have introspection disabled, so some will not work as they are: for a key or other headers, press `Ctrl-K` in the browser or see [Authentication](docs/authentication.md). Public endpoints also change or disappear, so these examples may stop working one day.

## Development

```sh
just hooks   # enable the git hooks (checks before every commit)
just check   # format check, clippy and tests, the same command CI runs
just fix     # apply formatting and fixable lint suggestions
```

Contributor and agent conventions are in [AGENTS.md](AGENTS.md). The design is in [docs/superpowers/specs](docs/superpowers/specs/).

## About the name

Vega borrows some ideas from [Altair](https://altairgraphql.dev/) and brings them to the command line, so its name is a nod to Altair.

The two names also belong to neighboring stars. Vega is the brightest star in Lyra and Altair is the brightest star in Aquila. Together with Deneb, the brightest star in Cygnus, they form the Summer Triangle, an asterism that is easy to spot in the northern hemisphere's summer sky. Vega and Altair are the close pair of the three, at about 25 and 17 light-years from the Sun.

Their names come from Arabic: Vega from *an-nasr al-wāqi'* ("the falling eagle") and Altair from *al-nasr aṭ-ṭā'ir* ("the flying eagle"). In the East Asian legend celebrated at Qixi and Tanabata, Vega is the Weaver Girl and Altair the Cowherd, kept apart by the Milky Way and allowed to meet once a year.

Vega is also a former and future pole star. Earth's axis slowly changes direction, a wobble called axial precession that takes about 26,000 years to complete a cycle, so the star nearest the north celestial pole changes over time. Vega was the pole star around 12,000 BCE and will be again in roughly 12,000 years, around 14,000 CE, when it will pass within about 5 degrees of the pole.

## License

GNU Affero General Public License, see [LICENSE](LICENSE).
