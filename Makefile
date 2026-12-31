.PHONY: build lint format format\:check types typecheck test\:unit test\:integration test deadcode install uninstall

build lint format types typecheck test deadcode:
	pnpm $@

format\:check:
	pnpm format:check

test\:unit:
	pnpm test:unit

test\:integration:
	pnpm test:integration

# BACKUP is a folder on a Windows drive: make install BACKUP='D:\jdesk backup'
install:
	pnpm build
	cargo run --release --locked -p jdesk -- install --interface ui/build $(if $(BACKUP),--backup "$$BACKUP")

uninstall:
	cargo run --release --locked -p jdesk -- uninstall
