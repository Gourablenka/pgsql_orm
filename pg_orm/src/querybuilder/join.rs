use super::condition::Condition;
use super::error::QueryBuildError;
use crate::{Migration, PgTable};
use sqlx::postgres::PgArguments;
use std::marker::PhantomData;

pub struct JoinOn<L: PgTable, R: PgTable> {
    pub(crate) left_col: &'static str,
    pub(crate) right_col: &'static str,
    pub(crate) _l: PhantomData<L>,
    pub(crate) _r: PhantomData<R>,
}

impl<L: PgTable, R: PgTable> JoinOn<L, R> {
    pub(crate) fn new(left_col: &'static str, right_col: &'static str) -> Self {
        Self {
            left_col,
            right_col,
            _l: PhantomData,
            _r: PhantomData,
        }
    }
}

#[derive(Clone, Copy)]
pub enum JoinType {
    Inner,
    Left,
    Right,
    Full,
}

impl JoinType {
    pub(crate) fn as_sql(self) -> &'static str {
        match self {
            JoinType::Inner => "INNER JOIN",
            JoinType::Left => "LEFT JOIN",
            JoinType::Right => "RIGHT JOIN",
            JoinType::Full => "FULL JOIN",
        }
    }
}

#[derive(Clone)]
pub(crate) struct JoinSpec {
    pub(crate) join_type: JoinType,
    pub(crate) table_name: &'static str, // unprefixed; prefixed at build time
    pub(crate) left_col: &'static str,
    pub(crate) right_col: &'static str,
}

/// Type-erased condition so Select<T> can hold filters on a joined table
/// U without becoming generic over U. Same shape as TypedRow's
/// `Box<dyn ErasedCell>` type erasure.
pub(crate) trait ErasedCondition: Send {
    fn build_into(
        self: Box<Self>,
        sql: &mut String,
        args: &mut PgArguments,
        migration: &Migration,
    ) -> Result<(), QueryBuildError>;
}

impl<U: PgTable> ErasedCondition for Condition<U> {
    fn build_into(
        self: Box<Self>,
        sql: &mut String,
        args: &mut PgArguments,
        migration: &Migration,
    ) -> Result<(), QueryBuildError> {
        Condition::build_into(*self, sql, args, migration)
    }
}
