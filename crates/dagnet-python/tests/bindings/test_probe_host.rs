//! A second host's diagnostic names reach its records, SQL fields and routing; none of Dagnet's leak in.

use std::ffi::CString;

use dagnet_core::diagnostic_routing::models::DiagnosticNames;
use dagnet_python::bindings::constants::DAGNET_HOST;
use dagnet_python::bindings::main::register_bindings::register_bindings;
use dagnet_python::bindings::models::BindingHost;
use pyo3::prelude::{PyAnyMethods, PyDictMethods, PyModule, PyStringMethods, Python};
use pyo3::types::PyDict;

use crate::test_types::ProbeHostTestCase;

static PROBE_HOST: BindingHost = BindingHost {
    diagnostics: DiagnosticNames {
        logger_root: "probe",
        logger_prefix: "probe.",
        internal_loggers: &["dagnet.execution"],
        field_prefix: "probe_",
        sql_text_field: "probe_sql",
        sql_digest_field: "probe_sql_digest",
        sql_private_record_field: "probe_private_sql_record",
        sql_action_field: "probe_sql_action",
        sql_intent_field: "probe_sql_intent",
        sql_query_id_field: "probe_sql_query_id",
        sql_logger_name: "probe.sql",
        producer: "probe",
    },
    ..DAGNET_HOST
};

const SETUP: &str = r#"
import logging
import sys
import types

# The probe's interpreter has no dagnet package; validation errors resolve to this stand-in.
for package in ("dagnet", "dagnet.runtime", "dagnet.runtime.observability"):
    sys.modules.setdefault(package, types.ModuleType(package))
exceptions = types.ModuleType("dagnet.runtime.observability.exceptions")
exceptions.ObservabilityValidationError = type("ObservabilityValidationError", (ValueError,), {})
sys.modules[exceptions.__name__] = exceptions

message, fields = native.sql_log_record(
    sql="select secret from orders",
    action="query",
    intent="build",
    query_id="q-1",
    context={"model": "orders", "probe_sql": "smuggled"},
    identity={"invocation_id": "inv-1"},
)
sql_record = dict(fields, probe_sql="select secret from orders")


def record(name):
    made = logging.LogRecord(name, logging.DEBUG, "/orders/build.py", 1, message, None, None)
    made.__dict__.update(sql_record)
    return made


def route(name, include_sql_text):
    return native.route_diagnostic_log_record(
        record=record(name),
        internal_only=True,
        allow_internal=True,
        include_sql_text=include_sql_text,
    )


def producer_problem(producer):
    try:
        native.validate_lifecycle_producer(producer=producer, producer_version=None)
    except Exception as error:
        return str(error)
    return None


retained = native.compute_diagnostic_log_fields(
    record=record("probe.sql"), invocation_id="inv-1", include_sql_text=True
)
"#;

#[test]
fn given_a_probe_host_when_logging_sql_then_records_carry_only_its_names() {
    let test_cases = [
        ProbeHostTestCase {
            description: "exported SQL fields",
            expression: "(native.SQL_TEXT_FIELD, native.SQL_PRIVATE_RECORD_FIELD)",
            expected_repr: "('probe_sql', 'probe_private_sql_record')",
        },
        ProbeHostTestCase {
            description: "SQL record fields drop smuggled text",
            expression: "sorted(fields)",
            expected_repr: "['model', 'probe_invocation_id', 'probe_sql_action', 'probe_sql_digest', 'probe_sql_intent', 'probe_sql_query_id']",
        },
        ProbeHostTestCase {
            description: "SQL destination keeps text",
            expression: "route('probe.sql', True)['probe_sql']",
            expected_repr: "'select secret from orders'",
        },
        ProbeHostTestCase {
            description: "other destinations redact text",
            expression: "'probe_sql' in route('probe.sql', False)",
            expected_repr: "False",
        },
        ProbeHostTestCase {
            description: "listed internal logger",
            expression: "route('dagnet.execution', False) is not None",
            expected_repr: "True",
        },
        ProbeHostTestCase {
            description: "Dagnet's root is not this host's",
            expression: "route('dagnet', False)",
            expected_repr: "None",
        },
        ProbeHostTestCase {
            description: "retained producer and logger",
            expression: "(retained['producer'], retained['logger'])",
            expected_repr: "('probe', 'probe.sql')",
        },
        ProbeHostTestCase {
            description: "the host's own producer needs no version",
            expression: "producer_problem('probe')",
            expected_repr: "None",
        },
        ProbeHostTestCase {
            description: "another producer, Dagnet included, must name its version",
            expression: "producer_problem('dagnet')",
            expected_repr: "\"producer_version is required when producer is not 'probe'\"",
        },
        ProbeHostTestCase {
            description: "no Dagnet name leaks",
            expression: "'dagnet' in repr(retained)",
            expected_repr: "False",
        },
    ];

    Python::attach(|py| {
        let native = PyModule::new(py, "probe_native").expect("a fresh module is created");
        register_bindings(&native, &PROBE_HOST).expect("the probe host registers");
        let globals = PyDict::new(py);
        globals
            .set_item("native", native)
            .expect("the module is bound");
        py.run(
            &CString::new(SETUP).expect("the setup has no NUL"),
            Some(&globals),
            None,
        )
        .expect("the setup runs");
        for test_case in test_cases {
            let expression = CString::new(test_case.expression).expect("the expression has no NUL");
            let observed = py
                .eval(&expression, Some(&globals), None)
                .expect(test_case.description);
            assert_eq!(
                observed
                    .repr()
                    .expect("the value has a repr")
                    .to_str()
                    .expect("the repr is text"),
                test_case.expected_repr,
                "{}",
                test_case.description
            );
        }
    });
}
