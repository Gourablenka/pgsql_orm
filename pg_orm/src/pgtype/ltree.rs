use sqlx::postgres::{PgArgumentBuffer, PgTypeInfo, PgValueRef};
use sqlx::{Decode, Encode, Postgres, Type};
use std::fmt::{Display, Formatter, Result as FmtResult};
use std::str::FromStr;

#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct LTree<T> {
    pub tree: Vec<T>,
}

impl<T> LTree<T> {
    pub fn new(tree: Vec<T>) -> Self {
        Self { tree }
    }
}

// ==========================================
// 1. Display (Required by PgType trait)
// ==========================================
impl<T: ToString> Display for LTree<T> {
    fn fmt(&self, f: &mut Formatter<'_>) -> FmtResult {
        let joined = self
            .tree
            .iter()
            .map(|node| node.to_string())
            .collect::<Vec<_>>()
            .join(".");
        write!(f, "{}", joined)
    }
}
// ==========================================
// 2. SQLx Type Registration
// ==========================================
impl<T> Type<Postgres> for LTree<T> {
    fn type_info() -> PgTypeInfo {
        PgTypeInfo::with_name("ltree")
    }
}

// ==========================================
// 3. SQLx Encode (Vec<T> -> "a.b.c")
// ==========================================
impl<'q, T: ToString> Encode<'q, Postgres> for LTree<T> {
    fn encode_by_ref(
        &self,
        buf: &mut PgArgumentBuffer,
    ) -> Result<sqlx::encode::IsNull, sqlx::error::BoxDynError> {
        // <-- Updated return type
        let joined = self.to_string(); // Uses the Display trait above
        Encode::<Postgres>::encode(joined, buf)
    }
}

// ==========================================
// 4. SQLx Decode ("a.b.c" -> Vec<T>)
// ==========================================
impl<'r, T: FromStr> Decode<'r, Postgres> for LTree<T>
where
    T::Err: std::error::Error + Send + Sync + 'static,
{
    fn decode(value: PgValueRef<'r>) -> Result<Self, sqlx::error::BoxDynError> {
        let s = <&str as Decode<Postgres>>::decode(value)?;

        if s.is_empty() {
            return Ok(LTree { tree: Vec::new() });
        }

        let tree = s
            .split('.')
            .map(|part| part.parse::<T>())
            .collect::<Result<Vec<T>, _>>()?;

        Ok(LTree { tree })
    }
}
