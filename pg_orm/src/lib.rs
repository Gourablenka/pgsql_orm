mod pgtype;
mod pgtable;  
pub mod create_migration; 
mod migration; 
mod row;
mod querybuilder;
mod conn_pool;
pub mod setval;

use std::sync::Arc;
pub use migration::Migration;
pub use pgtable::pg_table::*;
pub use pgtype::pg_type::PgType;
pub use sqlx::PgPool;

pub use pg_orm_derive::{PgTable,PgType,FromRRow};
pub use querybuilder::*;
pub use create_migration::create_db_schema::*;
#[derive(Debug,Clone)]
pub struct DbState{
    pub migration:Migration,
    pub pool:Arc<PgPool>,
}
pub use conn_pool::{GLOBAL_PGBD_MANAGER,PgConnectionManager,ConnCred};

tokio::task_local! {
    pub static CURRENT_PGDB_STATE:Arc<DbState>;
}


