.PHONY: fensu
fensu: ## Check Python and Rust structure without building the native extension.
	uvx --from fensu-cli==0.33.2 fensu check
