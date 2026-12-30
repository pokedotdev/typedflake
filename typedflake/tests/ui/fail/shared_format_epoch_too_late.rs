use typedflake::{BitLayout, Epoch, Format, typedflake};

const TOO_LATE: Format = Format {
    epoch: Epoch::new(u64::MAX),
    bits: BitLayout {
        timestamp: 41,
        node: 10,
        sequence: 12,
    },
};

#[typedflake(format = TOO_LATE)]
struct UserId(i64);

fn main() {}
