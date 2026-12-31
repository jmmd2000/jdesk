.PHONY: build lint format format\:check types typecheck test\:unit test\:integration test deadcode install uninstall

build lint format types typecheck test deadcode:
	pnpm $@

format\:check:
	pnpm format:check

test\:unit:
	pnpm test:unit

test\:integration:
	pnpm test:integration

# BACKUP is a folder on another physical disk, as a Windows path: make install BACKUP='X:\jdesk backup'
# Make reads a `$` in the path as the start of a variable. `value` gives the text as it was typed.
install: override export BACKUP := $(value BACKUP)
install:
	pnpm build
	pnpm build:adapters
	cargo run --release --locked -p jdesk -- install --interface ui/build --adapters build/adapters $${BACKUP:+--backup "$$BACKUP"}

uninstall:
	cargo run --release --locked -p jdesk -- uninstall
