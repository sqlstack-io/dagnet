//! Bind the shared command table and variable precedence to the installed interpreter.
use dagnet_commands::argv::main::{parse_arguments::parse_arguments, read_table::read_table};
use dagnet_commands::argv::models::{
    ArgvSettings, Exit, ParserSpec, Run, Stream, TypeFailure, Value,
};
use dagnet_commands::argv::types::ArgvHost;
use dagnet_commands::person_login::main::run_login_invocation::run_login_invocation;
use dagnet_commands::person_login::models::LoginHost;
use dagnet_core::text::main::python_str_repr::python_str_repr;
use dagnet_project::effective::main::effective_vars::effective_vars;
use pyo3::prelude::{Bound, PyAny, PyAnyMethods, PyDictMethods, PyResult, Python, pyfunction};
use pyo3::types::{PyDict, PyInt};
use serde_json::json;
use std::sync::OnceLock;

const BUILD: &str = "build";
const JANITOR: &str = "janitor";
const INIT: &str = "init";
const DEBUG: &str = "debug";
const VARS: &str = "vars";
const ZERO: &str = "0";
const TERMINATOR: &str = "--";
const REMOVED_PROJECT: &str = "--project";
pub(super) const LOGIN_HOST: LoginHost = LoginHost {
    program: "dgn",
    product: "DagNet",
    server_key: "[control] server",
    key_env: "DAGNET_API_KEY",
    credentials: dagnet_cli::person_login::models::CredentialStore {
        service: "dagnet-cli",
        directory: ".config/dagnet/credentials",
    },
};

struct Host<'py>(Python<'py>);

impl ArgvHost for Host<'_> {
    fn convert(&mut self, converter: &str, text: &str) -> Result<Value, TypeFailure> {
        match converter {
            "parse_cli_vars" => Value::merge_vars(&[text])
                .map(|_| Value::Str(text.to_owned()))
                .map_err(TypeFailure::ArgumentType),
            "int" => self
                .0
                .get_type::<PyInt>()
                .call1((text,))
                .and_then(|value| value.str())
                .map(|s| Value::Int(s.to_string()))
                .map_err(|_| TypeFailure::Invalid),
            _ => Err(TypeFailure::Invalid),
        }
    }
    fn repr(&self, text: &str) -> String {
        python_str_repr(text)
    }
    fn program_version(&mut self) -> String {
        env!("CARGO_PKG_VERSION").to_owned()
    }
}

fn command_table() -> Result<ParserSpec, serde_json::Error> {
    let groups = json!([{"title":"positional arguments"},{"title":"options"}]);
    let directory = json!({"kind":"store","options":["--project-dir"],"dest":"project_dir","default":{"suppress":true},"group":1});
    let mut commands: Vec<serde_json::Value> = Vec::new();
    for command in [BUILD, "plan", JANITOR, INIT, DEBUG] {
        let mut actions = vec![directory.clone()];
        for name in ["help", "debug", "no_color"] {
            actions.push(json!({"shared":name}));
        }
        if command != INIT {
            actions.extend([json!({"shared":"json"}), json!({"shared":"target"})]);
        }
        if command == JANITOR {
            actions.push(
                json!({"kind":"store","options":["--job"],"dest":"job","default":null,"group":1}),
            );
        } else if !matches!(command, INIT | DEBUG) {
            for name in ["select", "select_file", "exclude", "job_settings", "vars"] {
                actions.push(json!({"shared":name}));
            }
            if command == BUILD {
                actions.extend([
                    json!({"shared":"concurrency"}),
                    json!({"shared":"fail_fast"}),
                ]);
            }
        }
        if matches!(command, BUILD | "plan") {
            actions.push(json!({"kind":"append","options":["--resources"],"dest":"resources","default":[],"group":1,
                "metavar":"VALUE[@SELECTOR]","help":"override a profile or key=value amounts on selected sized assets; repeat for later overrides"}));
            let help = if command == BUILD {
                "run the selected job of this published snapshot on the server instead of building the checkout"
            } else {
                "show what the selected job of this published snapshot would build on the server now"
            };
            actions.push(json!({"kind":"store","options":["--snapshot"],"dest":"snapshot","default":null,"group":1,"help":help}));
            actions.push(json!({"kind":"store","options":["--server"],"dest":"login_server","group":1,
                "help":"DagNet server origin for --snapshot (defaults to DAGNET_CONTROL_SERVER or project control settings)"}));
            for name in ["login_ca", "person_location", "allow_http_login"] {
                actions.push(json!({"shared":name}));
            }
        }
        let switches: &[&str] = match command {
            INIT => &[],
            DEBUG => &["verbose"],
            JANITOR => &["auto-approve", "scan-store"],
            BUILD | "plan" => &["reuse", "no-audits"],
            _ => &["no-audits"],
        };
        for flag in switches {
            actions.push(json!({"kind":"store_true","options":[format!("--{flag}")],"dest":flag.replace('-',"_"),"nargs":0,"const":true,"default":false,"group":1}));
        }
        commands.push(json!({"name":command,"parser":{"prog":format!("dgn {command}"),"groups":groups,"actions":actions}}));
    }
    commands.extend(serde_json::from_str::<Vec<serde_json::Value>>(
        include_str!("service_commands.json"),
    )?);
    Ok(read_table(
        &json!({"prog":"dgn","groups":groups,"actions":[{"shared":"help"},
        {"kind":"version","options":["--version","-V"],"dest":"version","nargs":0,"default":{"suppress":true},"version":"dgn {version}","group":1},
        directory,{"shared":"root_debug"},{"shared":"root_no_color"},
        {"kind":"parsers","dest":"command","required":true,"nargs":"A...","group":0,"parsers":commands}]}),
    ))
}

#[pyfunction]
pub(crate) fn dispatch_cli_arguments<'py>(
    py: Python<'py>,
    argv: Vec<String>,
    columns: i64,
    use_color: bool,
) -> PyResult<(Option<Bound<'py, PyDict>>, Option<i64>)> {
    static ROOT: OnceLock<Result<ParserSpec, serde_json::Error>> = OnceLock::new();
    let parser = ROOT
        .get_or_init(command_table)
        .as_ref()
        .map_err(|e| pyo3::exceptions::PyRuntimeError::new_err(e.to_string()))?;
    let settings = ArgvSettings { columns, use_color };
    let outcome = parse_arguments(
        Run::new(&settings, &mut Host(py)),
        (parser, Vec::new()),
        &argv,
        |run, parser, (args, unknown)| {
            if argv
                .iter()
                .take_while(|arg| *arg != TERMINATOR)
                .any(|arg| arg == REMOVED_PROJECT || arg.starts_with("--project="))
            {
                return Err(run.error(parser, "unrecognized arguments: --project"));
            }
            if !unknown.is_empty() {
                if args.has("select")
                    && let Some(command) = run.selection_error(&parser.prog, &argv, &unknown)
                {
                    let prog = run.command_prog.as_deref().unwrap_or(&parser.prog);
                    let status = run.host.usage_exit(prog);
                    run.write(
                        Stream::Stderr,
                        format!("{prog}: error: selectors need --select. Run: {command}\n"),
                    );
                    return Err(Exit(status));
                }
                return Err(run.error(
                    parser,
                    &format!("unrecognized arguments: {}", unknown.join(" ")),
                ));
            }
            if let Value::Int(n) = args.value("concurrency")
                && (n.starts_with('-') || n == ZERO)
            {
                return Err(run.error(parser, "--concurrency must be >= 1"));
            }
            Ok(args)
        },
    );
    let sys = py.import("sys")?;
    for (stream, text) in outcome.writes {
        let target = match stream {
            Stream::Stderr => "stderr",
            Stream::Stdout => "stdout",
        };
        sys.getattr(target)?.call_method1("write", (text,))?;
    }
    let mut args = match outcome.parsed {
        Err(status) => return Ok((None, Some(status))),
        Ok(args) => args,
    };
    let command = dagnet_commands::argv::main::text::text(&args, "command");
    if matches!(
        command.as_deref(),
        Some("runs" | "logs" | "location" | "location-worker" | "publish")
    ) || matches!(command.as_deref(), Some(BUILD | "plan"))
        && dagnet_commands::argv::main::text::text(&args, "snapshot").is_some()
    {
        args = match dagnet_commands::person_login::main::resolve_control::resolve_control(
            LOGIN_HOST, args,
        ) {
            Ok(resolved) => resolved,
            Err(error) => {
                sys.getattr("stderr")?
                    .call_method1("write", (format!("dgn: {error}\n"),))?;
                return Ok((None, Some(2)));
            }
        };
    }
    if command.as_deref() == Some("sandbox-worker") {
        let executable =
            std::path::absolute(sys.getattr("argv")?.get_item(0)?.extract::<String>()?)?;
        let result = py.detach(|| super::remote::run(&args, executable));
        if let Err(error) = result {
            sys.getattr("stderr")?
                .call_method1("write", (format!("dgn: {error}\n"),))?;
            return Ok((None, Some(1)));
        }
        return Ok((None, Some(0)));
    }
    if matches!(command.as_deref(), Some("dev" | "sensor")) {
        let interpreter = std::path::PathBuf::from(sys.getattr("executable")?.extract::<String>()?);
        if command.as_deref() == Some("sensor") {
            let code = py.detach(|| super::sensor::run(&args, &interpreter));
            return Ok((None, code.map(i64::from)));
        }
        let executable =
            std::path::absolute(sys.getattr("argv")?.get_item(0)?.extract::<String>()?)?;
        let code = py.detach(|| {
            crate::bindings::_helpers::development::command::run(&args, (interpreter, executable))
        });
        return Ok((None, Some(i64::from(code))));
    }
    if let Some(code) = py.detach(|| {
        run_login_invocation(LOGIN_HOST, &args)
            .or_else(|| {
                dagnet_commands::person_login::main::run_snapshot_build::run_snapshot_build(
                    LOGIN_HOST, &args,
                )
            })
            .or_else(|| super::runs::read(LOGIN_HOST, &args))
            .or_else(|| super::store::control(&args))
    }) {
        return Ok((None, Some(i64::from(code))));
    }
    let fields = PyDict::new(py);
    for (key, value) in args.entries {
        match value {
            Value::None => fields.set_item(key, py.None())?,
            Value::Bool(b) => fields.set_item(key, b)?,
            Value::EmptyDict => fields.set_item(key, PyDict::new(py))?,
            Value::Str(text) if key == VARS => {
                fields.set_item(key, py.import("json")?.call_method1("loads", (text,))?)?
            }
            Value::Str(text) | Value::Path(text) => fields.set_item(key, text)?,
            Value::Int(n) => fields.set_item(key, py.get_type::<PyInt>().call1((n,))?)?,
            Value::List(items) => {
                let words: Vec<String> = items
                    .into_iter()
                    .map(|item| match item {
                        Value::Str(text) => Ok(text),
                        _ => Err(pyo3::exceptions::PyTypeError::new_err(
                            "Expected a selector",
                        )),
                    })
                    .collect::<PyResult<_>>()?;
                fields.set_item(key, words)?;
            }
            Value::Host(_) => {
                return Err(pyo3::exceptions::PyTypeError::new_err(
                    "Unexpected host argument",
                ));
            }
        }
    }
    if let (Some(files), Some(selected)) =
        (fields.get_item("select_file")?, fields.get_item("select")?)
    {
        let mut selectors = selected.extract::<Vec<String>>()?;
        for file in files.extract::<Vec<String>>()? {
            let text = std::fs::read_to_string(&file)
                .map_err(|e| pyo3::exceptions::PyOSError::new_err(format!("{file}: {e}")))?;
            selectors.extend(
                dagnet_cli::dispatch::main::selector_file_selectors::selector_file_selectors(&text),
            );
        }
        fields.set_item("select", selectors)?;
    }
    Ok((Some(fields), None))
}

#[pyfunction]
pub(crate) fn effective_config_vars<'py>(
    py: Python<'py>,
    layers: Vec<Bound<'py, PyDict>>,
) -> PyResult<Bound<'py, PyDict>> {
    let mut rows: Vec<Vec<(String, Bound<'py, PyAny>)>> = Vec::new();
    for layer in layers {
        rows.push(
            layer
                .iter()
                .map(|(key, value)| Ok((key.extract::<String>()?, value)))
                .collect::<PyResult<Vec<_>>>()?,
        );
    }
    let merged = PyDict::new(py);
    for (key, value) in effective_vars(&rows.iter().map(Vec::as_slice).collect::<Vec<_>>()) {
        merged.set_item(
            &key,
            super::environment::expand(&format!("vars.{key}"), value)?,
        )?;
    }
    Ok(merged)
}
