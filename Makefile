.PHONY: help container artifacts-dirs build run check fmt upstream-check clean

SHELL := /bin/sh
CONTAINER ?= desktop-settings-ci:1
CARGO_HOME ?= /work/artifacts/cargo-home
ROOTLESS := $(shell docker info 2>/dev/null | grep -q 'rootless: true' && echo 1)
ifeq ($(ROOTLESS),1)
DOCKER_USERNS = --userns=keep-id
endif
DOCKER_RUN = docker run --rm --network=host $(DOCKER_USERNS) --user "$$(id -u):$$(id -g)" --cap-drop=ALL --security-opt=no-new-privileges --read-only --tmpfs /tmp:rw,nosuid,nodev,mode=1777 -v "$(CURDIR):/work:ro" -v "$(CURDIR)/artifacts:/work/artifacts:rw" -w /work -e HOME=/work/artifacts/home -e RUSTUP_HOME=/opt/rustup -e CARGO_HOME=$(CARGO_HOME)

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

artifacts-dirs:
	@mkdir -p artifacts artifacts/home artifacts/cargo-home
	@chmod a+rwx artifacts artifacts/home artifacts/cargo-home 2>/dev/null || true

build: container artifacts-dirs
	$(DOCKER_RUN) $(CONTAINER) sh -c 'mkdir -p "$$HOME" && git config --global --add safe.directory /work && cargo build --release --locked'

run:
	./artifacts/target/release/desktop-settings

check: container artifacts-dirs
	$(DOCKER_RUN) -e CI=true $(CONTAINER) sh -c 'mkdir -p "$$HOME" && git config --global --add safe.directory /work && sh scripts/verify.sh'

fmt: container artifacts-dirs
	rm -rf artifacts/format-work
	$(DOCKER_RUN) $(CONTAINER) sh -c 'mkdir -p "$$HOME" /work/artifacts/format-work && cp -R /work/Cargo.toml /work/Cargo.lock /work/rust-toolchain.toml /work/rustfmt.toml /work/src /work/tests /work/artifacts/format-work/ && cd /work/artifacts/format-work && cargo fmt --all && chmod -R a+rwX /work/artifacts/format-work'
	cp -R artifacts/format-work/src/. src/
	cp -R artifacts/format-work/tests/. tests/
	rm -rf artifacts/format-work

upstream-check: container artifacts-dirs
	$(DOCKER_RUN) -e CI=true $(CONTAINER) sh -c 'mkdir -p "$$HOME" && git config --global --add safe.directory /work && sh scripts/upstream-check.sh'

clean:
	rm -rf artifacts/target artifacts/cargo-home artifacts/container-dev
