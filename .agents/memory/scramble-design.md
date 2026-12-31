---
description: Why `Scramble` uses a SipHash Feistel network and const keys; open before changing it or adding key or codec options.
---

`Scramble` serves two uses with one algorithm: privacy (`new`, secret key) and looks only (`unkeyed`).

**Why these choices**

- Width: formats use 2 to 64 bits, not always 63. Permuting exactly those bits keeps the text length and range checks.
- One algorithm: a faster unkeyed mixer would save about 60 ns per ID, not worth a second output frozen forever.
- Rejected: multiply-xorshift (no security), Speck64 (needs all 64 bits, or cycle walking that takes about 2^19 steps at 45 bits), FF1 (needs AES).
- No runtime key: Serde's `Deserialize` has no context, so it would need a global, against the rule that pure operations stay pure. If needed, add `encode_with(&scramble)` and `decode_with(&scramble, text)`, which cannot serve `SerdeEncoded`.
- The label is explicit because deriving it from the type name would change the text on a rename.
- Not in `Alphabet`, which is shared between types and documented as keeping the order.

**How to apply:** never change the output for an existing key, label, and format; add a constructor instead. The security proof covers balanced halves; applying it to odd widths (32/31) is reasoning, not a cited result.
