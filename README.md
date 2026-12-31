# TypedFlake

[![Crates.io](https://img.shields.io/crates/v/typedflake?style=flat-square&logo=rust)](https://crates.io/crates/typedflake)
[![Documentation](https://img.shields.io/docsrs/typedflake?style=flat-square&logo=docs.rs)](https://docs.rs/typedflake)
[![MSRV](https://img.shields.io/crates/msrv/typedflake?style=flat-square)](https://crates.io/crates/typedflake)

Snowflake-style IDs for Rust, where every kind of ID is its own type.

A Snowflake ID is a 64-bit number made of the time, the process that created it, and a counter. Your servers can create them without asking a database or each other, and newer IDs are larger. TypedFlake makes `UserId` and `OrderId` different types, so the compiler catches you when you mix them up.

## Quick start

```toml
[dependencies]
typedflake = "0.4"
```

```rust
use typedflake::typedflake;

#[typedflake(epoch = "2025-01-01")]
pub struct UserId(i64);

#[typedflake(epoch = "2025-01-01")]
pub struct OrderId(i64);

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Once, when the application starts.
    typedflake::init(17)?;

    // Anywhere after that.
    let user_id = UserId::generate()?;
    let order_id = OrderId::generate()?;

    println!("{user_id} {order_id}");
    Ok(())
}
```

Two choices here matter in production:

- **The node, `17`, identifies this process.** Give every running instance a different number, from 0 to 1023 by default. Two instances with the same node can create the same ID.
- **The epoch is the date your IDs count from.** Pick one shortly before your first ID and never change it, or your existing IDs will mean something else.

## Cheat sheet

| To | Use |
| --- | --- |
| Create an ID | `UserId::generate()?` |
| Create an ID, waiting if this millisecond is full | `UserId::generate_blocking()?` or `UserId::generate_async().await?` |
| Create IDs without `init` | `UserId::generator(17)?.generate()?` |
| Get the integer | `id.get()` |
| Build from its integer | `UserId::from_raw(raw)?`, also in a `const` |
| Build from either integer type | `UserId::try_from(raw)?` |
| Write and read decimal text | `id.to_string()` and `text.parse::<UserId>()?` |
| Write and read short text | `id.encode()` and `UserId::decode(text)?`, with an [alphabet](#short-text-for-urls) |
| Hide what the short text shows | [`scramble`](#hiding-what-an-id-shows) |
| Know when it was created | `id.created_at()` or `id.unix_millis()` |
| Find IDs by creation time | `UserId::first_at(unix_millis)` |
| See the time, node, and sequence inside | `id.parts()` |
| Use it with Serde or PostgreSQL | A [derive](#serde-and-databases) |

Anything that builds an ID checks it, so a `UserId` is always valid. You never need to import a trait to call these methods.

## Declaring an ID

Put `#[typedflake(...)]` on a struct with one private `i64` or `u64`, above any `#[derive]`.

Prefer `i64`. Most databases have no unsigned integers, and these IDs are never negative.

You already get `Debug`, `Display`, `FromStr`, `Clone`, `Copy`, `Eq`, `Ord`, and `Hash`. Deriving them again is an error.

### Changing the layout

By default an ID allows 1024 nodes and 4096 IDs per millisecond on each node:

| Integer | Timestamp | Node | Sequence | Lasts |
| --- | --- | --- | --- | --- |
| `i64` | 41 bits | 10 bits | 12 bits | about 69 years |
| `u64` | 42 bits | 10 bits | 12 bits | about 139 years |

If that does not suit you, choose the three widths. This one lasts longer, with fewer nodes:

```rust
use typedflake::typedflake;

#[typedflake(
    epoch = "2025-01-01",
    bits(timestamp = 43, node = 8, sequence = 12),
)]
pub struct EventId(i64);
```

They can add up to at most 63 bits for `i64` and 64 for `u64`; more is a compile error. Fewer is fine and gives shorter numbers. Like the epoch, the layout must not change once you have stored IDs.

### Sharing a format

To give several IDs the same epoch and layout, put them in a constant:

```rust
use typedflake::{BitLayout, Epoch, Format, typedflake};

pub const APP_IDS: Format = Format {
    epoch: Epoch::from_date(2025, 1, 1),
    bits: BitLayout {
        timestamp: 41,
        node: 10,
        sequence: 12,
    },
};

#[typedflake(format = APP_IDS)]
pub struct UserId(i64);

#[typedflake(format = APP_IDS)]
pub struct OrderId(i64);
```

## Choosing a node

The node usually comes from your deployment, such as a replica index or an environment variable:

```rust,no_run
use typedflake::typedflake;

#[typedflake(epoch = "2025-01-01")]
pub struct UserId(i64);

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let node: u32 = std::env::var("NODE_ID")?.parse()?;
    typedflake::init(node)?;

    // Optional: fail now, not on the first ID, if the number is too large.
    UserId::default_generator()?;
    Ok(())
}
```

TypedFlake does not assign nodes for you or notice when two processes share one.

`init` works once per process, and calling it again is an error. Tests that share a process can ignore that: `let _ = typedflake::init(0);`.

### Nodes with several parts

If a process is identified by more than one number, name each part:

```rust
use typedflake::{TypedNode, typedflake};

#[derive(Debug, Clone, Copy, TypedNode)]
pub struct AppNode {
    #[node(bits = 5)]
    pub region: u8,
    #[node(bits = 5)]
    pub worker: u8,
}

#[typedflake(epoch = "2025-01-01", node = AppNode)]
pub struct UserId(i64);

fn main() -> Result<(), Box<dyn std::error::Error>> {
    typedflake::init(AppNode {
        region: 3,
        worker: 17,
    })?;

    let id = UserId::generate()?;
    assert_eq!(id.parts().node.region, 3);
    Ok(())
}
```

Fields are `u8`, `u16`, or `u32`. Their bits must add up to the node bits of the ID, and their order must not change once you have stored IDs. If some IDs use a plain number and others a struct, call `init` once for each.

### Without `init`

A generator carries its own node. It is cheap to clone and can be shared between threads:

```rust
use typedflake::typedflake;

#[typedflake(epoch = "2025-01-01")]
pub struct UserId(i64);

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let generator = UserId::generator(17)?;

    let first = generator.generate()?;
    let second = generator.generate()?;
    assert!(first < second);
    Ok(())
}
```

## When `generate()` fails

`generate()` never waits. It returns a `GenerateError` instead:

| Error | Meaning | What to do |
| --- | --- | --- |
| `NotInitialized` | `init` was not called for this kind of node | Call it at startup |
| `InvalidDefaultNode` | The node is too large for this ID | Use a smaller node or more node bits |
| `SequenceExhausted` | This millisecond has no IDs left | Retry, or use a waiting method |
| `ClockRollback` | The system clock went back more than 10 ms | Retry later; it recovers when the clock catches up |
| `ClockBeforeEpoch` | The system clock is before your epoch | Fix the clock or the epoch |
| `TimestampExhausted` | The format has run out of time | Only a new format helps, so leave enough timestamp bits from the start |

Clocks often step back a few milliseconds. Up to 10 ms, generation carries on from the last timestamp, so an ID can be that far ahead of the clock.

If you may create thousands of IDs in a burst, let TypedFlake wait for you. Both methods only wait out `SequenceExhausted`:

```rust
use typedflake::typedflake;

#[typedflake(epoch = "2025-01-01")]
pub struct UserId(i64);

async fn create_ids() -> Result<(), Box<dyn std::error::Error>> {
    // Blocks the thread.
    let id = UserId::generate_blocking()?;

    // Waits on a Tokio timer. Needs the `tokio` feature.
    let id = UserId::generate_async().await?;
    Ok(())
}
```

## Working with IDs

```rust
use typedflake::typedflake;

#[typedflake(epoch = "2025-01-01")]
pub struct UserId(i64);

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let id = UserId::generator(17)?.generate()?;

    // Integers.
    let raw: i64 = id.get();
    assert_eq!(UserId::from_raw(raw)?, id);
    assert!(UserId::from_raw(-1).is_err());

    // Text.
    let text = id.to_string();
    assert_eq!(text.parse::<UserId>()?, id);

    // Creation time.
    let created_at: std::time::SystemTime = id.created_at();
    let unix_millis: u64 = id.unix_millis();

    // What it is made of.
    let parts = id.parts();
    println!("{} {} {}", parts.elapsed_millis, parts.node, parts.sequence);
    assert_eq!(UserId::from_parts(parts)?, id);
    Ok(())
}
```

To write code for any ID type, use the `typedflake::Id` trait.

### Constants

```rust
use typedflake::typedflake;

#[typedflake(epoch = "2025-01-01")]
pub struct UserId(i64);

pub const SYSTEM_USER: UserId = match UserId::from_raw(1) {
    Ok(id) => id,
    Err(_) => panic!("not a valid UserId"),
};
```

An invalid number here is a compile error.

### Selecting by creation time

IDs sort by time, so you can select a period by ID, without another column or index:

```rust
use typedflake::typedflake;

#[typedflake(epoch = "2025-01-01")]
pub struct UserId(i64);

/// For `WHERE id >= $1 AND id < $2`.
fn january_2026() -> Option<(UserId, UserId)> {
    let start = UserId::first_at(1_767_225_600_000)?;
    let end = UserId::first_at(1_769_904_000_000)?;
    Some((start, end))
}
```

`first_at` takes Unix milliseconds and returns the smallest ID possible at that instant, or `None` if the format does not reach that far. Use it only to compare: it is not a new ID.

## Short text for URLs

`to_string()` writes up to 19 digits. For links, or codes people type, give the ID an alphabet:

```rust
use typedflake::{Alphabet, typedflake};

#[typedflake(epoch = "2025-01-01", alphabet = Alphabet::BASE62)]
pub struct UserId(i64);

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let id = UserId::from_raw(232_900_560_974_681_078)?;

    let text = id.encode(); // Works as a `&str`, without allocating.
    assert_eq!(text.as_str(), "0HCgayuFvMs");

    assert_eq!(UserId::decode("0HCgayuFvMs")?, id);
    assert!(UserId::decode("not-an-id").is_err());
    Ok(())
}
```

All the IDs of a type have the same length, and each ID has exactly one text. `to_string()`, Serde, and the database keep using the number, unless you derive [`SerdeEncoded`](#serde).

This is not encryption: anyone can decode an ID and see when it was created, unless you [hide it with a secret key](#hiding-what-an-id-shows).

| Alphabet | Characters | Length of an `i64` ID |
| --- | --- | --- |
| `Alphabet::BASE36` | `0-9 a-z` | 13 |
| `Alphabet::BASE58` | No `0`, `O`, `I`, or `l` | 11 |
| `Alphabet::BASE62` | `0-9 A-Z a-z` | 11 |
| `Alphabet::BASE64_URL` | `- 0-9 A-Z _ a-z` | 11 |

With these, the text sorts like the IDs do. `BASE64_URL` is not base64, only its characters in another order, and its text can start with `-`.

You can also make your own from 2 to 94 different ASCII characters:

```rust
use typedflake::{Alphabet, typedflake};

// Without the easily confused `0`, `1`, `i`, `l`, and `o`.
pub const FRIENDLY: Alphabet = Alphabet::new("23456789abcdefghjkmnpqrstuvwxyz");

#[typedflake(epoch = "2025-01-01", alphabet = FRIENDLY)]
pub struct InviteId(i64);
```

List the characters in ASCII order if you want the text to sort like the IDs. For code that works with any ID that has an alphabet, use the `typedflake::EncodedId` trait.

### Hiding what an ID shows

IDs created close together have similar text, and small ones, such as those imported from another system, start with a row of zeros. To make them all look random, add `scramble`:

```rust
use typedflake::{Alphabet, Scramble, typedflake};

#[typedflake(
    epoch = "2025-01-01",
    alphabet = Alphabet::BASE58,
    scramble = Scramble::unkeyed("invite"),
)]
pub struct InviteId(i64);

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let id = InviteId::from_raw(1)?;

    assert_eq!(id.encode().as_str(), "AwCHh75Evum"); // Without it: "11111111112".
    assert_eq!(InviteId::decode("AwCHh75Evum")?, id);

    assert_eq!(id.get(), 1); // The ID is the same, also in the database.
    Ok(())
}
```

`"invite"` is a label. Give each type its own, so that the same number gets different text in each.

| To | Use |
| --- | --- |
| Only change how the text looks | `Scramble::unkeyed("invite")`. Anyone can undo it. |
| Hide when IDs were created and how many there are | `Scramble::new(KEY, "invite")`, with a secret key |

Create the key once, with `openssl rand -hex 16`, and keep it out of the code. This reads it from an environment variable when you compile:

```rust,ignore
const KEY: u128 = match u128::from_str_radix(env!("ID_KEY"), 16) {
    Ok(key) if env!("ID_KEY").len() == 32 => key,
    _ => panic!("ID_KEY must be 32 hexadecimal digits"),
};
```

Set the variable wherever the code is compiled, including CI and your editor, or the build fails. Outside production, use another key. Do not add a default: a production build that lacks the real key would use it without telling you.

Before you use it:

- **Never change the key or the label** of a type whose text is already in use, and do not add `scramble` to one. Old text would decode to other IDs, usually without an error.
- **Write IDs with `encode()` or `SerdeEncoded`.** `to_string()`, `{id}`, `{id:?}`, and the `Serde` derive still show the number.
- **The key is inside the compiled program.** Do not use it in one you give to others, like a browser or mobile app.
- **Keep checking permissions.** Made-up text can decode to a valid ID. Answer the same for an ID that does not exist and one that is not allowed.
- **The text no longer sorts like the IDs.** Sort by the ID, but not in a public list if the order must stay hidden.
- **Do not show the order in another way.** If an endpoint takes any ID as a cursor, like `?after=`, its results tell which IDs are older. Accept only cursors you gave to that user, for example signed ones.
- **Keep enough bits.** The default layout has plenty. With 40 bits and a million IDs, one in a million made-up texts is a real ID, enough to estimate how many there are.

The first character is less varied than the rest. In base 36 it is always `0` or `1` for an `i64` with the default layout, so prefer base 58 or 62.

## Serde and databases

Enable the feature, then add the derive to each ID that needs it:

| For | Feature | Derive |
| --- | --- | --- |
| Serde, as a decimal string | `serde` | `typedflake::Serde` |
| Serde, as [short text](#short-text-for-urls) | `serde` | `typedflake::SerdeEncoded` |
| SQLx 0.8 or 0.9, with PostgreSQL | `sqlx-postgres` | `typedflake::SqlxPostgres` |
| `tokio-postgres` and `postgres`, through `postgres-types` 0.2 | `postgres` | `typedflake::Postgres` |

```toml
[dependencies]
typedflake = { version = "0.4", features = ["serde", "sqlx-postgres"] }
```

Use these instead of `serde::Serialize` or `sqlx::Type`, which do not compile on an ID because they would skip its checks. For a library not listed here, implement its trait by hand with `get()` and `from_raw()`.

### Serde

```rust
use serde::{Deserialize, Serialize};
use typedflake::typedflake;

#[typedflake(epoch = "2025-01-01")]
#[derive(typedflake::Serde)]
pub struct UserId(i64);

#[derive(Serialize, Deserialize)]
struct User {
    id: UserId,
    name: String,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let user = User {
        id: UserId::from_raw(9_007_199_254_740_993)?,
        name: "Alice".to_owned(),
    };
    assert_eq!(
        serde_json::to_string(&user)?,
        r#"{"id":"9007199254740993","name":"Alice"}"#
    );

    // Reads strings and integers.
    let user: User = serde_json::from_str(r#"{"id":42,"name":"Bob"}"#)?;
    assert_eq!(user.id.get(), 42);
    Ok(())
}
```

IDs are written as strings because JavaScript loses precision with numbers this large.

To send the short text instead, derive `SerdeEncoded`:

```rust
use typedflake::{Alphabet, typedflake};

#[typedflake(epoch = "2025-01-01", alphabet = Alphabet::BASE62)]
#[derive(typedflake::SerdeEncoded)]
pub struct UserId(i64);

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let id = UserId::from_raw(232_900_560_974_681_078)?;
    assert_eq!(serde_json::to_string(&id)?, r#""0HCgayuFvMs""#);

    let same: UserId = serde_json::from_str(r#""0HCgayuFvMs""#)?;
    assert_eq!(same, id);
    Ok(())
}
```

Choose one of the two for each type. `SerdeEncoded` reads only the short text, so switching an existing type to it breaks clients that send numbers.

### SQLx

Your crate also needs `sqlx` itself, version 0.8 or 0.9, with its `postgres` feature. SQLx 0.9 needs Rust 1.94.

```rust
use typedflake::typedflake;

#[typedflake(epoch = "2025-01-01")]
#[derive(typedflake::SqlxPostgres)]
pub struct UserId(i64);

#[derive(sqlx::FromRow)]
struct User {
    id: UserId,
    name: String,
}

async fn create_user(pool: &sqlx::PgPool, name: &str) -> Result<User, Box<dyn std::error::Error>> {
    let id = UserId::generate()?;

    sqlx::query("INSERT INTO users (id, name) VALUES ($1, $2)")
        .bind(id)
        .bind(name)
        .execute(pool)
        .await?;

    let user = sqlx::query_as("SELECT id, name FROM users WHERE id = $1")
        .bind(id)
        .fetch_one(pool)
        .await?;
    Ok(user)
}
```

IDs are stored as `BIGINT`. With `query!`, name the type as usual in SQLx: `id AS "id: UserId"`.

[`examples/axum-sqlx`](https://github.com/pokedotdev/typedflake/tree/main/examples/axum-sqlx) is a small web service that uses Serde and SQLx together.

### tokio-postgres and postgres

```rust
use typedflake::typedflake;

#[typedflake(epoch = "2025-01-01")]
#[derive(typedflake::Postgres)]
pub struct UserId(i64);

async fn create_user(
    client: &tokio_postgres::Client,
    name: &str,
) -> Result<UserId, Box<dyn std::error::Error>> {
    let id = UserId::generate()?;

    client
        .execute("INSERT INTO users (id, name) VALUES ($1, $2)", &[&id, &name])
        .await?;

    let row = client
        .query_one("SELECT id FROM users WHERE id = $1", &[&id])
        .await?;
    Ok(row.try_get("id")?)
}
```

Both database derives need `i64` IDs, because PostgreSQL has no unsigned 64-bit integer.

## Before production

- **Give each running process its own node.** This is what keeps IDs unique, including while a deployment replaces old instances with new ones.
- **Keep the clocks in sync.** If a clock goes back while the process is stopped, IDs can repeat after it restarts.
- **Do not change the epoch, the bits, or the node fields** of an ID you have already stored.
- **Do not change the key or label of a [`scramble`](#hiding-what-an-id-shows)** whose text is already in links or other systems.
- **Generate after `fork()`, not before.** The child would continue with the parent's node and counter. Give it its own node.
- **Use a fixed set of nodes.** Each one you generate with keeps a little memory until the process exits, so do not make one per request.
- **Do not compare numbers across types.** A `UserId` and an `OrderId` can hold the same number.
- **Expect a rough order between nodes.** IDs from one node are strictly ordered; between nodes, the order is as good as their clocks.

## Upgrading

[`MIGRATION.md`](https://github.com/pokedotdev/typedflake/blob/main/MIGRATION.md) explains what to change between versions and how to keep reading IDs from 0.1.

## Performance

Measured with `cargo bench -p typedflake --bench performance` on an AMD Ryzen 7 5700G:

| Operation | Time |
| --- | --- |
| `generate()` | 35 ns |
| `generate()`, 4 threads sharing one node | 18 ns |
| `try_from(i64)` | under 1 ns |
| `to_string()` | 25 ns |
| `parse()` | 12 ns |
| `encode()`, base 62 | 8 ns |
| `decode()`, base 62 | 14 ns |
| `encode()`, base 62 with `scramble` | 73 ns |
| `decode()`, base 62 with `scramble` | 80 ns |

## License

[MIT License](https://github.com/pokedotdev/typedflake/blob/main/LICENSE)

## Acknowledgments

**Algorithm inspirations:**

- [Twitter Snowflake](https://github.com/twitter-archive/snowflake/tree/snowflake-2010) (original algorithm)
- [Discord's Snowflake implementation](https://discord.com/developers/docs/reference#snowflakes)

**Design philosophy:**

- [The Ultimate Guide to Rust Newtypes](https://www.howtocodeit.com/articles/ultimate-guide-rust-newtypes)
