//! Supply the installed host's paths and provider declarations to the project commands.
use dagnet_project::debug_report::main::{
    debug_config_files::debug_config_files, debug_provider_lines::debug_provider_lines,
    debug_runtime_lines::debug_runtime_lines, project_lines::project_lines,
    setting_rows::setting_rows,
};
use dagnet_project::debug_report::models::{DebugLine, DebugProvider, DebugRuntime};
use dagnet_project::init_command::main::{
    init_project_name::init_project_name, scaffold_blank_project::scaffold_blank_project,
};
use dagnet_project::standalone::main::{check_project::check_project, check_run::check_run};
use pyo3::exceptions::{PyOSError, PyValueError};
use pyo3::prelude::{Bound, PyModule, PyModuleMethods, PyResult, pyfunction};
use pyo3::wrap_pyfunction;
use serde_json::{Value, json};
use std::path::PathBuf;

const PROJECT: &str = "dagnet_project.toml";
const LOCAL: &str = "dagnet_local.toml";
type Provider = (String, Vec<(String, bool)>);

#[pyfunction]
fn init_project(root: PathBuf) -> PyResult<String> {
    match root.join(PROJECT).symlink_metadata() {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
        Err(e) => return Err(e.into()),
        Ok(_) => {
            return Err(PyValueError::new_err(format!(
                "{PROJECT} already exists in this directory"
            )));
        }
    }
    let name = init_project_name(
        root.file_name()
            .and_then(|s| s.to_str())
            .ok_or_else(|| PyValueError::new_err("Expected a project directory name"))?,
    );
    let config = format!(
        "name = {}\ndefault_target = \"dev\"\n\n[targets.dev]\nartifact_store = \"file://.dagnet/artifacts\"\n",
        json!(name)
    );
    scaffold_blank_project(
        &root,
        (PROJECT, &config),
        &[
            "python/nodes",
            "python/providers",
            "orchestration/jobs",
            "orchestration/sensors",
        ],
        ".env\n",
    )
    .map_err(|e| PyOSError::new_err(format!("{}: {}", e.path.display(), e.error)))?;
    Ok(name)
}

#[pyfunction]
fn provider_variables(declaration: &str) -> PyResult<Vec<String>> {
    let class: Value =
        serde_json::from_str(declaration).map_err(|e| PyValueError::new_err(e.to_string()))?;
    Ok(setting_rows(&class)
        .into_iter()
        .filter_map(|row| row["env"].as_str().map(str::to_owned))
        .collect())
}

fn lines(rows: Vec<DebugLine>) -> Vec<Value> {
    rows.into_iter()
        .map(|line| {
            let mut row = json!({"label":line.label,"message":line.message});
            if let Some(status) = line.status {
                row["status"] = json!(status.label());
            }
            if let Some(message) = line.status_message {
                row["status_message"] = json!(message);
            }
            row
        })
        .collect()
}

#[pyfunction]
fn project_report(
    project: (PathBuf, String),
    runtime: (String, String, String),
    providers: Vec<Provider>,
    options: (Vec<String>, bool),
) -> String {
    let (root, name) = project;
    let (env, verbose) = options;
    let (python_version, python_path, os_info) = runtime;
    let runtime = DebugRuntime {
        version: Some(env!("CARGO_PKG_VERSION").to_owned()),
        python_version,
        python_path,
        os_info,
    };
    let files = debug_config_files(&root, PROJECT, LOCAL);
    let providers: Vec<_> = providers
        .into_iter()
        .map(|(name, secrets)| DebugProvider {
            name,
            secrets,
            from_env_file: env.clone(),
            class_name: String::new(),
            relative_path: String::new(),
        })
        .collect();
    let missing = providers
        .iter()
        .flat_map(|p| &p.secrets)
        .filter(|(_, set)| !*set)
        .count();
    json!({"success":true,"runtime":lines(debug_runtime_lines(&runtime,"dagnet version")),
        "configuration":lines(project_lines((&files.project_file.to_string_lossy(),files.local_file.as_deref().and_then(|p|p.to_str())),None,&name)),
        "providers":lines(debug_provider_lines(&providers,verbose,"dgn")),"missing_secrets":missing}).to_string()
}

fn validate_run(
    cron: Option<(&str, &str)>,
    starts_at: Option<&str>,
    resources: Option<toml::Value>,
) -> Result<(), dagnet_project::rules::models::Problem> {
    use dagnet_project::rules::models::Problem;
    if let Some((expr, zone)) = cron {
        dagnet_control::scheduler::main::parse_cron::parse_cron(expr, zone)
            .map_err(|e| Problem::plain(format!("schedule: {e}")).at("schedule.cron"))?;
    }
    if let Some(start) = starts_at {
        chrono::DateTime::parse_from_rfc3339(start).map_err(|_| {
            Problem::plain("schedule.starts_at must be an RFC 3339 timestamp")
                .at("schedule.starts_at")
        })?;
    }
    if let Some(written) = resources {
        let limits: dagnet_server::sandbox_workers::models::RunResources = written
            .try_into()
            .map_err(|e| Problem::plain(format!("container_limits: {e}")).at("container_limits"))?;
        limits
            .validate()
            .map_err(|e| Problem::plain(format!("container_limits: {e}")).at("container_limits"))?;
    }
    Ok(())
}

#[pyfunction]
fn project_limits(
    project: &str,
    local: Option<&str>,
    files: Vec<(String, String, bool)>,
    target: &Bound<'_, pyo3::PyAny>,
) -> PyResult<Vec<std::collections::BTreeMap<String, std::collections::BTreeMap<String, u32>>>> {
    use pyo3::prelude::PyAnyMethods;
    let limits = check_project(project, local).map_err(PyValueError::new_err)?;
    let target = target.extract::<String>()?;
    let mut jobs: std::collections::BTreeSet<String> = Default::default();
    files
        .iter()
        .map(|(path, text, group)| {
            check_run(
                (path, text),
                (*group, &mut jobs),
                (&limits, &target),
                validate_run,
            )
            .map_err(PyValueError::new_err)
        })
        .collect()
}

pub(crate) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(project_limits, module)?)?;
    module.add_function(wrap_pyfunction!(init_project, module)?)?;
    module.add_function(wrap_pyfunction!(provider_variables, module)?)?;
    module.add_function(wrap_pyfunction!(project_report, module)?)
}
