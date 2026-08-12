use super::error::QueryBuildError;
use super::exec::{Buildable, ReturningClause};
use super::expr::SetExpr;
use crate::migration::Migration;
use crate::PgTable;
use sqlx::postgres::PgArguments;
use std::fmt::Write as _;

pub struct Insert<T: PgTable> {
    sets: Vec<SetExpr<T>>,
    returning: Option<String>,
}

impl<T: PgTable> Insert<T> {
    pub fn new() -> Self {
        Self { sets: Vec::new(), returning: None }
    }

    pub fn set(mut self, expr: SetExpr<T>) -> Self {
        self.sets.push(expr);
        self
    }

    pub fn set_bulk(mut self, expr: Vec<SetExpr<T>>) -> Self {
        self.sets.extend(expr);
        self
    }

    /// Set specific columns to return (e.g. `.returning(&["id", "created_at"])`).
    /// Not needed just to fetch the row back — `fetch_one`/`fetch_all` inject
    /// `RETURNING *` automatically if you skip this.
    pub fn returning(mut self, cols: &[&str]) -> Self {
        self.returning = Some(cols.join(", "));
        self
    }
}
#[async_trait::async_trait]
impl<T: PgTable> Buildable for Insert<T> {
    fn build_sql(self, migration: &Migration) -> Result<(String, PgArguments), QueryBuildError> {
        let table = format!("{}_{}", migration.get_prefix(), T::table_name());
        let mut args = PgArguments::default();
        let mut cols_sql = String::new();
        let mut vals_sql = String::new();

        for (i, expr) in self.sets.into_iter().enumerate() {
            if i > 0 {
                cols_sql.push_str(", ");
                vals_sql.push_str(", ");
            }
            let (col, cast) = expr.cast(&mut args)?;
            cols_sql.push_str(col);
            write!(vals_sql, "{cast}").ok();
        }

        let mut sql = format!("INSERT INTO {table} ({cols_sql}) VALUES ({vals_sql})");
        if let Some(ret) = self.returning {
            write!(sql, " RETURNING {ret}").ok();
        }
        Ok((sql, args))
    }
}
#[async_trait::async_trait]
impl<T: PgTable> ReturningClause for Insert<T> {
    fn returning_mut(&mut self) -> &mut Option<String> {
        &mut self.returning
    }
}
