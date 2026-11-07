use super::condition::Condition;
use super::error::QueryBuildError;
use super::exec::{Buildable, ReturningClause};
use super::expr::SetExpr;
use crate::PgTable;
use crate::migration::Migration;
use sqlx::postgres::PgArguments;
use std::fmt::Write as _;

pub struct Update<T: PgTable> {
    sets: Vec<SetExpr<T>>,
    condition: Condition<T>,
    returning: Option<String>,
}

impl<T: PgTable> Update<T> {
    pub fn new() -> Self {
        Self {
            sets: Vec::new(),
            condition: Condition::all(),
            returning: None,
        }
    }

    pub fn set(mut self, expr: SetExpr<T>) -> Self {
        self.sets.push(expr);
        self
    }

    pub fn set_bulk(mut self, expr: Vec<SetExpr<T>>) -> Self {
        self.sets.extend(expr);
        self
    }

    pub fn filter(mut self, expr: impl Into<Condition<T>>) -> Self {
        self.condition = self.condition.add_condition(expr.into());
        self
    }

    /// Set specific columns to return (e.g. `.returning(&["id", "name"])`).
    /// Not needed just to fetch the row back — `fetch_one`/`fetch_all` inject
    /// `RETURNING *` automatically if you skip this.
    pub fn returning(mut self, cols: &[&str]) -> Self {
        self.returning = Some(cols.join(", "));
        self
    }
}
#[async_trait::async_trait]
impl<T: PgTable> Buildable for Update<T> {
    fn build_sql(self, migration: &Migration) -> Result<(String, PgArguments), QueryBuildError> {
        if self.sets.is_empty() {
            return Err(QueryBuildError::UpdateSet);
        }

        let table = format!("{}_{}", migration.get_schema_prefix(), T::table_name());
        let mut args = PgArguments::default();
        let mut sql = format!("UPDATE {table} SET ");

        for (i, expr) in self.sets.into_iter().enumerate() {
            if i > 0 {
                sql.push_str(", ");
            }
            let (col, cast) = expr.cast(&mut args)?;
            write!(sql, "{} = {cast}", col).ok();
        }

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
impl<T: PgTable> ReturningClause for Update<T> {
    fn returning_mut(&mut self) -> &mut Option<String> {
        &mut self.returning
    }
}
