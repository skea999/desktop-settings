.PHONY: help container build run check fmt upstream-check clean

SHELL := /bin/sh
CONTAINER ?= desktop-settings-ci:1
CARGO_HOME ?= /work/artifacts/cargo-home

help:
	@printf '%s\n' \
	  'make container       Build the Alpine CI image' \
	  'make build           Build the release binary in the container' \
	  'make run             Run the release binary from the host' \
	  'make check           Run the full blocking gate in the container' \
	  'make fmt             Format the sources in the container' \
	  'make upstream-check  Report upstream parser drift' \
	  'make clean           Remove generated artifacts'

container:
	docker build -t $(CONTAINER) -f ci/Containerfile .

build: container
	docker run --rm --network=host \
	  -v "$(CURDIR):/work" -w /work \
	  -e CARGO_HOME=$(CARGO_HOME) \
	  $(CONTAINER) cargo build --release --locked

run:
	./artifacts/target/release/desktop-settings

check: container
	docker run --rm --network=host \
	  -v "$(CURDIR):/work" -w /work \
	  -e CARGO_HOME=$(CARGO_HOME) \
	  $(CONTAINER) sh scripts/verify.sh

fmt: container
	docker run --rm --network=host \
	  -v "$(CURDIR):/work" -w /work \
	  -e CARGO_HOME=$(CARGO_HOME) \
	  $(CONTAINER) cargo fmt --all

upstream-check: container
	docker run --rm --network=host \
	  -v "$(CURDIR):/work" -w /work \
	  -e CARGO_HOME=$(CARGO_HOME) \
	  $(CONTAINER) sh scripts/upstream-check.sh

clean:
	rm -rf artifacts/target artifacts/cargo-home artifacts/container-dev
