# Makefile for the MEO Edge.

TARGET ?= aarch64-unknown-linux-gnu
CROSS  ?= cross
CARGO  ?= cargo

.PHONY: help build test run clean build-amd64 build-arm64

help:
	@echo "Targets:"
	@echo "  make build        Build for the host (debug)"
	@echo "  make test         Run tests"
	@echo "  make run          Run on the host"
	@echo "  make clean        Remove Cargo build output"
	@echo "  make build-amd64  Release binary for x86_64 with cross (for shipping)"
	@echo "  make build-arm64  Release binary for ARM64 with cross"

build:
	$(CARGO) build --workspace

test:
	$(CARGO) test --workspace

run:
	$(CARGO) run

clean:
	$(CARGO) clean

# For packaging, not for dev: a host build on a modern distro links a glibc
# newer than Debian/Raspberry Pi OS stable provides. `cross` builds against an
# older glibc floor.
build-amd64:
	$(CROSS) build --target x86_64-unknown-linux-gnu --release

build-arm64:
	$(CROSS) build --target $(TARGET) --release
