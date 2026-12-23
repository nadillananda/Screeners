.PHONY: help up down logs dev-server dev-web test lint fmt types build

help: ## List targets
	@grep -E '^[a-z-]+:.*##' $(MAKEFILE_LIST) | awk -F':.*## ' '{printf "  %-12s %s\n", $$1, $$2}'

up: ## Build and start the full stack with Docker
	docker compose up --build -d

down: ## Stop the stack
	docker compose down

logs: ## Follow server logs
	docker compose logs -f server

dev-server: ## Run the Rust server on the host (port 8080)
	cargo run -p screeners-server

dev-web: ## Run the Vite dev server (port 5173, proxies to 8080)
	cd web && pnpm dev

test: ## Run all tests
	cargo test --workspace
	cd web && pnpm test

lint: ## Format check, clippy, biome and type check
	cargo fmt --all --check
	cargo clippy --workspace --all-targets -- -D warnings
	cd web && pnpm lint && pnpm typecheck

fmt: ## Format Rust and web code
	cargo fmt --all
	cd web && pnpm format

types: ## Regenerate TypeScript protocol types from Rust
	cargo test -p screeners-core export_bindings

build: ## Release build of server and web
	cargo build --release -p screeners-server
	cd web && pnpm build
