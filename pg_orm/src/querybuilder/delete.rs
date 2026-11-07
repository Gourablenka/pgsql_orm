use super::condition::Condition;
use super::error::QueryBuildError;
use super::exec::{Buildable, ReturningClause};
use crate::PgTable;
use crate::migration::Migration;
use sqlx::postgres::PgArguments;
use std::fmt::Write as _;

pub struct Delete<T: PgTable> {
    condition: Condition<T>,
    allow_unconditional: bool,
    returning: Option<String>,
}

impl<T: PgTable> Delete<T> {
    pub fn new() -> Self {
        Self {
            condition: Condition::all(),
            allow_unconditional: false,
            returning: None,
        }
    }

    pub fn filter(mut self, expr: impl Into<Condition<T>>) -> Self {
        self.condition = self.condition.add_condition(expr.into());
        self
    }

    pub fn allow_unconditional(mut self) -> Self {
        self.allow_unconditional = true;
        self
    }

    /// Set specific columns to return (e.g. `.returning(&["id"])`).
    /// Not needed just to fetch the row back — `fetch_one`/`fetch_all` inject
    /// `RETURNING *` automatically if you skip this.
    pub fn returning(mut self, cols: &[&str]) -> Self {
        self.returning = Some(cols.join(", "));
        self
    }
}
#[async_trait::async_trait]
impl<T: PgTable> Buildable for Delete<T> {
    fn build_sql(self, migration: &Migration) -> Result<(String, PgArguments), QueryBuildError> {
        let table = format!("{}_{}", migration.get_schema_prefix(), T::table_name());

        if self.condition.is_empty() && !self.allow_unconditional {
            return Err(QueryBuildError::MissingWhereClause(T::table_name()));
        }

        let mut sql = format!("DELETE FROM {table}");
        let mut args = PgArguments::default();

        if !self.condition.is_empty() {
            let mut where_sql = String::new();
            self.condition
                .build_into(&mut where_sql, &mut args, migration)?;
            write!(sql, " WHERE {where_sql}").ok();
        }

        if let Some(ret) = self.returning {
            write!(sql, " RETURNING {ret}").ok();
        }
        Ok((sql, args))
    }
}
#[async_trait::async_trait]
impl<T: PgTable> ReturningClause for Delete<T> {
    fn returning_mut(&mut self) -> &mut Option<String> {
        &mut self.returning
    }
}
