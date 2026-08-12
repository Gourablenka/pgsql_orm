
use std::{ sync::Arc};

use sqlx::{
    Error, Executor, PgPool
};

use crate::{
    create_migration::init::CreateMigration,
    pgtable::pg_table::{PgTable},
    pgtype::pg_type::PgType,
};
#[derive(Debug, Clone)]
pub struct Migration {
    dbname: String,
    schema: String,
    prefix: String,
}

impl Migration {
    // 1. Better Signature: Taking `&str` is usually better here since
    // `trim()` returns a string slice anyway, meaning we'd have to re-allocate.
    pub fn new(dbname: &str, schema: &str, prefix: &str) -> Self {
        let dbname = dbname.trim();
        let schema = schema.trim();
        let prefix = prefix.trim();

        Self {
            dbname: if dbname.is_empty() {
                "Ondx_db".to_string()
            } else {
                dbname.to_string()
            },
            schema: if schema.is_empty() {
                "public".to_string()
            } else {
                schema.to_string()
            },
            // Fixed typo: "dx_defult" -> "dx_default"
            prefix: if prefix.is_empty() {
                "dx_default".to_string()
            } else {
                prefix.to_string()
            },
        }
    }

    pub fn get_prefix(&self) -> String {
        self.prefix.clone()
    }

    pub fn get_schema(&self) -> String {
        self.schema.clone()
    }
    pub fn get_dbname(&self) -> String {
        self.dbname.clone()
    }

    pub fn get_schema_prefix(&self) -> String {
        // 2. Optimization: You NEVER need to `.clone()` variables inside `format!`.
        // The format macro automatically borrows them by reference.
        format!("{}.{}", self.schema, self.prefix)
    }

    pub fn create(&self) -> CreateMigration {
        CreateMigration::new(self.clone())
    }

    pub fn get_prefixed_table_name<T: PgTable>(&self) -> String {
        let name = T::table_name();
        format!("{}.{}_{}", self.schema, self.prefix, name)
    }

    // 3. Fixed Typo: get_prefied -> get_prefixed
    pub fn get_prefixed_type_name<T: PgType>(&self) -> String {
        let name = T::type_name();
        format!("{}.{}", self.schema, name)
    }
}