use super::column::ColumnTrait;
use super::error::QueryBuildError;
use crate::{Column, PgTable};
use sqlx::Arguments;
use sqlx::postgres::PgArguments;
use std::fmt::Write as _;
use std::marker::PhantomData;

pub(crate) type BindFn = Box<dyn FnOnce(&mut PgArguments) -> Result<usize, QueryBuildError> + Send>;
pub(crate) enum ExprKind {
    Cmp { op: &'static str, bind: BindFn },
    IsNull,
    IsNotNull,
    In { bind: BindFn },
    NotIn { bind: BindFn },
    Between { bind_low: BindFn, bind_high: BindFn },
    NotBetween { bind_low: BindFn, bind_high: BindFn },
}

pub struct SimpleExpr<T: PgTable> {
    pub(crate) column: &'static str,
    pub(crate) kind: ExprKind,
    pub(crate) _table: PhantomData<T>,
}

use crate::migration::Migration;

impl<T: PgTable> SimpleExpr<T> {
    pub(crate) fn build_into(
        self,
        sql: &mut String,
        args: &mut PgArguments,
        migration: &Migration, // <--- Passes migration to resolve prefix
    ) -> Result<(), QueryBuildError> {
        let cast = T::cast_for(self.column)?;

        // Generate the fully qualified column name (e.g. "prefix_table.column")
        let full_col = format!(
            "{}_{}.{}",
            migration.get_prefix(),
            T::table_name(),
            self.column
        );

        match self.kind {
            ExprKind::Cmp { op, bind } => {
                let idx = bind(args)?;
                write!(sql, "{} {op} ${idx}::{cast}", full_col).ok();
            }
            ExprKind::IsNull => {
                write!(sql, "{} IS NULL", full_col).ok();
            }
            ExprKind::IsNotNull => {
                write!(sql, "{} IS NOT NULL", full_col).ok();
            }
            ExprKind::In { bind } => {
                let idx = bind(args)?;
                write!(sql, "{} = ANY(${idx}::{cast}[])", full_col).ok();
            }
            ExprKind::NotIn { bind } => {
                let idx = bind(args)?;
                write!(sql, "{} != ALL(${idx}::{cast}[])", full_col).ok();
            }
            ExprKind::Between {
                bind_low,
                bind_high,
            } => {
                let idx1 = bind_low(args)?;
                let idx2 = bind_high(args)?;
                write!(
                    sql,
                    "{} BETWEEN ${idx1}::{cast} AND ${idx2}::{cast}",
                    full_col
                )
                .ok();
            }
            ExprKind::NotBetween {
                bind_low,
                bind_high,
            } => {
                let idx1 = bind_low(args)?;
                let idx2 = bind_high(args)?;
                write!(
                    sql,
                    "{} NOT BETWEEN ${idx1}::{cast} AND ${idx2}::{cast}",
                    full_col
                )
                .ok();
            }
        }
        Ok(())
    }
}

pub struct SetExpr<T: PgTable> {
    pub(crate) column: &'static str,
    pub(crate) bind: Option<BindFn>,
    pub(crate) op: Option<&'static str>, // NEW: supports operators like ||, -, #-
    pub(crate) _table: PhantomData<T>,
}

impl<T: PgTable> SetExpr<T> {
    pub fn cast(self, arg: &mut PgArguments) -> Result<(&str, String), QueryBuildError> {
        let cast = T::cast_for(self.column)?;
        let ph = match self.bind {
            Some(bind_fn) => {
                let idx = bind_fn(arg)?;
                match self.op {
                    // e.g. "dynamic_dimensions || $1::jsonb"
                    Some(op) => format!("{} {} ${}::{cast}", self.column, op, idx),
                    // e.g. "$1::jsonb" (standard assignment)
                    None => format!("${}::{cast}", idx),
                }
            }
            None => "NULL".to_string(),
        };
        Ok((self.column, ph))
    }
}

impl<C> From<(Option<C::RustType>, C)> for SetExpr<C::Table>
where
    C: ColumnTrait,
{
    fn from((val, col): (Option<C::RustType>, C)) -> SetExpr<C::Table> {
        match val {
            Some(v) => col.value(v),
            None => col.null_val(),
        }
    }
}

pub(crate) fn cmp<C: Column>(op: &'static str, value: C::RustType) -> SimpleExpr<C::Table> {
    SimpleExpr {
        column: C::NAME,
        kind: ExprKind::Cmp {
            op,
            bind: Box::new(move |args| {
                args.add(value)?;
                Ok(args.len())
            }),
        },
        _table: PhantomData,
    }
}
