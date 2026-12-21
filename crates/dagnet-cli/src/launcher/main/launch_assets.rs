//! Parse the standalone command using the same table reader and usage rules as the SQL host.

use crate::argv::main::{normalize_selection::normalize_selection, read_table::read_table};
use crate::argv::models::Run;
use crate::argv::models::{ArgvOutcome, ArgvSettings, Namespace, ParserSpec};
use crate::launcher::constants::JANITOR;
use crate::launcher::models::AssetHost;
use serde_json::json;
use std::sync::OnceLock;

pub fn launch_assets(argv: Vec<String>, settings: ArgvSettings) -> ArgvOutcome {
    static ROOT: OnceLock<ParserSpec> = OnceLock::new();
    let parser = ROOT.get_or_init(command_table);
    let mut run = Run {
        settings: &settings,
        host: &mut AssetHost,
        writes: Vec::new(),
        command_prog: None,
        usage_failure: None,
        given: Default::default(),
    };
    let parsed = run
        .parse_known_args(parser, argv, Namespace::default())
        .and_then(|(mut args, mut unknown)| {
            if args.has("positional_select") {
                (args, unknown) = normalize_selection(args, unknown);
            }
            if !unknown.is_empty() {
                return Err(run.error(
                    parser,
                    &format!("unrecognized arguments: {}", unknown.join(" ")),
                ));
            }
            Ok(args)
        })
        .map_err(|exit| exit.0);
    ArgvOutcome {
        writes: run.writes,
        parsed,
        usage_failure: run.usage_failure,
        given: run.given,
    }
}

fn command_table() -> ParserSpec {
    let groups = json!([{"title":"positional arguments"},{"title":"options"}]);
    let mut commands: Vec<serde_json::Value> = Vec::new();
    for command in ["build", "plan", JANITOR] {
        let mut actions = vec![
            json!({"shared":"help"}),
            json!({"shared":"json"}),
            json!({"kind":"store","options":["--project"],"dest":"project","default":"dagnet.toml","group":1}),
        ];
        let mut mutex: Vec<bool> = Vec::new();
        if command == JANITOR {
            mutex.push(true);
            for name in ["target", "job"] {
                actions.push(json!({"kind":"store","options":[format!("--{name}")],"dest":name,"mutex_group":0,"group":1}));
            }
            for flag in ["auto-approve", "scan-store"] {
                actions.push(json!({"kind":"store_true","options":[format!("--{flag}")],"dest":flag.replace('-',"_"),"nargs":0,"const":true,"default":false,"group":1}));
            }
        } else {
            actions.extend([json!({"shared":"target","required":true}),
                json!({"kind":"store","options":["--params"],"dest":"params","default":"{}","group":1}),
                json!({"kind":"store","options":["--job"],"dest":"job","help":"select a job and apply its settings","group":1}),
                json!({"kind":"store_true","options":["--no-cache"],"dest":"no_cache","nargs":0,"const":true,"default":false,"group":1})]);
            for name in [
                "select",
                "select_file",
                "exclude",
                "job_settings",
                "positional_select",
            ] {
                actions.push(json!({"shared": name}));
            }
        }
        commands.push(json!({"name":command,"parser":{"prog":format!("dgn {command}"),"groups":groups,"mutex_groups":mutex,"actions":actions}}));
    }
    read_table(
        &json!({"prog":"dgn","groups":groups,"actions":[{"shared":"help"},
        {"kind":"parsers","dest":"command","required":true,"nargs":"A...","group":0,"parsers":commands}]}),
    )
}
