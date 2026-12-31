.PHONY: build dev fake-helper test-helper lint format format\:check types typecheck test\:unit test\:integration test\:e2e test deadcode install uninstall

build dev fake-helper test-helper lint format types typecheck test deadcode:
	pnpm $@

format\:check:
	pnpm format:check

test\:unit:
	pnpm test:unit

test\:integration:
	pnpm test:integration

test\:e2e:
	pnpm test:e2e

# BACKUP is a folder on another physical disk, as a Windows path: make install BACKUP='X:\jdesk backup'
# WINDOW builds the Windows window too, and starts its installer at the end: make install WINDOW=yes
# Make reads a `$` in the path as the start of a variable. `value` gives the text as it was typed.
install: override export BACKUP := $(value BACKUP)
install:
	pnpm build
	pnpm build:adapters
	cargo run --release --locked -p jdesk -- install --interface ui/build --adapters build/adapters $${BACKUP:+--backup "$$BACKUP"}
	$(if $(WINDOW),scripts/window install)

uninstall:
	cargo run --release --locked -p jdesk -- uninstall
