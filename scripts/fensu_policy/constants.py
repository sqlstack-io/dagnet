"""Source boundaries for control-plane liveness checks."""

from fensu import RuleOption

BRACE_CLOSE: str = "}"
BRACE_OPEN: str = "{"
REMOVED_CODE: str = "\0"
RUST_LITERAL_PATTERN: str = (
    r"//[^\n]*"
    r"|/\*.*?\*/"
    r"|(?P<raw>b?r(?P<hashes>#*)\"(?P<raw_body>.*?)\"(?P=hashes))"
    r"|(?P<plain>b?\"(?P<plain_body>(?:\\.|[^\"\\])*)\")"
    r"|'(?:\\u\{[0-9a-fA-F]+\}|\\.|[^\\'\n])'"
)
RUST_TEST_MODULE_PATTERN: str = (
    r"#\s*\[\s*cfg\s*\(\s*test\s*\)\s*\]\s*(?:pub(?:\([^)]*\))?\s+)?mod\s+\w+\s*\{"
)
LIVENESS_PATHS: RuleOption[tuple[str, ...]] = RuleOption.string_list(
    name="liveness_paths",
    default=(),
    description="Rust paths restricted to the liveness handle, each with its reason.",
)
WRITER_ACCESS_PATTERN: str = (
    r"\b(?:ControlStore|ControlTransaction|TransactionMode|DedicatedSession|SqliteStore|"
    r"begin|write|writer_turn|postgres_writer_turn|sqlx_core|sqlx_postgres|rusqlite)\b"
)
