//! Restore closed currency codes without leaking strings or guessing symbols.
use serde::{Deserialize, Deserializer};
type Price = (&'static str, i64);

fn code<E: serde::de::Error>(value: &str) -> Result<&'static str, E> {
    if value == "$" { return Ok("$") }
    crate::ai::amount::currency_code(value).ok_or_else(|| E::custom("Unknown currency"))
}

pub(super) fn currency<'de, D: Deserializer<'de>>(input: D) -> Result<&'static str, D::Error> {
    code(&String::deserialize(input)?)
}

pub(super) fn price<'de, D: Deserializer<'de>>(input: D) -> Result<Option<Price>, D::Error> {
    Option::<(String, i64)>::deserialize(input)?.map(|(c, n)| Ok((code(&c)?, n))).transpose()
}

pub(super) fn prices<'de, D: Deserializer<'de>>(input: D) -> Result<Vec<Price>, D::Error> {
    Vec::<(String, i64)>::deserialize(input)?.into_iter().map(|(c, n)| Ok((code(&c)?, n))).collect()
}

pub(super) mod gaps {
    use serde::{Deserialize, Deserializer, Serialize, Serializer};
    use std::collections::HashMap;
    type Gaps = HashMap<Vec<String>, String>;

    pub(crate) fn serialize<S: Serializer>(gaps: &Gaps, out: S) -> Result<S::Ok, S::Error> {
        gaps.iter().collect::<Vec<_>>().serialize(out)
    }

    pub(crate) fn deserialize<'de, D: Deserializer<'de>>(input: D) -> Result<Gaps, D::Error> {
        Ok(Vec::<(Vec<String>, String)>::deserialize(input)?.into_iter().collect())
    }
}
