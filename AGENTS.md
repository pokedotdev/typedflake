# Repository Guidelines

TypedFlake generates Snowflake-style IDs where each kind of ID is its own type. It is a Rust workspace with MSRV 1.88:

- `typedflake/`: runtime and public interface.
- `typedflake-macros/`: `#[typedflake]`, `TypedNode`, and the integration derives.
- `examples/axum-sqlx/`: example application, not published.
- `tests/renamed-dependency/`: checks generated paths when `typedflake` and `sqlx` are renamed, not published.
- `tests/sqlx-0-9/`: runs `typedflake/tests/sqlx_postgres.rs` against SQLx 0.9, not published. It needs Rust 1.94, so exclude it when testing the MSRV.

## Commands

Run these before handing off. They are independent, so they can run at the same time with a separate absolute `CARGO_TARGET_DIR` each:

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-targets --all-features
cargo test --workspace --doc --all-features
```

If the change touches features or macros, also run what CI adds:

```bash
cargo test -p typedflake --all-targets                                  # no optional features
cargo clippy -p typedflake --all-targets --features serde -- -D warnings # each feature alone
```

Database tests pass without running unless `TYPEDFLAKE_TEST_POSTGRES_URL` is set:

```bash
docker run -d --rm --name typedflake-test-pg -e POSTGRES_PASSWORD=postgres \
    -p 127.0.0.1:54329:5432 postgres:17-alpine
export TYPEDFLAKE_TEST_POSTGRES_URL=postgres://postgres:postgres@127.0.0.1:54329/postgres
```

For performance work: `cargo bench -p typedflake --bench performance`.

## Where things are

Each ID is a newtype declared with `#[typedflake(...)]`. The attribute implements the `Id` trait, and almost all logic is generic runtime code that works through that trait.

| To change | Look at |
| --- | --- |
| Epoch, bit widths, and their compile-time checks | `typedflake/src/format.rs` |
| Building, validating, and taking apart IDs; the `Id` trait | `typedflake/src/id.rs` |
| Node types and packing | `typedflake/src/node.rs` |
| Uniqueness, concurrency, and clock rollback | `typedflake/src/state.rs` |
| `Generator`, waiting, and `GenerateError` | `typedflake/src/generator.rs` |
| `init` and default nodes | `typedflake/src/global.rs` |
| Clock access and its test mock | `typedflake/src/clock.rs` |
| Alphabets, `encode`, and `decode` | `typedflake/src/encoding.rs` |
| Scrambling of encoded text, whose output is frozen | `typedflake/src/scramble.rs` |
| Serde and `postgres-types` behavior | `typedflake/src/integrations/` |
| What the attribute accepts and generates | `typedflake-macros/src/id.rs` |
| The `TypedNode` derive | `typedflake-macros/src/node.rs` |
| The integration derives, and all of SQLx | `typedflake-macros/src/integrations.rs` |

A new method on IDs goes in the `Id` trait and also as an inherent method in `typedflake-macros/src/id.rs`.

Macros only parse, report syntax errors, and forward to the runtime through `::typedflake::__private`. Behavior belongs in the runtime. The exception is `SqlxPostgres`, which names the caller's own `sqlx`: the same expansion compiles with every supported version, so the runtime does not depend on SQLx.

## Design rules

- **No unchecked constructors.** Every path into an ID validates sign and reserved bits, in `id.rs`. The field of an ID is `Validated`, which only that module can build from an integer.
- **Pack nodes through `pack_checked`.** `Node` is public, so a handwritten `pack` can be wrong.
- **`u32` is the only integer node.** This is what lets `init(17)` infer its type.
- **Format belongs to the ID type.** Deployment only selects a node.
- **One state per ID type and node.** No public path creates a second, uncoordinated one.
- **Keep the order of clock and state reads in `state.rs`.** Its comments explain why it matters for speed and for telling real rollbacks apart.
- **Pure operations stay pure.** Parsing, conversion, and decomposition never touch globals or the clock.
- **Inherent methods.** Users never need to import a trait; `Id` exists for generic code.
- **Backward compatibility is not a priority.** The project is in early development, but stored IDs must keep their meaning.

## Testing

- Public behavior tests go in `typedflake/tests/<area>.rs`; unit tests sit beside the code.
- A test that calls `typedflake::init` needs its own test file, because default nodes are process-wide.
- Macro changes need accepted and rejected cases under `typedflake/tests/ui/`.
- UI tests pin compiler diagnostics for Rust 1.99, not the MSRV. Regenerate them with `TRYBUILD=overwrite cargo test -p typedflake --test ui`, once without features and once with `--all-features`. Set `TYPEDFLAKE_SKIP_UI=1` to skip them on another compiler.
- Diagnostics that quote standard library sources depend on `rust-src` being installed. Keep those cases out of the UI tests and use `compile_fail` doctests in `lib.rs`.

## Documentation

- When behavior changes, update `README.md`, `CHANGELOG.md`, and `MIGRATION.md` as needed.
- Write for someone with a task: say what to use and when, in plain words, and leave internals out of the README.
- `README.md` and `MIGRATION.md` are compiled as doctests, so their examples must build.
- `README.md`, `MIGRATION.md`, and `LICENSE` inside the crates are symlinks to the root, so packages include them. Links in `README.md` to repository files are absolute, because crates.io resolves relative ones from `typedflake/`.
- Comments explain why, not what. Public items get `///` docs.

## Releases

- Use Conventional Commits (`feat:`, `fix:`, `docs:`, `chore:`), with `!` for breaking changes.
- Describe user-visible changes under `Unreleased` in `CHANGELOG.md`.
- After each merge to `main`, release-plz opens or updates a release PR. Before merging it, delete the generated changelog entries that repeat the written ones and update the version in the README's install snippets.
- Merging the release PR publishes to crates.io, which cannot be undone.
