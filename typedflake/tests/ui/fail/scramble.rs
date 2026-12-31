use typedflake::{Alphabet, typedflake};

#[typedflake(epoch = "2025-01-01", scramble = typedflake::Scramble::unkeyed("user"))]
struct WithoutAlphabet(i64);

#[typedflake(
    epoch = "2025-01-01",
    alphabet = Alphabet::BASE58,
    scramble = typedflake::Scramble::unkeyed("user"),
    scramble = typedflake::Scramble::unkeyed("order"),
)]
struct DuplicateScramble(i64);

#[typedflake(epoch = "2025-01-01", alphabet = Alphabet::BASE58, scramble = "user")]
struct ScrambleNotConstant(i64);

fn main() {}
