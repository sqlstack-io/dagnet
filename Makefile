.PHONY: fensu test test-wheel test-sqlbuild readiness
fensu: ## Check Python and Rust structure without building the native extension.
	uvx --from fensu-cli==0.33.2 --with fensu==0.33.2 fensu check

PYTHON ?= 3.12
WHEEL_DIR ?= dist/test

# UI=1 embeds the web UI in the wheel, and fails the build when `npm ci && npm run build` has not run in ui/.
UI ?=

test: ## Build the native wheel and run the standalone suite without SQLBuild.
	$(if $(UI),DAGNET_UI_REQUIRED=1) uvx maturin@1.16.0 build --locked --release $(if $(UI),--features ui) -i $(PYTHON) --out $(WHEEL_DIR)
	$(MAKE) test-wheel

readiness: ## Exercise only the wheel and its declared dependencies.
	uv run --isolated --no-project --python $(PYTHON) --with $(WHEEL_DIR)/dagnet-*.whl python -I crates/dagnet-cli/tests/dispatch/readiness.py

test-wheel: ## Run the wheel and runtime tests in a clean environment.
	cargo build --locked -p dagnet-smoke --bin fixture-host
	DAGNET_FIXTURE_HOST="$(abspath $(or $(CARGO_TARGET_DIR),target))/debug/fixture-host" uv run --isolated --no-project --python $(PYTHON) --with $(WHEEL_DIR)/dagnet-*.whl --with pytest --with pytest-xdist --with pytest-timeout --with duckdb --with "moto[server]>=5,<6" --with pandas --with pyarrow --with polars \
		bash -ec 'python -I tests/integration/src/dagnet/__root__/test_wheel.py; python -m pytest --import-mode=importlib -n auto --dist loadfile --timeout=150 tests/unit tests/integration/src/dagnet/runtime tests/e2e'

test-sqlbuild: ## Exercise a checked-out consumer against the candidate wheel.
	bash scripts/test_sqlbuild.sh "$(SQLBUILD_DIR)" "$(WHEEL_DIR)"
