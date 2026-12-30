//! Read the active target's environment before importing user modules.
use dagnet_core::templates::main::{
    expand_template_text::expand_template_text, template_error_message::template_error_message,
};
use dagnet_core::templates::models::{ContextValue, Scalar, TemplateFailure, TemplateOptions};
use dagnet_core::templates::types::{TemplateHost, TextWriter};
use dagnet_project::env_file::main::{choice::choice, chosen_pairs::chosen_pairs};
use dagnet_project::env_file::models::ChoiceSource;
use dagnet_project::env_file::types::ChosenPairs;
use pyo3::exceptions::PyValueError;
use pyo3::prelude::{
    Bound, PyAny, PyAnyMethods, PyDictMethods, PyListMethods, PyResult, pyfunction,
};
use pyo3::types::{PyDict, PyList, PyString};
use std::path::PathBuf;

#[pyfunction]
pub(crate) fn project_environment(
    project_dir: PathBuf,
    text: Option<String>,
    target: Option<String>,
) -> PyResult<ChosenPairs> {
    let file = choice(
        ChoiceSource {
            project_dir,
            text,
            target,
        },
        "dagnet_project.toml",
    );
    chosen_pairs(&file).map_err(|error| PyValueError::new_err(error.message()))
}

struct Environment<'a>(&'a str);

impl TemplateHost for Environment<'_> {
    type Value = Scalar;
    fn variable(&self, _: &str) -> Result<Option<Scalar>, TemplateFailure> {
        Ok(None)
    }
    fn environment(&self, name: &str) -> Result<Option<Scalar>, TemplateFailure> {
        match std::env::var(name) {
            Ok(value) => Ok(Some(Scalar::Text(value))),
            Err(std::env::VarError::NotPresent) => Ok(None),
            Err(std::env::VarError::NotUnicode(_)) => Err(TemplateFailure::Host),
        }
    }
    fn context(&self, _: &str) -> Result<ContextValue<Scalar>, TemplateFailure> {
        Ok(ContextValue::Unknown)
    }
    fn text(&self, text: &str) -> Result<Scalar, TemplateFailure> {
        Ok(Scalar::Text(text.to_owned()))
    }
    fn boolean(&self, flag: bool) -> Result<Scalar, TemplateFailure> {
        Ok(Scalar::Bool(flag))
    }
    fn null(&self) -> Scalar {
        Scalar::Null
    }
    fn with_text(&self, value: Scalar, write: TextWriter) -> Result<Scalar, TemplateFailure> {
        match value {
            Scalar::Text(s) => Ok(Scalar::Text(write(&s).into_owned())),
            other => Ok(other),
        }
    }
    fn scalar(&self, value: &Scalar) -> Result<Scalar, TemplateFailure> {
        Ok(value.clone())
    }
    fn render(&self, value: &Scalar, _: &str) -> Result<String, TemplateFailure> {
        Ok(match value {
            Scalar::Text(s) => s.clone(),
            Scalar::Bool(b) => b.to_string(),
            Scalar::Null => String::new(),
        })
    }
    fn label(&self) -> &str {
        self.0
    }
}

pub(super) fn expand<'py>(label: &str, value: Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
    let py = value.py();
    if let Ok(text) = value.cast::<PyString>() {
        let options = TemplateOptions {
            allow_context: false,
            preserve_context_tokens: false,
            preserve_unknown_context: false,
            keep_literal_templates: false,
        };
        let result = expand_template_text(&Environment(label), &text.extract::<String>()?, options)
            .map_err(|e| {
                let message = match e {
                    TemplateFailure::Invalid(error) | TemplateFailure::Missing(error) => {
                        template_error_message(&error, label)
                    }
                    TemplateFailure::Host => {
                        format!("{label} references a non-text environment value")
                    }
                };
                PyValueError::new_err(format!("error[P001] {message}"))
            })?;
        return Ok(PyString::new(py, &result).into_any());
    }
    if let Ok(mapping) = value.cast::<PyDict>() {
        let result = PyDict::new(py);
        for (key, item) in mapping.iter() {
            result.set_item(key, expand(label, item)?)?;
        }
        return Ok(result.into_any());
    }
    if let Ok(items) = value.cast::<PyList>() {
        let result = PyList::empty(py);
        for item in items.iter() {
            result.append(expand(label, item)?)?;
        }
        return Ok(result.into_any());
    }
    Ok(value)
}
