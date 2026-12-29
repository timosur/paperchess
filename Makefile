# `make check` runs every gate CI runs, in order, offline and without building Stockfish.
# `make test-gates` shows that the gates catch faults. The gate commands live in scripts/gates.sh.
# `make package` builds the AppLoad folders dist/armv7/paperchess/ and
# dist/aarch64/paperchess/ (it downloads Stockfish and its
# network once into build/cache/; see scripts/package.sh and docs/packaging.md).
.PHONY: check test-gates package probe lichess-live

# The repository named in the package's SOURCE file: the one place it is written down.
PAPERCHESS_REPO_URL ?= https://github.com/timosur/paperchess
export PAPERCHESS_REPO_URL

check:
	scripts/gates.sh fmt
	scripts/gates.sh clippy
	scripts/gates.sh test
	scripts/gates.sh qmllint
	scripts/gates.sh qmltest
	scripts/gates.sh package
	scripts/gates.sh entry
	scripts/gates.sh armv7
	scripts/gates.sh aarch64

test-gates:
	scripts/test-gates.sh

package:
	scripts/package.sh armv7
	scripts/package.sh aarch64
	scripts/package-test.sh --pair dist/armv7/paperchess dist/aarch64/paperchess

# The probe for the tablets (task 0.2): static builds of backend/examples/lichess_probe.rs for armv7 and
# aarch64 in build/probe/<cpu>/. Not part of `make check` (clippy covers the source), not shipped.
probe:
	scripts/probe.sh

# Checks against the real lichess.org (task 0.1): anonymous requests only, never part of `make check`.
lichess-live:
	cd backend && cargo test --test lichess_live -- --ignored --test-threads=1
