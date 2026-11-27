# Build entry points. Cargo artifacts live in ../dubcast-target (see
# .cargo/config.toml) so `nix develop path:.` never copies gigabytes of
# object files into the Nix store.
NIX_DEV = nix develop path:. --command

.PHONY: shell dev build test clean

shell:
	nix develop path:.

dev:
	$(NIX_DEV) pnpm tauri dev

build:
	$(NIX_DEV) pnpm tauri build

test:
	$(NIX_DEV) cargo test --manifest-path src-tauri/Cargo.toml

clean:
	$(NIX_DEV) cargo clean --manifest-path src-tauri/Cargo.toml
