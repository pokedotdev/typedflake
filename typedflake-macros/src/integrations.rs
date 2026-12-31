//! Opt-in integration derives.
//!
//! Each derive only forwards to shared implementations in the runtime, which
//! reach the ID through its `Id` implementation. [`sqlx_postgres`] is the
//! exception.

use proc_macro2::{Span, TokenStream};
use quote::quote;
use syn::{DeriveInput, Ident};

use crate::util::{self, Repr};

fn require_feature(enabled: bool, derive: &str, feature: &str) -> syn::Result<()> {
    if enabled {
        return Ok(());
    }
    Err(syn::Error::new(
        Span::call_site(),
        format!("`typedflake::{derive}` requires the `{feature}` feature of `typedflake`"),
    ))
}

/// PostgreSQL has no unsigned 64-bit integer, and a full-width `u64` is never
/// stored as a negative `BIGINT`.
fn require_signed(input: &DeriveInput, derive: &str) -> syn::Result<()> {
    let id = util::id_field(input, &format!("`typedflake::{derive}`"))?;
    if id.repr == Repr::U64 {
        return Err(syn::Error::new_spanned(
            id.integer,
            format!(
                "`typedflake::{derive}` supports only `i64` IDs; PostgreSQL `BIGINT` cannot \
                 hold every `u64`"
            ),
        ));
    }
    Ok(())
}

pub fn serde(input: &DeriveInput) -> syn::Result<TokenStream> {
    serde_impls(input, "Serde", "serialize", "deserialize")
}

pub fn serde_encoded(input: &DeriveInput) -> syn::Result<TokenStream> {
    serde_impls(
        input,
        "SerdeEncoded",
        "serialize_encoded",
        "deserialize_encoded",
    )
}

fn serde_impls(
    input: &DeriveInput,
    derive: &str,
    serialize: &str,
    deserialize: &str,
) -> syn::Result<TokenStream> {
    require_feature(cfg!(feature = "serde"), derive, "serde")?;
    util::id_field(input, &format!("`typedflake::{derive}`"))?;

    let tf = util::crate_path();
    let serde = quote!(#tf::__private::serde);
    let name = &input.ident;
    let serialize = Ident::new(serialize, Span::call_site());
    let deserialize = Ident::new(deserialize, Span::call_site());

    Ok(quote! {
        impl #serde::Serialize for #name {
            fn serialize<S: #serde::Serializer>(
                &self,
                serializer: S,
            ) -> ::core::result::Result<S::Ok, S::Error> {
                #serde::#serialize(self, serializer)
            }
        }

        impl<'de> #serde::Deserialize<'de> for #name {
            fn deserialize<D: #serde::Deserializer<'de>>(
                deserializer: D,
            ) -> ::core::result::Result<Self, D::Error> {
                #serde::#deserialize(deserializer)
            }
        }
    })
}

/// Unlike the other derives, this one names the caller's own `sqlx` and keeps
/// its code here. The PostgreSQL side of SQLx's traits is the same in every
/// supported version, so one expansion serves them all, and the runtime does
/// not have to depend on each version.
pub fn sqlx_postgres(input: &DeriveInput) -> syn::Result<TokenStream> {
    require_feature(
        cfg!(feature = "sqlx-postgres"),
        "SqlxPostgres",
        "sqlx-postgres",
    )?;
    require_signed(input, "SqlxPostgres")?;

    let sqlx = util::sqlx_path()?;
    let pg = quote!(#sqlx::postgres);
    let db = quote!(#pg::Postgres);
    let i64 = quote!(::core::primitive::i64);
    let result = quote!(::core::result::Result);
    let error = quote!(#sqlx::error::BoxDynError);
    let name = &input.ident;

    Ok(quote! {
        impl #sqlx::Type<#db> for #name {
            fn type_info() -> #pg::PgTypeInfo {
                <#i64 as #sqlx::Type<#db>>::type_info()
            }

            fn compatible(ty: &#pg::PgTypeInfo) -> ::core::primitive::bool {
                <#i64 as #sqlx::Type<#db>>::compatible(ty)
            }
        }

        impl #pg::PgHasArrayType for #name {
            fn array_type_info() -> #pg::PgTypeInfo {
                <#i64 as #pg::PgHasArrayType>::array_type_info()
            }
        }

        impl<'q> #sqlx::Encode<'q, #db> for #name {
            fn encode_by_ref(
                &self,
                buffer: &mut #pg::PgArgumentBuffer,
            ) -> #result<#sqlx::encode::IsNull, #error> {
                <#i64 as #sqlx::Encode<'q, #db>>::encode_by_ref(&self.get(), buffer)
            }
        }

        // Decodes through ID validation, so a negative or out-of-range `BIGINT`
        // is an error instead of an invalid ID.
        impl<'r> #sqlx::Decode<'r, #db> for #name {
            fn decode(value: #pg::PgValueRef<'r>) -> #result<Self, #error> {
                let raw = <#i64 as #sqlx::Decode<'r, #db>>::decode(value)?;
                ::core::result::Result::Ok(
                    <Self as ::core::convert::TryFrom<#i64>>::try_from(raw)?
                )
            }
        }
    })
}

pub fn postgres(input: &DeriveInput) -> syn::Result<TokenStream> {
    require_feature(cfg!(feature = "postgres"), "Postgres", "postgres")?;
    require_signed(input, "Postgres")?;

    let tf = util::crate_path();
    let postgres = quote!(#tf::__private::postgres);
    let name = &input.ident;

    Ok(quote! {
        impl #postgres::ToSql for #name {
            fn to_sql(
                &self,
                ty: &#postgres::Type,
                out: &mut #postgres::BytesMut,
            ) -> ::core::result::Result<#postgres::IsNull, #postgres::BoxError> {
                #postgres::to_sql(self, ty, out)
            }

            fn accepts(ty: &#postgres::Type) -> ::core::primitive::bool {
                #postgres::accepts(ty)
            }

            #postgres::to_sql_checked!();
        }

        impl<'a> #postgres::FromSql<'a> for #name {
            fn from_sql(
                ty: &#postgres::Type,
                raw: &'a [::core::primitive::u8],
            ) -> ::core::result::Result<Self, #postgres::BoxError> {
                #postgres::from_sql(ty, raw)
            }

            fn accepts(ty: &#postgres::Type) -> ::core::primitive::bool {
                #postgres::accepts(ty)
            }
        }
    })
}
