use sqlx::postgres::{PgArgumentBuffer, PgTypeInfo, PgValueFormat, PgValueRef};
use sqlx::{Decode, Encode, Postgres, Type, ValueRef};
use std::fmt::{Display, Formatter, Result as FmtResult};
use std::str::FromStr;

use crate::pgtype::pg_type::IsPublic;
use crate::pgtype::pg_type::PubType;

#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct LTree<T> {
    pub tree: Vec<T>,
}

impl<T> LTree<T> {
    pub fn new(tree: Vec<T>) -> Self {
        Self { tree }
    }
}
impl<T> LTree<T>
where
    T: FromStr,
    T::Err: std::error::Error + Send + Sync + 'static,
{
    pub fn from_str(value: &str, separator: &str) -> Result<Self, T::Err> {
        let tree = value
            .split(separator)
            .map(|part| part.parse::<T>())
            .collect::<Result<Vec<_>, _>>()?;

        Ok(Self { tree })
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
// 3. SQLx Encode (Vec<T> -> Binary "ltree")
// ==========================================
// ==========================================
// 3. SQLx Encode (Vec<T> -> Binary "ltree")
// ==========================================
impl<'q, T: ToString> Encode<'q, Postgres> for LTree<T> {
    fn encode_by_ref(
        &self,
        buf: &mut PgArgumentBuffer,
    ) -> Result<sqlx::encode::IsNull, sqlx::error::BoxDynError> {
        let joined = self.to_string(); // e.g., "root.cash"

        // PostgreSQL ltree binary format requires a version byte (1) first!
        buf.push(1);

        // Then we push the actual utf8 string bytes
        buf.extend_from_slice(joined.as_bytes());

        // Print the string and the raw bytes (version byte 1 + string bytes)
        println!(
            "Encoded LTree value: '{}' -> binary payload: [1, {:?}]",
            joined,
            joined.as_bytes()
        );

        Ok(sqlx::encode::IsNull::No)
    }

    fn produces(&self) -> Option<PgTypeInfo> {
        Some(PgTypeInfo::with_name("ltree"))
    }

    fn size_hint(&self) -> usize {
        // 1 byte for version + length of the string
        self.to_string().len() + 1
    }
}

// ==========================================
// 4. SQLx Decode (Binary "ltree" -> Vec<T>)
// ==========================================
impl<'r, T: FromStr> Decode<'r, Postgres> for LTree<T>
where
    T::Err: std::error::Error + Send + Sync + 'static,
{
    fn decode(value: PgValueRef<'r>) -> Result<Self, sqlx::error::BoxDynError> {
        let bytes = value.as_bytes()?;
        let format = value.format();

        if bytes.is_empty() {
            return Ok(LTree { tree: Vec::new() });
        }

        // SQLx can sometimes send data in Text format, but usually uses Binary for custom types.
        // We handle both safely just in case.
        let s = match format {
            PgValueFormat::Binary => {
                // Check and strip the version byte
                if bytes[0] != 1 {
                    return Err(format!("Unsupported ltree version number: {}", bytes[0]).into());
                }
                std::str::from_utf8(&bytes[1..])?
            }
            PgValueFormat::Text => {
                // If text, there is no version byte
                std::str::from_utf8(bytes)?
            }
        };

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
impl<T: ToString + Clone + Send + Sync + 'static> IsPublic for LTree<T> {
    fn is_public() -> super::pg_type::PubType {
        PubType::Inb
    }
}
// ==========================================
// 5. PgType Implementation
// ==========================================
impl<T: ToString + Clone + Send + Sync + 'static> crate::pgtype::pg_type::PgType for LTree<T> {
    fn sql_ddl() -> &'static str {
        "CREATE EXTENSION IF NOT EXISTS ltree;"
    }
}
