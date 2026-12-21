.PHONY: fensu test test-wheel test-sqlbuild
fensu: ## Check Python and Rust structure without building the native extension.
	uvx --from fensu-cli==0.33.2 fensu check

PYTHON ?= 3.12
WHEEL_DIR ?= dist/test

test: ## Build the native wheel and run the standalone suite without SQLBuild.
	uvx maturin@1.16.0 build --locked --release -i $(PYTHON) --out $(WHEEL_DIR)
	$(MAKE) test-wheel

test-wheel: ## Run the wheel and runtime tests in a clean environment.
	cargo build --locked -p dagnet-smoke --bin dgn
	DGN_WHEEL_DIR="$(abspath $(WHEEL_DIR))" \
	DGN_BIN="$(abspath $(or $(CARGO_TARGET_DIR),target))/debug/dgn" uv run --isolated --no-project --python $(PYTHON) --with $(WHEEL_DIR)/dagnet-*.whl --with pytest --with pytest-xdist --with pytest-timeout --with duckdb --with "moto[server]>=5,<6" --with pandas --with pyarrow --with polars \
		bash -ec 'python -I tests/integration/src/dagnet/__root__/test_wheel.py; python -m pytest --import-mode=importlib -n auto --dist loadfile --timeout=150 tests/unit tests/integration/src/dagnet/runtime tests/e2e'

test-sqlbuild: ## Exercise a checked-out consumer against the candidate wheel.
	bash scripts/test_sqlbuild.sh "$(SQLBUILD_DIR)" "$(WHEEL_DIR)"
