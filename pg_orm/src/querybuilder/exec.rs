use super::columns::FromRRow;
use super::error::QueryBuildError;
use crate::migration::Migration;
use sqlx::postgres::{PgArguments, PgRow};
use sqlx::{Executor, FromRow, Postgres};

/// Anything that lowers to a single parameterized SQL statement + bound args.
/// Select/Insert/Update/Delete each implement this once, in their own file.
pub trait Buildable: Sized {
    fn build_sql(self, migration: &Migration) -> Result<(String, PgArguments), QueryBuildError>;
}

/// Statements that carry an optional `RETURNING` clause — INSERT/UPDATE/DELETE.
/// Select doesn't implement this: a plain SELECT has nothing to inject.
pub trait ReturningClause: Sized {
    fn returning_mut(&mut self) -> &mut Option<String>;

    /// Sets `RETURNING {default}` iff `.returning(...)` wasn't already called.
    fn ensure_returning(mut self, default: &str) -> Self {
        if self.returning_mut().is_none() {
            *self.returning_mut() = Some(default.to_string());
        }
        self
    }
}

/// Row-affecting execution, no result set. Blanket over every `Buildable` —
/// Select/Insert/Update/Delete all get `.exec()` for free.
///
/// #[allow(async_fn_in_trait)]
#[async_trait::async_trait]
pub trait Execute: Buildable {
    async fn exec<'a, E>(self, executor: E, migration: &Migration) -> Result<u64, QueryBuildError>
    where
        E: Executor<'a, Database = Postgres>,
    {
        let (sql, args) = self.build_sql(migration)?;
        Ok(sqlx::query_with(sqlx::AssertSqlSafe(sql.as_str()), args)
            .execute(executor)
            .await?
            .rows_affected())
    }
}
impl<T: Buildable> Execute for T {}

/// Fetch a result set from a statement that already produces rows on its own.
/// Implemented directly for `Select` only (see select.rs) — kept off the
/// `Buildable` blanket so it can't collide with `FetchReturning` below.
///
///
#[allow(async_fn_in_trait)]
#[async_trait::async_trait]
pub trait Fetch: Buildable {
    async fn fetch_all<'a, E, O>(
        self,
        executor: E,
        migration: &Migration,
    ) -> Result<Vec<O>, QueryBuildError>
    where
        E: Executor<'a, Database = Postgres>,
        O: for<'r> FromRow<'r, PgRow> + Send + Unpin,
    {
        let (sql, args) = self.build_sql(migration)?;
        println!("\n fetch sql=>>{}", sql.clone());
        Ok(sqlx::query_as_with(sqlx::AssertSqlSafe(sql.as_str()), args)
            .fetch_all(executor)
            .await?)
    }

    async fn fetch_one<'a, E, O>(
        self,
        executor: E,
        migration: &Migration,
    ) -> Result<O, QueryBuildError>
    where
        E: Executor<'a, Database = Postgres>,
        O: for<'r> FromRow<'r, PgRow> + Send + Unpin,
    {
        let (sql, args) = self.build_sql(migration)?;
        println!("\n fetch sql=>>{}", sql.clone());
        Ok(sqlx::query_as_with(sqlx::AssertSqlSafe(sql.as_str()), args)
            .fetch_one(executor)
            .await?)
    }

    async fn fetch_optional<'a, E, O>(
        self,
        executor: E,
        migration: &Migration,
    ) -> Result<Option<O>, QueryBuildError>
    where
        E: Executor<'a, Database = Postgres>,
        O: for<'r> FromRow<'r, PgRow> + Send + Unpin,
    {
        let (sql, args) = self.build_sql(migration)?;
        println!("\n fetch sql=>>{}", sql.clone());
        Ok(sqlx::query_as_with(sqlx::AssertSqlSafe(sql.as_str()), args)
            .fetch_optional(executor)
            .await?)
    }
}

/// Fetch on INSERT/UPDATE/DELETE: a mapped row only ever comes back because
/// of a `RETURNING` clause, so this injects `RETURNING {O::returning_sql()}`
/// right before the SQL is built, whenever `.returning(...)` wasn't already
/// called explicitly. Blanket over every `Buildable + ReturningClause`, i.e.
/// Insert/Update/Delete.
///
#[allow(async_fn_in_trait)]
#[async_trait::async_trait]
pub trait FetchReturning: Buildable + ReturningClause {
    async fn fetch_all<'a, E, O>(
        self,
        executor: E,
        migration: &Migration,
    ) -> Result<Vec<O>, QueryBuildError>
    where
        E: Executor<'a, Database = Postgres>,
        O: for<'r> FromRow<'r, PgRow> + Send + Unpin + FromRRow,
    {
        let (sql, args) = self
            .ensure_returning(&O::returning_sql())
            .build_sql(migration)?;
        println!("\n fetch sql=>>{}", sql.clone());
        Ok(sqlx::query_as_with(sqlx::AssertSqlSafe(sql.as_str()), args)
            .fetch_all(executor)
            .await?)
    }

    async fn fetch_one<'a, E, O>(
        self,
        executor: E,
        migration: &Migration,
    ) -> Result<O, QueryBuildError>
    where
        E: Executor<'a, Database = Postgres>,
        O: for<'r> FromRow<'r, PgRow> + Send + Unpin + FromRRow,
    {
        let (sql, args) = self
            .ensure_returning(&O::returning_sql())
            .build_sql(migration)?;
        println!("\n fetch sql=>>{}", sql.clone());
        Ok(sqlx::query_as_with(sqlx::AssertSqlSafe(sql.as_str()), args)
            .fetch_one(executor)
            .await?)
    }

    async fn fetch_optional<'a, E, O>(
        self,
        executor: E,
        migration: &Migration,
    ) -> Result<Option<O>, QueryBuildError>
    where
        E: Executor<'a, Database = Postgres>,
        O: for<'r> FromRow<'r, PgRow> + Send + Unpin + FromRRow,
    {
        let (sql, args) = self
            .ensure_returning(&O::returning_sql())
            .build_sql(migration)?;
        println!("\n fetch sql=>>{}", sql.clone());
        Ok(sqlx::query_as_with(sqlx::AssertSqlSafe(sql.as_str()), args)
            .fetch_optional(executor)
            .await?)
    }
}
impl<T: Buildable + ReturningClause> FetchReturning for T {}
