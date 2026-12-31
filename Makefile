.PHONY: build dev fake-helper lint format format\:check typecheck test\:unit test\:integration test\:e2e test deadcode install uninstall

build dev fake-helper lint format typecheck test deadcode:
	pnpm $@

format\:check:
	pnpm format:check

test\:unit:
	pnpm test:unit

test\:integration:
	pnpm test:integration

test\:e2e:
	pnpm test:e2e

# BACKUP is a folder on a Windows drive: make install BACKUP='D:\jdesk backup'
install:
	pnpm build
	cargo run --release --locked -p jdesk -- install $(if $(BACKUP),--backup "$$BACKUP")

uninstall:
	cargo run --release --locked -p jdesk -- uninstall
