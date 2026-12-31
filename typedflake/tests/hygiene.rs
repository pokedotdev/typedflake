//! Generated code must not depend on what names mean where an ID is declared.

#![allow(non_camel_case_types, dead_code)]

mod shadowed {
    pub struct str;
    pub struct u64;
    pub struct bool;
    pub struct Option;
    pub struct Result;
    pub struct Some;
    pub struct Ok;
    pub struct Err;
    pub struct String;
    pub struct Validated;
    pub struct scramble;

    #[derive(Clone, Copy, typedflake::TypedNode)]
    pub struct AppNode {
        #[node(bits = 10)]
        pub worker: u16,
    }

    #[typedflake::typedflake(
        epoch = "2025-01-01",
        node = AppNode,
        alphabet = typedflake::Alphabet::BASE62,
        scramble = typedflake::Scramble::unkeyed("user"),
    )]
    pub struct UserId(i64);
}

#[test]
fn ids_work_where_common_names_are_shadowed() {
    let id = shadowed::UserId::try_from(4_198_401_i64).unwrap();
    assert_eq!(id.to_string().parse(), Ok(id));
    assert_eq!(shadowed::UserId::decode(&id.encode()), Ok(id));
    assert_eq!(id.parts().node.worker, 1);
}
