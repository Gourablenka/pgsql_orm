use super::condition::Condition;
use super::error::QueryBuildError;
use super::exec::{Buildable, Fetch};
use super::join::{ErasedCondition, JoinOn, JoinSpec, JoinType};
use crate::migration::Migration;
use crate::PgTable;
use sqlx::postgres::{PgArguments, PgRow};
use sqlx::{Executor, FromRow, Postgres};
use std::fmt::Write as _;
use std::marker::PhantomData;

pub struct Select<T: PgTable> {
    condition: Condition<T>,
    extra_conditions: Vec<Box<dyn ErasedCondition>>,
    joins: Vec<JoinSpec>,
    _table: PhantomData<T>,
}

impl<T: PgTable> Select<T> {
    pub fn new() -> Self {
        Self {
            condition: Condition::all(),
            extra_conditions: Vec::new(),
            joins: Vec::new(),
            _table: PhantomData,
        }
    }

    /// Filters on T's own columns. Multiple calls AND together.
    pub fn filter(mut self, expr: impl Into<Condition<T>>) -> Self {
        self.condition = self.condition.add_condition(expr.into());
        self
    }

    /// Filters on a joined table U's columns. ANDs with everything else.
    pub fn filter_joined<U: PgTable + 'static>(mut self, expr: impl Into<Condition<U>>) -> Self {
        self.extra_conditions.push(Box::new(expr.into()));
        self
    }

    pub fn join<U: PgTable>(mut self, join_type: JoinType, on: JoinOn<T, U>) -> Self {
        self.joins.push(JoinSpec {
            join_type,
            table_name: U::table_name(),
            left_col: on.left_col,
            right_col: on.right_col,
        });
        self
    }
    pub fn inner_join<U: PgTable>(self, on: JoinOn<T, U>) -> Self {
        self.join(JoinType::Inner, on)
    }
    pub fn left_join<U: PgTable>(self, on: JoinOn<T, U>) -> Self {
        self.join(JoinType::Left, on)
    }

    /// Joins U using the FK relationship in `T::fk_list()` — no ON clause
    /// to write by hand.
    pub fn join_related<U: PgTable>(
        mut self,
        join_type: JoinType,
    ) -> Result<Self, QueryBuildError> {
        let target = U::table_name();
        let (self_col, _, fk_col) = T::fk_list()
            .iter()
            .find(|(_, fk_table, _)| *fk_table == target)
            .ok_or(QueryBuildError::NoForeignKey(T::table_name(), target))?;

        self.joins.push(JoinSpec {
            join_type,
            table_name: target,
            left_col: self_col,
            right_col: fk_col,
        });
        Ok(self)
    }
    pub fn inner_join_related<U: PgTable>(self) -> Result<Self, QueryBuildError> {
        self.join_related::<U>(JoinType::Inner)
    }
    pub fn left_join_related<U: PgTable>(self) -> Result<Self, QueryBuildError> {
        self.join_related::<U>(JoinType::Left)
    }

    fn build_where(self) -> Result<Option<(String, PgArguments)>, QueryBuildError> {
        let mut fragments = Vec::new();
        let mut args = PgArguments::default();

        if !self.condition.is_empty() {
            let mut s = String::new();
            self.condition.build_into(&mut s, &mut args)?;
            fragments.push(s);
        }
        for cond in self.extra_conditions {
            let mut s = String::new();
            cond.build_into(&mut s, &mut args)?;
            fragments.push(s);
        }

        Ok(if fragments.is_empty() {
            None
        } else {
            Some((fragments.join(" AND "), args))
        })
    }

    /// Convenience wrapper over `Fetch::fetch_all` fixed to `T` — the common case.
    pub async fn all<'a, E: Executor<'a, Database = Postgres>>(
        self,
        executor: E,
        migration: &Migration,
    ) -> Result<Vec<T>, QueryBuildError>
    where
        T: for<'r> FromRow<'r, PgRow> + Send + Unpin,
    {
        Fetch::fetch_all(self, executor, migration).await
    }

    /// Convenience wrapper for "fetch one row", fixed to `T`.
    pub async fn one<'a, E: Executor<'a, Database = Postgres>>(
        self,
        executor: E,
        migration: &Migration,
    ) -> Result<Option<T>, QueryBuildError>
    where
        T: for<'r> FromRow<'r, PgRow> + Send + Unpin,
    {
        Fetch::fetch_optional(self, executor, migration).await
    }
}
#[async_trait::async_trait]
impl<T: PgTable> Buildable for Select<T> {
    /// `SELECT {table}.*` only — never `*` — so a same-named column on a
    /// joined table can't silently collide with T's FromRow mapping.
    fn build_sql(self, migration: &Migration) -> Result<(String, PgArguments), QueryBuildError> {
        let table = format!("{}_{}", migration.get_prefix(), T::table_name());
        let mut sql = format!("SELECT {table}.* FROM {table}");

        for j in &self.joins {
            let right_table = format!("{}_{}", migration.get_prefix(), j.table_name);
            write!(
                sql,
                " {} {right_table} ON {table}.{} = {right_table}.{}",
                j.join_type.as_sql(),
                j.left_col,
                j.right_col
            )
            .ok();
        }

        let args = match self.build_where()? {
            None => PgArguments::default(),
            Some((where_sql, args)) => {
                write!(sql, " WHERE {where_sql}").ok();
                args
            }
        };
        Ok((sql, args))
    }
}
#[async_trait::async_trait]
impl<T: PgTable> Fetch for Select<T> {}
