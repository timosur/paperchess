## ADDED Requirements

### Requirement: The package ships lc0 and the Maia weights under their licences

Each AppLoad folder SHALL additionally contain `lc0/lc0` (static, for the folder's CPU),
`lc0/Copying.txt`, `lc0/SOURCE` and the five shipped `weights/maia-*.pb.gz` (`maia-1100`,
`maia-1300`, `maia-1500`, `maia-1700`, `maia-1900`) with `weights/SOURCE`. `scripts/package.sh`
SHALL download lc0, the wrap sources and the five weights once into `build/cache/`, each pinned
by sha256, and cross-build lc0 statically with the eigen backend (flags in `design.md` decision
6); the zlib http download SHALL stay sha256-pinned.

#### Scenario: Package contents

- **WHEN** `make package` runs on a clean tree
- **THEN** each folder also holds `lc0/lc0`, `lc0/Copying.txt`, `lc0/SOURCE`, `weights/SOURCE` and exactly the five `weights/maia-1100.pb.gz`, `maia-1300.pb.gz`, `maia-1500.pb.gz`, `maia-1700.pb.gz`, `maia-1900.pb.gz` files, lc0 is a static ELF of the folder's CPU (checked as Stockfish is), each weight matches its pinned sha256, and the two folders differ only in the binaries and the `SOURCE` build lines

#### Scenario: Package growth

- **WHEN** the folders are measured
- **THEN** each grows by about 9.2 MB (armv7: lc0 2.77 MB + weights ~6.4 MB) and 10.7 MB (aarch64: lc0 4.28 MB + weights ~6.4 MB)

#### Scenario: A tampered weight file

- **WHEN** a cached `weights/maia-1500.pb.gz` does not match its pinned sha256
- **THEN** `scripts/package.sh` fails and names the file, and `package-test.sh` fails the same way on a built package
