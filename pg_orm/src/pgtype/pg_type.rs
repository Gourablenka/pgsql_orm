use std::fmt::Display;

use crate::CURRENT_PGDB_STATE;
use sqlx::Postgres;

pub trait PgType:
    Clone
    + PgTypeCast
    + IsPublic
    + sqlx::Encode<'static, Postgres>
    + sqlx::Type<Postgres>
    + Send
    + Sync
    + 'static
    + Display
{
    fn sql_ddl() -> &'static str;
}
pub enum PubType {
    Inb,
    Pub,
    Pri,
}
pub trait IsPublic {
    fn is_public() -> PubType {
        PubType::Inb
    }
}
pub trait PgTypeCast: sqlx::Type<Postgres> + IsPublic {
    fn type_name() -> String {
        <Self as sqlx::Type<Postgres>>::type_info().to_string()
    }

    fn get_schema_type_name() -> String {
        match Self::is_public() {
            PubType::Inb => return Self::type_name().to_string(),

            PubType::Pub => {
                format!("public.{}", Self::type_name())
            }

            PubType::Pri => {
                let schema = CURRENT_PGDB_STATE
                    .try_with(|state| state.clone().migration.get_schema())
                    .unwrap();

                format!("{}.{}", schema, Self::type_name())
            }
        }
    }
}

impl<T> PgTypeCast for T where T: sqlx::Type<Postgres> + IsPublic {}
impl<T> IsPublic for sqlx::types::Json<T> {
    fn is_public() -> PubType {
        PubType::Inb
    }
}
