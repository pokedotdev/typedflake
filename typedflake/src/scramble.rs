//! Keyed, reversible scrambling of the integer behind an ID's encoded text.
//!
//! A Feistel network over exactly the bits of the ID's format: every round
//! XORs one half of the value with a hash of the other half, so repeating the
//! rounds backwards undoes them, whatever the hash returns. That makes it a
//! bijection for every width by construction.
//!
//! The hash is SipHash-2-4, a keyed pseudorandom function with published test
//! vectors. Against someone who can both see chosen IDs encoded and submit
//! chosen text, four rounds are proven only well below 2^(h/2) texts, where h is
//! the bits in a half: about 65,000 for the default layout. Six are the fewest
//! proven well below 2^h (Patarin, "Security of Random Feistel Schemes with 5 or
//! More Rounds", CRYPTO 2004), assuming an ideal hash and equal halves.
//!
//! **The output is frozen.** Text written with it lives in links and other
//! systems, so a different algorithm needs a new constructor, not a change here.

use core::fmt;

const ROUNDS: u64 = 6;

const MAX_LABEL_LEN: usize = 255;

/// Makes the text of an ID look random, reversibly.
///
/// Give it to the `scramble` option of
/// [`#[typedflake]`](macro@crate::typedflake), next to an `alphabet`. Only
/// `encode`, `decode`, and [`SerdeEncoded`](macro@crate::SerdeEncoded) use it:
/// the ID keeps its integer, and `Display`, `Debug`,
/// [`Serde`](macro@crate::Serde), and databases keep showing it.
///
/// - [`new`](Self::new) takes a secret key. Without the key, the text does not
///   tell when or where the ID was created, or how many there are.
/// - [`unkeyed`](Self::unkeyed) has no secret. It only changes how the text
///   looks, and anyone can undo it.
///
/// ```
/// use typedflake::{Alphabet, Scramble, typedflake};
///
/// #[typedflake(
///     epoch = "2025-01-01",
///     alphabet = Alphabet::BASE58,
///     scramble = Scramble::unkeyed("invite"),
/// )]
/// pub struct InviteId(i64);
///
/// let id = InviteId::from_raw(1)?;
/// let text = id.encode();
///
/// assert_eq!(text.as_str(), "AwCHh75Evum");
/// assert_eq!(InviteId::decode(&text)?, id);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
///
/// The key, the label, and the format all decide the text. Changing any of them
/// makes existing text decode to a different ID, usually without an error.
///
/// Scrambled text does not sort like the IDs do, and it does not replace access
/// checks: made-up text often decodes to a valid ID. An ID type with few bits
/// cannot be private, since all its values can be tried. Neither is the order of
/// IDs if something else shows it, such as a public list sorted by ID or an
/// endpoint that accepts any ID as a cursor.
#[derive(Clone, Copy)]
pub struct Scramble {
    /// Derived from the key and label, so the key itself is not kept.
    subkey: [u64; 2],
}

impl Scramble {
    /// Scrambles with a secret key.
    ///
    /// Generate the key once, for example with `openssl rand -hex 16`, and keep
    /// it out of the source code. It ends up in the compiled program, so do not
    /// use it in one you hand out, such as a browser or mobile client.
    ///
    /// `label` separates ID types that share a key: with different labels, the
    /// same integer gets unrelated text. It is not secret. Use a fixed name for
    /// the type, such as `"user"`.
    ///
    /// # Panics
    ///
    /// Panics if the upper 64 bits of the key are zero, which a random key never
    /// has in practice, or if `label` is empty or longer than 255 bytes. In a
    /// const context this is a compile-time error.
    #[must_use]
    pub const fn new(key: u128, label: &str) -> Self {
        assert!(
            key >> 64 != 0,
            "a scramble key must be 128 random bits; to scramble without a secret, use \
             `Scramble::unkeyed`"
        );
        Self::derive(key, label)
    }

    /// Scrambles without a secret, only for looks: anyone can undo it.
    ///
    /// `label` separates ID types, as in [`new`](Self::new).
    ///
    /// # Panics
    ///
    /// Panics if `label` is empty or longer than 255 bytes. In a const context
    /// this is a compile-time error.
    #[must_use]
    pub const fn unkeyed(label: &str) -> Self {
        Self::derive(0, label)
    }

    const fn derive(key: u128, label: &str) -> Self {
        let label = label.as_bytes();
        assert!(!label.is_empty(), "a scramble label must not be empty");
        assert!(
            label.len() <= MAX_LABEL_LEN,
            "a scramble label holds at most 255 bytes"
        );

        // The first byte tells the two halves of the subkey apart.
        let mut message = [0; MAX_LABEL_LEN + 1];
        let mut index = 0;
        while index < label.len() {
            message[index + 1] = label[index];
            index += 1;
        }
        let key = [key as u64, (key >> 64) as u64];
        let low = sip_hash(key, message.split_at(label.len() + 1).0);
        message[0] = 1;
        let high = sip_hash(key, message.split_at(label.len() + 1).0);
        Self {
            subkey: [low, high],
        }
    }

    /// Permutes the values of `bits` bits, which must be between 2 and 64.
    #[inline]
    pub(crate) fn apply(&self, bits: u32, value: u64) -> u64 {
        (0..ROUNDS).fold(value, |value, round| self.round(bits, round, value))
    }

    /// Undoes [`apply`](Self::apply). `value` must fit in `bits`.
    #[inline]
    pub(crate) fn invert(&self, bits: u32, value: u64) -> u64 {
        (0..ROUNDS)
            .rev()
            .fold(value, |value, round| self.round(bits, round, value))
    }

    /// XORs one half with a hash of the other, which stays as it is. Running
    /// the same round again therefore undoes it.
    #[inline]
    fn round(&self, bits: u32, round: u64, value: u64) -> u64 {
        let low_bits = bits.div_ceil(2);
        let low = value & ((1 << low_bits) - 1);
        let high = value >> low_bits;
        let (other, width, shift) = if round.is_multiple_of(2) {
            (high, low_bits, 0)
        } else {
            (low, bits - low_bits, low_bits)
        };

        // The width is part of the input so that formats of different sizes
        // that share a key and label are not related.
        let input = (round << 56) | (u64::from(bits) << 48) | other;
        let hash = sip_hash(self.subkey, &input.to_le_bytes());
        value ^ ((hash >> (64 - width)) << shift)
    }
}

/// Leaves out the subkey, which is enough to undo the scrambling.
impl fmt::Debug for Scramble {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Scramble").finish_non_exhaustive()
    }
}

/// SipHash-2-4 with a 64-bit output. The standard library's version is
/// deprecated and not `const`.
#[inline]
const fn sip_hash(key: [u64; 2], message: &[u8]) -> u64 {
    let mut state = [
        key[0] ^ 0x736f_6d65_7073_6575,
        key[1] ^ 0x646f_7261_6e64_6f6d,
        key[0] ^ 0x6c79_6765_6e65_7261,
        key[1] ^ 0x7465_6462_7974_6573,
    ];

    let mut rest = message;
    while let Some((word, tail)) = rest.split_first_chunk() {
        state = sip_absorb(state, u64::from_le_bytes(*word));
        rest = tail;
    }

    // The last word holds the leftover bytes and the length modulo 256.
    let mut last = (message.len() as u64) << 56;
    let mut index = 0;
    while index < rest.len() {
        last |= (rest[index] as u64) << (8 * index);
        index += 1;
    }
    state = sip_absorb(state, last);

    state[2] ^= 0xff;
    state = sip_round(sip_round(sip_round(sip_round(state))));
    state[0] ^ state[1] ^ state[2] ^ state[3]
}

#[inline]
const fn sip_absorb(mut state: [u64; 4], word: u64) -> [u64; 4] {
    state[3] ^= word;
    state = sip_round(sip_round(state));
    state[0] ^= word;
    state
}

#[inline]
const fn sip_round([mut a, mut b, mut c, mut d]: [u64; 4]) -> [u64; 4] {
    a = a.wrapping_add(b);
    b = b.rotate_left(13) ^ a;
    a = a.rotate_left(32);
    c = c.wrapping_add(d);
    d = d.rotate_left(16) ^ c;
    a = a.wrapping_add(d);
    d = d.rotate_left(21) ^ a;
    c = c.wrapping_add(b);
    b = b.rotate_left(17) ^ c;
    c = c.rotate_left(32);
    [a, b, c, d]
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEY: u128 = 0x8f3a_1c5e_7b90_2d44_66aa_01ff_39c2_d7e1;

    #[test]
    fn sip_hash_matches_the_published_vectors() {
        let key = [0x0706_0504_0302_0100, 0x0f0e_0d0c_0b0a_0908];
        let message: [u8; 15] = core::array::from_fn(|index| index as u8);
        for (len, hash) in [
            (0, 0x726f_db47_dd0e_0e31),
            (1, 0x74f8_39c5_93dc_67fd),
            (7, 0xab02_00f5_8b01_d137),
            (8, 0x93f5_f579_9a93_2462),
            (15, 0xa129_ca61_49be_45e5),
        ] {
            assert_eq!(sip_hash(key, &message[..len]), hash, "{len} bytes");
        }
    }

    #[test]
    #[expect(deprecated, reason = "the only SipHash-2-4 in the standard library")]
    fn sip_hash_matches_the_standard_library_for_every_label_length() {
        use core::hash::{Hasher, SipHasher};

        let message: [u8; MAX_LABEL_LEN + 1] = core::array::from_fn(|index| index as u8);
        for len in 0..=message.len() {
            let mut hasher = SipHasher::new_with_keys(1, 2);
            hasher.write(&message[..len]);
            assert_eq!(sip_hash([1, 2], &message[..len]), hasher.finish());
        }
    }

    #[test]
    fn every_small_width_is_a_bijection() {
        let scramble = Scramble::new(KEY, "user");
        for bits in 2..=16 {
            let mut seen = vec![false; 1 << bits];
            for value in 0..1 << bits {
                let scrambled = scramble.apply(bits, value);
                assert!(!core::mem::replace(&mut seen[scrambled as usize], true));
                assert_eq!(scramble.invert(bits, scrambled), value);
            }
        }
    }

    #[test]
    fn every_width_round_trips_within_its_bits() {
        let scramble = Scramble::new(KEY, "user");
        for bits in 2..=64 {
            let max = u64::MAX >> (64 - bits);
            for value in [0, 1, max / 3, max / 2, max - 1, max] {
                let scrambled = scramble.apply(bits, value);
                assert!(scrambled <= max);
                assert_eq!(scramble.invert(bits, scrambled), value);
            }
        }
    }

    /// Computed with a separate implementation. If this fails, text that is
    /// already in use would decode to other IDs: fix the code, not the values.
    #[test]
    fn output_never_changes() {
        let keyed = Scramble::new(KEY, "user");
        let unkeyed = Scramble::unkeyed("user");
        for (bits, value, with_key, without_key) in [
            (
                2,
                0x0000_0000_0000_0000,
                0x0000_0000_0000_0002,
                0x0000_0000_0000_0000,
            ),
            (
                2,
                0x0000_0000_0000_0001,
                0x0000_0000_0000_0003,
                0x0000_0000_0000_0001,
            ),
            (
                2,
                0x0000_0000_0000_0002,
                0x0000_0000_0000_0001,
                0x0000_0000_0000_0003,
            ),
            (
                2,
                0x0000_0000_0000_0003,
                0x0000_0000_0000_0000,
                0x0000_0000_0000_0002,
            ),
            (
                45,
                0x0000_0000_0000_0000,
                0x0000_0205_7007_9c83,
                0x0000_0008_fbc0_50c0,
            ),
            (
                45,
                0x0000_0000_0000_0001,
                0x0000_0429_726d_c53c,
                0x0000_189e_97ab_c9c7,
            ),
            (
                45,
                0x0000_1fff_ffff_ffff,
                0x0000_0405_bd78_2238,
                0x0000_19d3_7eb9_ad2d,
            ),
            (
                63,
                0x0000_0000_0000_0000,
                0x329a_2d47_1927_0c93,
                0x7800_2b01_1977_569b,
            ),
            (
                63,
                0x0000_0000_0000_0001,
                0x4f18_d190_9b19_b205,
                0x2274_5911_0124_24fb,
            ),
            (
                63,
                0x033b_6dd3_84e2_93f6,
                0x3ec5_4bfe_0075_688a,
                0x259c_f739_b57f_4930,
            ),
            (
                63,
                0x7fff_ffff_ffff_ffff,
                0x27b8_f3f9_c3b1_3f4e,
                0x71ef_1ab4_f8d5_ddc5,
            ),
            (
                64,
                0x0000_0000_0000_0000,
                0x797f_c8a4_e77a_1700,
                0x9b2a_ad68_758f_1f41,
            ),
            (
                64,
                0x0000_0000_0000_0001,
                0x5c0d_6fd0_a841_4ab6,
                0x898d_bb0e_03a0_62d7,
            ),
            (
                64,
                0xffff_ffff_ffff_ffff,
                0x0f2d_06be_483e_7a0c,
                0xf3ad_07cb_ce96_3afd,
            ),
        ] {
            assert_eq!(keyed.apply(bits, value), with_key, "{value} in {bits} bits");
            assert_eq!(
                unkeyed.apply(bits, value),
                without_key,
                "{value} in {bits} bits"
            );
        }
    }

    #[test]
    fn debug_does_not_show_the_subkey() {
        assert_eq!(
            format!("{:?}", Scramble::new(KEY, "user")),
            "Scramble { .. }"
        );
    }

    #[test]
    fn labels_can_be_up_to_255_bytes() {
        let label = "a".repeat(255);
        let scramble = Scramble::unkeyed(&label);
        // The last byte counts too.
        assert_ne!(scramble.subkey, Scramble::unkeyed(&label[1..]).subkey);
    }

    #[test]
    #[should_panic(expected = "at most 255 bytes")]
    fn longer_labels_are_rejected() {
        let _ = Scramble::unkeyed(&"a".repeat(256));
    }

    #[test]
    #[should_panic(expected = "must not be empty")]
    fn empty_labels_are_rejected() {
        let _ = Scramble::unkeyed("");
    }

    #[test]
    fn a_key_with_any_upper_bit_is_accepted() {
        let _ = Scramble::new(1 << 64, "user");
    }

    #[test]
    #[should_panic(expected = "128 random bits")]
    fn short_keys_are_rejected() {
        let _ = Scramble::new(u64::MAX as u128, "user");
    }
}
