//! Lossless SQL values for collected facts saved in a checkpoint.
use rusqlite::types::Value;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

#[derive(Serialize, Deserialize)]
enum Cell {
    Null,
    Integer(i64),
    Real(u64),
    Text(String),
    Blob(Vec<u8>),
}

pub(crate) fn serialize<S: Serializer>(rows: &[Vec<Value>], out: S) -> Result<S::Ok, S::Error> {
    rows.iter().map(|row| row.iter().map(|v| match v {
        Value::Null => Cell::Null,
        Value::Integer(n) => Cell::Integer(*n),
        Value::Real(n) => Cell::Real(n.to_bits()),
        Value::Text(s) => Cell::Text(s.clone()),
        Value::Blob(b) => Cell::Blob(b.clone()),
    }).collect::<Vec<_>>()).collect::<Vec<_>>().serialize(out)
}

pub(crate) fn deserialize<'de, D: Deserializer<'de>>(input: D) -> Result<Vec<Vec<Value>>, D::Error> {
    let rows = Vec::<Vec<Cell>>::deserialize(input)?;
    Ok(rows.into_iter().map(|row| row.into_iter().map(|cell| match cell {
        Cell::Null => Value::Null,
        Cell::Integer(n) => Value::Integer(n),
        Cell::Real(n) => Value::Real(f64::from_bits(n)),
        Cell::Text(s) => Value::Text(s),
        Cell::Blob(b) => Value::Blob(b),
    }).collect()).collect())
}
