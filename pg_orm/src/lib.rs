mod conn_pool;
pub mod create_migration;
mod migration;
mod pgtable;
mod pgtype;
mod querybuilder;
mod row;
pub mod setval;

pub use create_migration::create_db_schema::*;
pub use migration::Migration;
pub use pg_orm_derive::{FromRRow, PgTable, PgType};
pub use pgtable::pg_table::*;
pub use pgtype::ltree;
pub use pgtype::pg_type::PgType;
pub use querybuilder::*;
pub use sqlx::PgPool;
use std::sync::Arc;
#[derive(Debug, Clone)]
pub struct DbState {
    pub migration: Migration,
    pub pool: Arc<PgPool>,
}
pub use conn_pool::{ConnCred, GLOBAL_PGBD_MANAGER, PgConnectionManager};

tokio::task_local! {
    pub static CURRENT_PGDB_STATE:Arc<DbState>;
}
