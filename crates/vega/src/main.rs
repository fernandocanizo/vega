mod cli;
mod output;
mod schema_source;
mod tui;

use std::path::PathBuf;

use anyhow::Context;
use clap::Parser;
use vega_core::config::{self, AuthInput, FileConfig, Settings};
use vega_core::querygen::GeneratedQuery;
use vega_core::schema::{Root, Schema};
use vega_core::secrets::KeyringStore;
use vega_core::selection::{self, OperationRef, Selection};
use vega_core::variables::{self, State, Values};
use vega_core::{cache, client, describe, profile, querygen, response, search, xdg};

use crate::cli::Cli;

/// Something worth telling the user about the profile in use.
#[derive(Clone, Copy)]
enum ProfileWarning {
    MissingCredentials,
    CredentialsWithheld,
}

impl ProfileWarning {
    /// `name` is printed as given, so the caller decides on any quoting.
    fn message(self, name: &str) -> String {
        match self {
            Self::MissingCredentials => format!("no stored credentials found for profile {name}"),
            Self::CredentialsWithheld => format!(
                "credentials of profile {name} not sent: the endpoint differs from the profile's"
            ),
        }
    }
}

/// Writes to stdout. A closed pipe (`vega ... | head`) ends the process quietly, as the reader
/// asked; any other write error is returned.
fn print_text(text: &str) -> anyhow::Result<()> {
    use std::io::Write;
    let mut stdout = std::io::stdout().lock();
    match stdout
        .write_all(text.as_bytes())
        .and_then(|()| stdout.flush())
    {
        Err(error) if error.kind() == std::io::ErrorKind::BrokenPipe => std::process::exit(0),
        result => Ok(result.context("writing to stdout")?),
    }
}

fn print_line(text: &str) -> anyhow::Result<()> {
    print_text(&format!("{text}\n"))
}

fn env_var(name: &str) -> Option<String> {
    std::env::var(name).ok()
}

fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();
    let one_shot = cli.search.is_some() || cli.describe.is_some() || cli.query.is_some();

    let env_uri = env_var("VEGA_GRAPHQL_URI");
    let profile_name = cli
        .profile
        .clone()
        .or_else(|| env_var("VEGA_PROFILE"))
        .map(|name| name.trim().to_string())
        .filter(|name| !name.is_empty());
    let has_endpoint = [cli.uri.as_deref(), env_uri.as_deref()]
        .into_iter()
        .flatten()
        .any(|uri| !uri.is_empty());
    let mut file_config = match xdg::config_dir() {
        // The terminal UI always reads the file: its `[tui]` table says how to draw.
        Some(dir) if profile_name.is_some() || !has_endpoint || !one_shot => {
            config::load_file_config(&dir)?
        }
        _ => FileConfig::default(),
    };
    let tui_config = file_config.tui.clone();
    let auth = AuthInput {
        key: env_var("VEGA_GRAPHQL_KEY"),
        key_header: cli
            .key_header
            .clone()
            .or_else(|| env_var("VEGA_GRAPHQL_KEY_HEADER")),
        headers: env_var("VEGA_GRAPHQL_HEADERS"),
    };
    let env_credentials = auth.key.as_deref().is_some_and(|k| !k.is_empty())
        || auth
            .headers
            .as_deref()
            .is_some_and(|h| !h.trim().is_empty());
    let mut warning = None;
    let connected = match &profile_name {
        Some(name) => {
            // Environment credentials replace the stored ones, so the keyring stays shut.
            let connected = if env_credentials {
                profile::connect_without_secret(&file_config, name)
            } else {
                profile::connect(&file_config, &KeyringStore, name)
            }
            .map_err(|error| {
                let hint = if matches!(error, profile::ProfileError::Secret(_)) {
                    " (VEGA_GRAPHQL_URI and VEGA_GRAPHQL_KEY work without the keyring)"
                } else {
                    ""
                };
                anyhow::Error::new(error).context(format!("cannot use profile `{name}`{hint}"))
            })?;
            if connected.missing_credentials && !env_credentials {
                warning = Some(ProfileWarning::MissingCredentials);
            }
            // The profile sits between the environment and the top-level `uri`.
            file_config.uri = None;
            Some(connected)
        }
        None => None,
    };
    // The terminal UI can start with no endpoint (it opens the connection modal); the
    // one-shot commands cannot.
    let mut settings =
        config::resolve_settings_partial(cli.uri.clone(), env_uri, auth, file_config)?;
    if let Some(connected) = connected {
        let merged = config::with_profile(settings, connected.settings, env_credentials);
        if merged.credentials_withheld {
            warning = Some(ProfileWarning::CredentialsWithheld);
        }
        settings = merged.settings;
    }
    if one_shot && settings.uri.is_empty() {
        return Err(config::ConfigError::MissingUri.into());
    }

    let cache_dir = xdg::cache_dir()
        .context("cannot locate the cache directory: set XDG_CACHE_HOME or HOME")?;
    if !one_shot {
        // Best effort: the settings are documented in the file for the user to find, and
        // the UI starts just the same on a machine where the file cannot be written.
        if let Some(dir) = xdg::config_dir() {
            let _ = vega_core::template::ensure(&dir);
        }
        let detected = tui::symbols::detect(
            env_var("LC_ALL").as_deref(),
            env_var("LC_CTYPE").as_deref(),
            env_var("LANG").as_deref(),
            env_var("TERM").as_deref(),
        );
        let startup = tui::Startup {
            symbols: tui::symbols::resolve(&tui_config, detected)?,
            notice: profile_name
                .as_deref()
                .zip(warning)
                .map(|(name, warning)| warning.message(name)),
            profile_name,
        };
        return start_tui(&cli, settings, cache_dir, startup);
    }
    // The terminal UI shows the warning itself; the one-shot commands print it.
    if let Some((name, warning)) = profile_name.as_deref().zip(warning) {
        eprintln!("warning: {}", warning.message(&format!("`{name}`")));
    }
    let cache_file = cache::cache_path(&cache_dir, &settings.uri);
    let entry = schema_source::load_or_fetch(&settings, &cache_file, cli.refresh)?;
    let age = entry.age_secs(cache::now_secs());
    let schema = &entry.response.data.schema;

    if cache::is_stale(age) {
        eprintln!(
            "warning: the schema cache for {} was fetched {} ago; run with --refresh to update it",
            settings.uri,
            cache::format_age(age)
        );
    }
    if let Some(text) = &cli.search {
        let hits = search::search(schema, text);
        if cli.json {
            print_line(&serde_json::to_string_pretty(&hits)?)?;
        } else {
            print_text(&output::hits_text(&hits))?;
        }
    } else if let Some(target) = &cli.describe {
        let detail = describe::detail(schema, target)?;
        if cli.json {
            print_line(&serde_json::to_string_pretty(&detail)?)?;
        } else {
            print_text(&describe::render_text(&detail))?;
        }
    } else if let Some(target) = &cli.query {
        let args = QueryArgs {
            target,
            select: cli.select.as_deref(),
            vars: &cli.vars,
            json: cli.json,
            run: cli.run,
            yes: cli.yes,
        };
        print_query(schema, &settings, &args)?;
    }
    Ok(())
}

/// Starts the terminal UI. The schema is loaded inside it, in the background, so a
/// missing endpoint or a failing server never stops it from opening.
fn start_tui(
    cli: &Cli,
    settings: Settings,
    cache_dir: PathBuf,
    startup: tui::Startup,
) -> anyhow::Result<()> {
    let entry = if settings.uri.is_empty() || cli.refresh {
        None
    } else {
        match cache::load(&cache::cache_path(&cache_dir, &settings.uri)) {
            Ok(entry) => entry,
            Err(e) => {
                eprintln!("warning: ignoring unusable cache ({e}); fetching a fresh schema");
                None
            }
        }
    };
    tui::run(entry, settings, cache_dir, xdg::config_dir(), startup)
}

struct QueryArgs<'a> {
    target: &'a str,
    select: Option<&'a str>,
    vars: &'a [String],
    json: bool,
    run: bool,
    yes: bool,
}

fn print_query(schema: &Schema, settings: &Settings, args: &QueryArgs) -> anyhow::Result<()> {
    let target = args.target;
    let operation = OperationRef::parse(schema, target).with_context(|| {
        format!("operation `{target}` not found: use Query.<field>, Mutation.<field> or Subscription.<field>")
    })?;
    let selection = match args.select {
        Some(text) => selection::parse_select(schema, &operation, text)?,
        None => Selection::default(),
    };
    let query = querygen::generate(schema, &operation, &selection)?;
    let values = parse_vars(&query, args.vars)?;
    let mut states = Vec::new();
    for def in &query.variables {
        let typed = values.get(&def.path).map(String::as_str);
        let state = variables::state(schema, def, typed);
        // A missing required value is only listed (running is what needs it).
        if let (State::Invalid(reason), Some(_)) = (&state, typed) {
            anyhow::bail!("variable ${}: {reason}", def.name);
        }
        states.push(state);
    }
    if args.run {
        return run_query(schema, settings, &operation, &query, &values, args);
    }
    if args.json {
        print_line(&serde_json::to_string_pretty(&output::query_json(
            &query, &states,
        )?)?)?;
    } else {
        print_text(&output::query_text(&query, &states))?;
    }
    Ok(())
}

/// Sends the operation and prints the response. Everything that can be checked locally is
/// checked before anything is sent.
fn run_query(
    schema: &Schema,
    settings: &Settings,
    operation: &OperationRef,
    query: &GeneratedQuery,
    values: &Values,
    args: &QueryArgs,
) -> anyhow::Result<()> {
    if operation.root == Root::Subscription {
        anyhow::bail!("subscriptions cannot be run (they need WebSockets)");
    }
    let variables = variables::to_json(schema, &query.variables, values)
        .map_err(|problem| anyhow::anyhow!("cannot run: variable {problem}"))?;
    if operation.root == Root::Mutation && !args.yes {
        confirm_mutation(&query.operation_name)?;
    }
    let body = client::operation_body(&query.operation_name, &query.text, &variables);
    let response = client::execute(&settings.uri, &settings.headers, &body)
        .with_context(|| format!("running {} on {}", query.operation_name, settings.uri))?;
    if args.json {
        print_line(&serde_json::to_string_pretty(&output::run_json(
            query, &response,
        ))?)?;
    } else {
        print_line(&response::pretty_body(&response.body))?;
    }
    let view = response::view(&response);
    if !view.ok() {
        anyhow::bail!("{}", output::run_failure(&view));
    }
    Ok(())
}

/// Asks on the terminal; without one, a mutation needs `--yes`.
fn confirm_mutation(name: &str) -> anyhow::Result<()> {
    use std::io::{IsTerminal, Write};
    if !std::io::stdin().is_terminal() {
        anyhow::bail!("refusing to run mutation {name} without a terminal: pass --yes to confirm");
    }
    eprint!("Run mutation {name}? y/N ");
    std::io::stderr().flush()?;
    let mut answer = String::new();
    std::io::stdin().read_line(&mut answer)?;
    if answer.trim().eq_ignore_ascii_case("y") {
        Ok(())
    } else {
        anyhow::bail!("cancelled")
    }
}

/// Matches each `NAME=VALUE` with the variable of that name in the generated query.
fn parse_vars(query: &GeneratedQuery, vars: &[String]) -> anyhow::Result<Values> {
    let mut values = Values::new();
    for item in vars {
        let (name, value) = item
            .split_once('=')
            .with_context(|| format!("--var `{item}`: expected NAME=VALUE"))?;
        let name = name.trim_start_matches('$');
        let def = query
            .variables
            .iter()
            .find(|variable| variable.name == name)
            .with_context(|| {
                let known: Vec<&str> = query.variables.iter().map(|v| v.name.as_str()).collect();
                format!(
                    "--var `{name}`: no such variable in this query (variables: {})",
                    if known.is_empty() {
                        "none".to_string()
                    } else {
                        known.join(", ")
                    }
                )
            })?;
        values.insert(def.path.clone(), value.to_string());
    }
    Ok(values)
}
