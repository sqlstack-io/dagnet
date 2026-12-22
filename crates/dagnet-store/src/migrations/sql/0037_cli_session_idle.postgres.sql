ALTER TABLE {prefix}sessions ADD COLUMN cli_idle_minutes BIGINT CHECK (cli_idle_minutes >= 5);
