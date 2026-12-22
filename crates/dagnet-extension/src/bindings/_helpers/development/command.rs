//! The installed development command shares the terminal, shutdown and result handling.
use crate::bindings::_helpers::development::session::serve;
use dagnet_cli::dev_stop::models::{DevEnd, StopSwitch};
use dagnet_commands::{
    argv::models::Namespace,
    dev_screen::models::ScreenSetup,
    dev_session::main::run_development::run_development,
    screen_text::models::{DevHeader, Problem, ProblemLevel, ScreenFacts},
};
use std::{
    io::IsTerminal,
    path::{Path, PathBuf},
    sync::LazyLock,
};

static STOP: LazyLock<StopSwitch> = LazyLock::new(|| StopSwitch::new("dgn dev forced to stop"));

pub(crate) fn run(args: &Namespace, paths: (PathBuf, PathBuf)) -> i32 {
    run_development(
        args,
        ("dgn", &STOP),
        (configuration, screen),
        |(root, target), parts| async move {
            match serve((args, &STOP), (root, target), paths, parts).await {
                Ok(end) => end,
                Err(error) => DevEnd::NotStarted {
                    reason: error.to_string(),
                    explained: false,
                    next: vec![],
                },
            }
        },
    )
}

pub(crate) fn target(root: &Path, selected: Option<String>) -> Result<Option<String>, String> {
    let read = |path: &Path| -> Result<toml::Table, String> {
        std::fs::read_to_string(path)
            .map_err(|e| format!("{}: {e}", path.display()))?
            .parse()
            .map_err(|e: toml::de::Error| e.to_string())
    };
    let project = read(&root.join("dagnet_project.toml"))?;
    let path = root.join("dagnet_local.toml");
    let local = if path.is_file() {
        read(&path)?
    } else {
        toml::Table::new()
    };
    let target = selected.or_else(|| {
        local
            .get("default_target")
            .or_else(|| project.get("default_target"))
            .and_then(toml::Value::as_str)
            .map(str::to_owned)
    });
    if let Some(name) = &target
        && ![&local, &project]
            .iter()
            .any(|table| table.get("targets").and_then(|t| t.get(name)).is_some())
    {
        return Err(format!("Unknown target: {name}"));
    }
    Ok(target)
}
fn configuration(root: &Path, selected: Option<String>) -> Result<(String, String), Box<Problem>> {
    target(root, selected)
        .and_then(|name| name.ok_or_else(|| "Set default_target or pass --target".into()))
        .map(|name| (name, String::new()))
        .map_err(|why| {
            Box::new(Problem {
                level: ProblemLevel::Error,
                title: "dagnet_project.toml".into(),
                code: String::new(),
                at: vec![],
                why,
                fix: "Check the target in dagnet_project.toml".into(),
            })
        })
}
fn screen(root: &Path, (target, _): (&str, &str), plain: bool) -> ScreenSetup {
    let live = !plain && std::io::stdout().is_terminal() && std::io::stderr().is_terminal();
    ScreenSetup {
        live,
        facts: ScreenFacts {
            columns: 100,
            rows: 24,
            style: |_, s| s.to_owned(),
            spinner: |n| ["-", "\\", "|", "/"][n % 4],
            program: "dgn",
            links: live,
        },
        header: DevHeader {
            version: env!("CARGO_PKG_VERSION").into(),
            project: root
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned(),
            target: target.into(),
        },
        adapter: String::new(),
        project_root: root.to_string_lossy().into_owned(),
        env_file: None,
    }
}
