use std::fmt::Display;

use sqlx::{Postgres};
use crate::CURRENT_PGDB_STATE; 

pub trait PgType: Clone+sqlx::Encode<'static, Postgres>
        + sqlx::Type<Postgres>
        + Send
        + Sync
        + 'static+ Display{
    fn type_name() -> &'static str;
    
    fn is_public()->bool{
        true
    }
    
    fn get_schema_type_name() -> String {
        let schema;
        if !Self::is_public(){
           schema = CURRENT_PGDB_STATE.try_with(|state| {
            state.clone().migration.get_schema()
        })
        // FIX: Use `unwrap_or` for a direct value, 
        // OR use `unwrap_or_else(|_| "public".to_string())`
        .unwrap();
        }else {
           schema = "public".to_string();
        }
        format!("{}.{}", schema, Self::type_name())
    }
    
    fn sql_ddl() -> &'static str;
}  