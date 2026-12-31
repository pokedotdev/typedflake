//! Scrambling the text of IDs. Nothing here needs `init`.

use std::collections::HashSet;

use proptest::prelude::*;
use typedflake::{Alphabet, DecodeIdError, EncodedId, InvalidId, Parts, Scramble, typedflake};

const KEY: u128 = 0x8f3a_1c5e_7b90_2d44_66aa_01ff_39c2_d7e1;

#[typedflake(
    epoch = "2025-01-01",
    alphabet = Alphabet::BASE58,
    scramble = Scramble::new(KEY, "user"),
)]
pub struct UserId(i64);

#[typedflake(
    epoch = "2025-01-01",
    alphabet = Alphabet::BASE58,
    scramble = Scramble::new(KEY, "order"),
)]
pub struct OrderId(i64);

#[typedflake(
    epoch = "2025-01-01",
    alphabet = Alphabet::BASE58,
    scramble = Scramble::unkeyed("invite"),
)]
pub struct InviteId(i64);

#[typedflake(
    epoch = "2025-01-01",
    alphabet = Alphabet::BASE62,
    scramble = Scramble::new(KEY, "user"),
)]
pub struct UnsignedId(u64);

#[typedflake(
    epoch = "2025-01-01",
    bits(timestamp = 32, node = 5, sequence = 8),
    alphabet = Alphabet::BASE36,
    scramble = Scramble::new(KEY, "user"),
)]
pub struct ReducedId(i64);

#[typedflake(
    epoch = "2025-01-01",
    bits(timestamp = 1, node = 0, sequence = 1),
    alphabet = Alphabet::BASE58,
    scramble = Scramble::new(KEY, "user"),
)]
pub struct MinimalId(i64);

const RAW: i64 = 232_900_560_974_681_078;

/// The expected text comes from a separate implementation. It must never
/// change: links that use it would point to other IDs.
#[test]
fn scrambled_text_never_changes() {
    fn check<I: EncodedId>(cases: &[(u64, &str)]) {
        for &(raw, text) in cases {
            let id = I::try_from(raw).unwrap();
            assert_eq!(id.encode().as_str(), text);
            assert_eq!(I::decode(text), Ok(id));
        }
    }

    check::<UserId>(&[
        (0, "9TuWF7tQQft"),
        (1, "EELgzNmU4yJ"),
        (RAW as u64, "BVxMNLQqPwf"),
        (i64::MAX as u64, "7eMkTCoYfV7"),
    ]);
    check::<OrderId>(&[(0, "4aWqHMAJqFF"), (1, "8VxizkvpnZX")]);
    check::<InviteId>(&[(0, "J1zHFiopLe9"), (1, "AwCHh75Evum")]);
    check::<UnsignedId>(&[
        (0, "AQjhcAdCr5c"),
        (1, "7tzZydMggQI"),
        (u64::MAX, "1ImPgQJ8mNA"),
    ]);
    check::<ReducedId>(&[
        (0, "0scy29kzn"),
        (1, "1me7nyc70"),
        ((1 << 45) - 1, "1kfrdggu0"),
    ]);
    check::<MinimalId>(&[(0, "3"), (1, "4"), (2, "2"), (3, "1")]);
}

#[test]
fn imported_ids_do_not_share_a_visible_prefix() {
    let texts: HashSet<String> = (1..=1000)
        .map(|legacy_id| {
            let id = UserId::from_parts(Parts {
                elapsed_millis: legacy_id,
                node: 0,
                sequence: 0,
            })
            .unwrap();
            id.encode()[..4].to_owned()
        })
        .collect();
    // Without scrambling, all of them start with `1111`.
    assert!(texts.len() > 990, "{} distinct prefixes", texts.len());
}

#[test]
fn only_the_encoded_text_is_scrambled() {
    let id = UserId::from_raw(RAW).unwrap();
    assert_eq!(id.get(), RAW);
    assert_eq!(id.to_string(), RAW.to_string());
    assert_eq!(RAW.to_string().parse(), Ok(id));
    assert_eq!(format!("{id:?}"), format!("UserId({RAW})"));
}

#[test]
fn text_outside_the_format_is_rejected_before_unscrambling() {
    // `cgzh6phq8` is 2^45 in base 36, the first value that does not fit.
    // The error reports the value in the text, not an unscrambled one.
    for (text, value) in [("cgzh6phq8", 1 << 45), ("zzzzzzzzz", 36_u64.pow(9) - 1)] {
        assert_eq!(
            ReducedId::decode(text),
            Err(DecodeIdError::Invalid(InvalidId::ReservedBits {
                value,
                max: (1 << 45) - 1
            }))
        );
    }
    assert_eq!(
        "cgzh6phq8".len(),
        ReducedId::from_raw(0).unwrap().encode().len(),
        "the text must be rejected for its value, not its length"
    );

    // Only 4 of the 58 one-character texts are IDs, each a different one.
    let ids: Vec<_> = Alphabet::BASE58
        .as_str()
        .split("")
        .filter_map(|text| MinimalId::decode(text).ok())
        .collect();
    assert_eq!(ids.len(), 4);
    assert_eq!(ids.iter().collect::<HashSet<_>>().len(), 4);
}

proptest! {
    #[test]
    fn valid_ids_round_trip(raw in 0..=i64::MAX, wide in any::<u64>()) {
        let id = UserId::try_from(raw).unwrap();
        prop_assert_eq!(UserId::decode(&id.encode()), Ok(id));
        let id = InviteId::try_from(raw).unwrap();
        prop_assert_eq!(InviteId::decode(&id.encode()), Ok(id));
        let id = ReducedId::try_from(raw >> 18).unwrap();
        prop_assert_eq!(ReducedId::decode(&id.encode()), Ok(id));
        let id = UnsignedId::try_from(wide).unwrap();
        prop_assert_eq!(UnsignedId::decode(&id.encode()), Ok(id));
    }

    #[test]
    fn accepted_text_is_the_only_text_of_its_id(
        full in "[1-9A-HJ-NP-Za-km-z]{11}",
        reduced in "[0-9a-z]{9}",
    ) {
        if let Ok(id) = UserId::decode(&full) {
            prop_assert_eq!(id.encode(), full.as_str());
        }
        if let Ok(id) = ReducedId::decode(&reduced) {
            prop_assert_eq!(id.encode(), reduced.as_str());
        }
    }
}
