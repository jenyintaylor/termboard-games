IMAGE := termchess-dev:local
UID := $(shell id -u)
GID := $(shell id -g)
DOCKER_RUN := docker run --rm --cpus=4 --memory=2g --memory-swap=2g -u $(UID):$(GID) -v "$(CURDIR):/work" -w /work $(IMAGE)
DOCKER_TTY := docker run --rm -it --cpus=4 --memory=2g --memory-swap=2g -u $(UID):$(GID) -v "$(CURDIR):/work" -w /work $(IMAGE)
PREFIX ?= $(HOME)/.local
BINDIR ?= $(PREFIX)/bin

.PHONY: image assets build test fmt clippy check pty bench shot audit run install uninstall clean

image:
	docker build --build-arg UID=$(UID) --build-arg GID=$(GID) -t $(IMAGE) .

assets: image
	$(DOCKER_RUN) python3 scripts/generate_sprites.py

build: image
	$(DOCKER_RUN) cargo build --release

test: image
	$(DOCKER_RUN) cargo test --release

fmt: image
	$(DOCKER_RUN) cargo fmt --all -- --check

clippy: image
	$(DOCKER_RUN) cargo clippy --all-targets -- -D warnings

check: fmt clippy test

pty: build
	$(DOCKER_RUN) python3 tests/pty_e2e.py

bench: build
	$(DOCKER_RUN) ./target/release/termchess --bench
	$(DOCKER_RUN) python3 tests/measure_rss.py

shot: build
	mkdir -p screenshots
	$(DOCKER_RUN) python3 tests/render_shots.py

audit:
	python3 tests/hygiene_check.py

run: build
	$(DOCKER_TTY) ./target/release/termchess

install: build
	install -d "$(BINDIR)"
	install -m 0755 target/release/termchess "$(BINDIR)/termchess"

uninstall:
	rm -f "$(BINDIR)/termchess"

clean:
	$(DOCKER_RUN) cargo clean
	rm -rf screenshots
