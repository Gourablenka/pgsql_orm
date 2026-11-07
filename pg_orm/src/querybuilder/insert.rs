use super::error::QueryBuildError;
use super::exec::{Buildable, ReturningClause};
use super::expr::SetExpr;
use crate::PgTable;
use crate::migration::Migration;
use sqlx::postgres::PgArguments;
use std::fmt::Write as _;

pub struct Insert<T: PgTable> {
    rows: Vec<Vec<SetExpr<T>>>, // completed rows
    current: Vec<SetExpr<T>>,   // row being built
    returning: Option<String>,
}

impl<T: PgTable> Insert<T> {
    pub fn new() -> Self {
        Self {
            rows: Vec::new(),
            current: Vec::new(),
            returning: None,
        }
    }

    /// Set a column on the row currently being built.
    pub fn set(mut self, expr: SetExpr<T>) -> Self {
        self.current.push(expr);
        self
    }

    pub fn set_bulk(mut self, expr: Vec<SetExpr<T>>) -> Self {
        self.current.extend(expr);
        self
    }

    /// Close the current row and start a new one. Only needed for multi-row
    /// inserts — chain `.set()` calls per row, `.new_row()` between rows.
    /// Every row must set the same columns, in the same order.
    pub fn new_row(mut self) -> Self {
        self.rows.push(std::mem::take(&mut self.current));
        self
    }

    /// Add an already-built row directly (alternative to `.set()` + `.new_row()`).
    pub fn row(mut self, expr: Vec<SetExpr<T>>) -> Self {
        self.rows.push(expr);
        self
    }

    pub fn rows(mut self, rows: Vec<Vec<SetExpr<T>>>) -> Self {
        self.rows.extend(rows);
        self
    }

    pub fn returning(mut self, cols: &[&str]) -> Self {
        self.returning = Some(cols.join(", "));
        self
    }
}

#[async_trait::async_trait]
impl<T: PgTable> Buildable for Insert<T> {
    fn build_sql(
        mut self,
        migration: &Migration,
    ) -> Result<(String, PgArguments), QueryBuildError> {
        if !self.current.is_empty() || self.rows.is_empty() {
            self.rows.push(std::mem::take(&mut self.current));
        }

        let table = format!("{}_{}", migration.get_schema_prefix(), T::table_name());
        let mut args = PgArguments::default();
        let mut rows = self.rows.into_iter();

        let first = rows.next().ok_or(QueryBuildError::EmptyInsert)?;
        let expected = first.len();

        let mut cols_sql = String::new();
        let mut values_sql = String::new();

        for (i, expr) in first.into_iter().enumerate() {
            if i > 0 {
                cols_sql.push_str(", ");
                values_sql.push_str(", ");
            }
            // FIXED: Passed migration here!
            let (col, cast) = expr.cast(&mut args)?;
            cols_sql.push_str(col);
            write!(values_sql, "{cast}").ok();
        }
        values_sql = format!("({values_sql})");

        for (row_idx, row) in rows.enumerate() {
            if row.len() != expected {
                return Err(QueryBuildError::ColumnMismatch(
                    row_idx + 1,
                    row.len(),
                    expected,
                ));
            }
            values_sql.push_str(", (");
            for (i, expr) in row.into_iter().enumerate() {
                if i > 0 {
                    values_sql.push_str(", ");
                }
                // FIXED: Passed migration here!
                let (_, cast) = expr.cast(&mut args)?;
                write!(values_sql, "{cast}").ok();
            }
            values_sql.push(')');
        }

        let mut sql = format!("INSERT INTO {table} ({cols_sql}) VALUES {values_sql}");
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
