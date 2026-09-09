mod conn_pool;
pub mod create_migration;
mod migration;
mod pgtable;
pub mod pgtype;
mod querybuilder;
mod row;
pub use pgtable::pg_table::*;
pub use pgtype::pg_type::PgType;
pub mod setval;
pub use create_migration::create_db_schema::*;
pub use migration::{DbChecks, Migration};
pub use pg_orm_derive::{FromRRow, PgTable, PgType};
pub use querybuilder::*;
use sqlx::AssertSqlSafe;
use sqlx::pool::PoolConnection;
use sqlx::{Error, PgPool, Postgres};
use std::sync::Arc;

#[derive(Debug, Clone)]
pub struct DbState {
    pub migration: Migration,
    pub pool: Arc<PgPool>,
}

impl DbState {
    pub async fn get_connection(&self) -> Result<PoolConnection<Postgres>, Error> {
        let schema = self.get_migration().get_schema();
        // Acquire a connection from the pool
        let mut conn = self.pool.acquire().await?;

        // ✅ Use `&mut conn` directly — this satisfies Executor
        let sql = format!("SET search_path TO \"{schema}\", public");
        sqlx::query(AssertSqlSafe(sql.as_str()))
            .execute(&mut *conn)
            .await?;

        Ok(conn)
    }
    pub fn get_migration(&self) -> Migration {
        self.migration.clone()
    }
}
/// Helper to get the current DbState from task-local storage
pub fn get_current_db_state() -> Arc<DbState> {
    CURRENT_PGDB_STATE.try_with(|db| db.clone()).expect(
        "FATAL: DbState not found in current async task. \
         You must wrap your execution context using `CURRENT_PGDB_STATE.scope(state, async { ... })`."
    )
}

pub use conn_pool::{ConnCred, GLOBAL_PGBD_MANAGER, PgConnectionManager};

tokio::task_local! {
    pub static CURRENT_PGDB_STATE:Arc<DbState>;
}
