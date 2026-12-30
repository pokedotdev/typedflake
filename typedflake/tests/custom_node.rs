//! `Node` is public, so its values are checked even when `pack` is wrong.

use typedflake::{InitError, InvalidId, Node, NodeError, Parts, typedflake};

/// Claims 10 bits but packs whatever it holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct UncheckedNode(u64);

impl Node for UncheckedNode {
    const BITS: Option<u8> = Some(10);

    fn pack(self, _bits: u8) -> Result<u64, NodeError> {
        Ok(self.0)
    }

    fn unpack(raw: u64, _bits: u8) -> Self {
        Self(raw)
    }
}

#[typedflake(epoch = "2025-01-01", node = UncheckedNode)]
struct UserId(i64);

#[test]
fn nodes_wider_than_the_format_are_rejected_everywhere() {
    // One bit too many, the sign bit once shifted, and a value that shifts out
    // of the integer entirely and would collide with node 0.
    for value in [1 << 10, 1 << 51, 1 << 52, u64::MAX] {
        let node = UncheckedNode(value);
        let error = NodeError::new("node", value, 1023);

        assert!(UserId::generator(node).is_err());
        assert_eq!(
            UserId::from_parts(Parts {
                elapsed_millis: 10,
                node,
                sequence: 0,
            }),
            Err(InvalidId::Node(error))
        );
        assert_eq!(typedflake::init(node), Err(InitError::InvalidNode(error)));
    }

    let widest = UncheckedNode(1023);
    let id = UserId::generator(widest).unwrap().generate().unwrap();
    assert_eq!(id.parts().node, widest);
}
