use pyo3::prelude::{PyResult, pyfunction};
#[pyfunction]
pub(crate) fn save_snapshot(
    project: std::path::PathBuf,
    root: std::path::PathBuf,
    ids: (&str, &str),
    paths: Vec<std::path::PathBuf>,
) -> PyResult<std::path::PathBuf> {
    use dagnet_cli::snapshot_files::main::{
        snapshot_copy::snapshot_copy, write_snapshot_files::write_snapshot_files,
    };
    use pyo3::exceptions::PyValueError;
    use std::path::Component;
    let parse = |id: &str| {
        uuid::Uuid::parse_str(id).map_err(|_| PyValueError::new_err("Invalid snapshot identity"))
    };
    let ids = (parse(ids.0)?, parse(ids.1)?);
    for path in &paths {
        if path
            .components()
            .any(|part| !matches!(part, Component::Normal(_)))
        {
            return Err(PyValueError::new_err("Expected a relative snapshot file"));
        }
    }
    write_snapshot_files(
        (&project, &root),
        ids,
        paths.into_iter().map(|path| (path, ())),
        |_, ()| true,
    )?;
    snapshot_copy(&root, ids).ok_or_else(|| PyValueError::new_err("Missing snapshot copy"))
}
