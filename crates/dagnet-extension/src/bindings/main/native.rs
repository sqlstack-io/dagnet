use pyo3::prelude::{Bound, PyModule, PyModuleMethods, PyResult};
use pyo3::{pymodule, wrap_pyfunction};

#[pymodule]
pub(crate) fn _native(module: &Bound<'_, PyModule>) -> PyResult<()> {
    dagnet_python::runtime::main::register::register(module)?;
    #[cfg(windows)]
    module.add_class::<crate::bindings::_helpers::python::node_job::NodeJob>()?;
    module.add(
        "_UI_ASSET_COUNT",
        crate::bindings::_helpers::python::ui_assets::ui_assets().len(),
    )?;
    crate::bindings::_helpers::python::project::register(module)?;
    module.add_function(wrap_pyfunction!(
        crate::bindings::_helpers::python::environment::project_environment,
        module
    )?)?;
    module.add_function(wrap_pyfunction!(
        crate::bindings::_helpers::python::commands::dispatch_cli_arguments,
        module
    )?)?;
    module.add_function(wrap_pyfunction!(
        crate::bindings::_helpers::python::commands::effective_config_vars,
        module
    )?)?;
    module.add_function(wrap_pyfunction!(
        crate::bindings::_helpers::python::identity::python_imported_files,
        module
    )?)?;
    module.add_function(wrap_pyfunction!(
        crate::bindings::_helpers::python::selection::named_jobs,
        module
    )?)?;
    module.add_function(wrap_pyfunction!(
        crate::bindings::_helpers::python::selection::asset_order,
        module
    )?)?;
    module.add_function(wrap_pyfunction!(
        crate::bindings::_helpers::python::snapshot::save_snapshot,
        module
    )?)?;
    module.add_class::<crate::bindings::_helpers::python::publication::PublicationClient>()?;
    module.add_class::<crate::bindings::_helpers::python::verdicts::BuildVerdicts>()?;
    dagnet_python::bindings::main::register_bindings::register_bindings(
        module,
        &dagnet_python::bindings::constants::DAGNET_HOST,
    )
}
