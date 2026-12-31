# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

<!-- next-header -->

## [Unreleased] - ReleaseDate

## [0.4.2](https://github.com/pokedotdev/typedflake/compare/v0.4.1...v0.4.2) - 2026-12-31

### Added

- scramble the encoded text of IDs

### Fixed

- let `scramble` be a name in scope where IDs are declared

### Other

- compare encoded text as bytes and share the state lookup
- hash scramble rounds in a single SipHash block
- simplify the guide and show how to make private cursors
- say what scrambled IDs can still reveal

### Added

- `scramble` option, which makes the text of `encode()` and `SerdeEncoded` look random. `Scramble::unkeyed` only changes how it looks; `Scramble::new` takes a secret key and hides when IDs were created. The integer and types without the option are unchanged.

### Changed

- Comparing `Encoded` values is faster, and each ID type adds less code to the program.

## [0.4.1](https://github.com/pokedotdev/typedflake/compare/v0.4.0...v0.4.1) - 2026-12-31

Documentation only; the code is unchanged.

### Changed

- The README is organized by task, with a cheat sheet, a table of generation errors and what to do about them, and a list to check before production.
- The migration guide says where to start when upgrading across several versions.

### Fixed

- Links from the README on crates.io to the example application, the migration guide, and the license.

## [0.4.0](https://github.com/pokedotdev/typedflake/compare/v0.3.0...v0.4.0) - 2026-12-30

See [MIGRATION.md](MIGRATION.md) for how to move from 0.3. The format of IDs is unchanged.

### Added

- `typedflake::SqlxPostgres` supports SQLx 0.9 as well as 0.8.

### Changed

- **Breaking:** `typedflake::SqlxPostgres` uses the `sqlx` that your crate depends on, which must enable its `postgres` feature. `typedflake` no longer depends on SQLx.

## [0.3.0](https://github.com/pokedotdev/typedflake/compare/v0.2.0...v0.3.0) - 2026-12-30

See [MIGRATION.md](MIGRATION.md) for how to move from 0.2. The format of IDs is unchanged.

### Added

- `from_raw()`, a `const` constructor that takes the ID's integer without a literal suffix.
- `created_at()`, the creation time as a `SystemTime`.
- `first_at()`, the smallest ID at an instant, for selecting IDs by creation time.
- `default_generator()` on every ID type, to check at startup that the default node fits it.
- `Encoded` compares with `str`, orders, hashes like its text, and converts into `String`.
- `FormatError::EpochTooLate`, for formats whose times could overflow.

### Changed

- **Breaking:** clock rollbacks of up to 10 ms no longer fail. Generation continues from the last timestamp.
- **Breaking:** `unix_millis()` returns a plain `u64`. `TimestampError` is removed.
- **Breaking:** `generator()` fails with `NodeError`. `GeneratorError` is removed, and `GenerateError::DefaultGenerator` is now `InvalidDefaultNode`.
- **Breaking:** `GenerateError::Clock` is merged into `ClockBeforeEpoch`, which now reports `behind_millis`. `GenerateError` is `Copy` and comparable.
- **Breaking:** `Id` requires `Debug`, `Display`, `FromStr`, `Ord`, `Hash`, `TryFrom<i64>`, and `TryFrom<u64>`, so generic code can use them without further bounds.
- The minimum supported Rust version is 1.88, down from 1.99.

### Fixed

- **Breaking:** IDs could be built without validation from the declaring module, or by derives that were renamed or placed above `#[typedflake]`.
- **Breaking:** attributes on the field of an ID are an error instead of being dropped.
- A handwritten `Node` that packs more bits than the format reserves is an error. It corrupted IDs and could repeat them.
- Declarations compile next to types named `str` or `u64`.
- Published crates include the license.

## [0.2.0](https://github.com/pokedotdev/typedflake/compare/v0.1.3...v0.2.0) - 2026-10-04

A redesign of the whole interface. See [MIGRATION.md](MIGRATION.md) for how to
move from 0.1 and keep reading existing IDs.

### Added

- `#[typedflake(...)]` attribute for declaring ID types on `i64` or `u64` newtypes.
- `i64` IDs, which are never negative and fit signed database columns.
- Formats that use fewer bits than the integer holds; the unused upper bits are reserved and validated.
- `Format` and `BitLayout` as plain struct constants, validated at compile time against each ID type.
- `TypedNode` derive for splitting the node into named fields.
- `typedflake::init(node)` for installing a default node, once per node type.
- `Generator<Id>`, obtained from `Id::generator(node)`; generators for one ID type and node always share state.
- `generate_blocking()` and, with the `tokio` feature, `generate_async()`.
- `Parts`, `parts()`, `from_parts()`, and `unix_millis()` for inspecting and rebuilding IDs.
- `TryFrom<i64>` and `TryFrom<u64>` for every ID type.
- `Id` trait for code generic over ID types.
- `alphabet` option with `Alphabet`, adding `encode()` and `decode()` for a compact, fixed-length text form. Presets: `BASE36`, `BASE58`, `BASE62`, and `BASE64_URL`.
- `typedflake::SerdeEncoded` derive (feature `serde`), which serializes IDs as their encoded text.
- `typedflake::SqlxPostgres` derive (feature `sqlx-postgres`) for SQLx 0.8, including arrays.
- `typedflake::Postgres` derive (feature `postgres`) for `postgres-types` 0.2.
- Typed errors: `FormatError`, `NodeError`, `InitError`, `GeneratorError`, `GenerateError`, `InvalidId`, `ParseIdError`, `DecodeIdError`, `TimestampError`.

### Changed

- **Breaking:** `id!` and `#[derive(TypedFlake)]` are replaced by `#[typedflake(...)]`.
- **Breaking:** the epoch is required; there is no default epoch.
- **Breaking:** worker and process are replaced by a single node field.
- **Breaking:** `generate()` returns a `Result` and never waits. Sequence exhaustion and clock rollback are errors.
- **Breaking:** generating without `typedflake::init` is an error instead of using worker 0 and process 0.
- **Breaking:** Serde support is the opt-in `typedflake::Serde` derive instead of automatic. IDs still serialize as strings; deserialization now also accepts integers.
- **Breaking:** the minimum supported Rust version is 1.99.
- A clock that moves backwards is reported, and generation resumes once it catches up.

### Removed

- **Breaking:** `Config`, the `TWITTER`, `DISCORD`, and `INSTAGRAM` presets, and the global configuration functions.
- **Breaking:** unchecked constructors (`from_u64_unchecked`, `compose_unchecked`, `compose_custom_unchecked`).
- **Breaking:** `as_u64`, `decompose`, `components`, `compose`, and the per-component accessors, replaced by `get`, `parts`, and `from_parts`.
- **Breaking:** the per-type `<Name>Generator` structs and the `instance`, `worker`, and `process` constructors.

## [0.1.3](https://github.com/pokedotdev/typedflake/compare/v0.1.2...v0.1.3) - 2025-10-10

### Fixed

- *(macro)* resolve hygiene issues with paste and serde cfg checks

### Other

- add GitHub Actions workflow for tests and linting

## [0.1.2](https://github.com/pokedotdev/typedflake/compare/v0.1.1...v0.1.2) - 2025-10-10

### Fixed

- add missing serde feature definition to Cargo.toml

### Other

- *(readme)* correct blockquote alert syntax
- Merge branch 'main' of github.com:pokedotdev/typedflake

## [0.1.1](https://github.com/pokedotdev/typedflake/compare/v0.1.0...v0.1.1) - 2025-10-10

### Added

- add optional serde support for IEEE 754-safe JSON serialization

### Other

- remove API Guide wrapper and flatten heading hierarchy
- *(ci)* use YAML anchors to deduplicate workflow steps
- release v0.1.0

## [0.1.0](https://github.com/pokedotdev/typedflake/releases/tag/v0.1.0) - 2025-10-09

### Added

- *(config)* add config presets
- *(state)* implement lazy state initialization with DashMap
- *(config)* add runtime config validation API
- *(config)* map error variants to static strings for const diagnostics
- [**breaking**] add Epoch type for configuration presets
- [**breaking**] encapsulate BitLayout fields with accessors
- add structured error handling with instance validation and context
- simplify global config getter

### Other

- add release-plz automation for automated releases
- add crates.io publishing metadata to Cargo.toml
- add README with API guide and examples
- *(examples)* simplify demo example
- *(macros)* inline trait implementations into id! macro
- improve module-level documentation across codebase
- add inline annotations to hot path methods
- *(generator)* add spin-wait before sleep in sequence exhaustion
- *(state)* add cache-line alignment to prevent false sharing
- *(generator)* fix stale timestamp in CAS retry loop
- simplify verbose comments and remove redundant ones
- [**breaking**] make generate() blocking and error-free, rename error-returning variant to generate_internal()
- remove hardcoded (0,0) references from default instance documentation
- *(context)* add tests for state sharing across generator instance
- *(deps)* upgrade criterion to 0.7 and narrow derive_more features
- *(config)* [**breaking**] rename Config::new to Config::new_unchecked
- swap thiserror for derive_more error derives
- expose Config getters instead of public fields
- > feat: add validated ID constructors and component checks
- introduce BitLayout struct with industry presets
- clean tests
- move integration tests
- rename StateVec->StatePool and IdManager->IdContext for clarity
- simplify test configs using Config::default() and rational bit allocations
- simplify architecture by merging factory into manager and
- simplify id macro
- remove convenience methods and redundant fields
- update README and simplify example code
- optimize state management using config with pre-calculated
- init
