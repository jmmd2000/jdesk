.PHONY: build lint format format\:check typecheck test\:unit test\:integration test deadcode

build lint format typecheck test deadcode:
	pnpm $@

format\:check:
	pnpm format:check

test\:unit:
	pnpm test:unit

test\:integration:
	pnpm test:integration
