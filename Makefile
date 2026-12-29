# `make check` runs every gate CI runs, in order. `make test-gates` shows that the gates catch
# faults. The gate commands live in scripts/gates.sh.
.PHONY: check test-gates package

check:
	scripts/gates.sh fmt
	scripts/gates.sh clippy
	scripts/gates.sh test
	scripts/gates.sh qmllint
	scripts/gates.sh qmltest
	scripts/gates.sh armv7

test-gates:
	scripts/test-gates.sh

# Stub: the AppLoad package comes with a later change.
package:
	@echo "make package: not implemented yet" >&2
	@exit 1
