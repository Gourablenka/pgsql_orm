use super::expr::{cmp, ExprKind, SetExpr, SimpleExpr};
use super::join::JoinOn;
use crate::Column;
use sqlx::{Arguments, Postgres};
use std::marker::PhantomData;

pub trait ColumnTrait: Column + Copy {
    // ==========================================
    // Standard Comparisons
    // ==========================================
    fn eq(self, value: Self::RustType) -> SimpleExpr<Self::Table> {
        cmp::<Self>("=", value)
    }
    fn ne(self, value: Self::RustType) -> SimpleExpr<Self::Table> {
        cmp::<Self>("<>", value)
    }
    fn gt(self, value: Self::RustType) -> SimpleExpr<Self::Table> {
        cmp::<Self>(">", value)
    }
    fn gte(self, value: Self::RustType) -> SimpleExpr<Self::Table> {
        cmp::<Self>(">=", value)
    }
    fn lt(self, value: Self::RustType) -> SimpleExpr<Self::Table> {
        cmp::<Self>("<", value)
    }
    fn lte(self, value: Self::RustType) -> SimpleExpr<Self::Table> {
        cmp::<Self>("<=", value)
    }

    // ==========================================
    // Pattern Matching
    // ==========================================
    fn like(self, pattern: Self::RustType) -> SimpleExpr<Self::Table> {
        cmp::<Self>("LIKE", pattern)
    }
    fn not_like(self, pattern: Self::RustType) -> SimpleExpr<Self::Table> {
        cmp::<Self>("NOT LIKE", pattern)
    }
    fn ilike(self, pattern: Self::RustType) -> SimpleExpr<Self::Table> {
        cmp::<Self>("ILIKE", pattern)
    }
    fn not_ilike(self, pattern: Self::RustType) -> SimpleExpr<Self::Table> {
        cmp::<Self>("NOT ILIKE", pattern)
    }

    // ==========================================
    // PostgreSQL Regex Matching
    // ==========================================
    fn regex(self, pattern: Self::RustType) -> SimpleExpr<Self::Table> {
        cmp::<Self>("~", pattern)
    }
    fn iregex(self, pattern: Self::RustType) -> SimpleExpr<Self::Table> {
        cmp::<Self>("~*", pattern)
    }
    fn not_regex(self, pattern: Self::RustType) -> SimpleExpr<Self::Table> {
        cmp::<Self>("!~", pattern)
    }
    fn not_iregex(self, pattern: Self::RustType) -> SimpleExpr<Self::Table> {
        cmp::<Self>("!~*", pattern)
    }

    // ==========================================
    // Array / Set Inclusion
    // ==========================================
    fn is_in(self, values: Vec<Self::RustType>) -> SimpleExpr<Self::Table>
    where
        Vec<Self::RustType>: sqlx::Encode<'static, Postgres> + sqlx::Type<Postgres>,
    {
        SimpleExpr {
            column: Self::NAME,
            kind: ExprKind::In {
                bind: Box::new(move |args| {
                    args.add(values)?;
                    Ok(args.len())
                }),
            },
            _table: PhantomData,
        }
    }

    fn not_in(self, values: Vec<Self::RustType>) -> SimpleExpr<Self::Table>
    where
        Vec<Self::RustType>: sqlx::Encode<'static, Postgres> + sqlx::Type<Postgres>,
    {
        SimpleExpr {
            column: Self::NAME,
            kind: ExprKind::NotIn {
                bind: Box::new(move |args| {
                    args.add(values)?;
                    Ok(args.len())
                }),
            },
            _table: PhantomData,
        }
    }

    // ==========================================
    // Between / Ranges
    // ==========================================
    fn between(self, low: Self::RustType, high: Self::RustType) -> SimpleExpr<Self::Table> {
        SimpleExpr {
            column: Self::NAME,
            kind: ExprKind::Between {
                bind_low: Box::new(move |args| {
                    args.add(low)?;
                    Ok(args.len())
                }),
                bind_high: Box::new(move |args| {
                    args.add(high)?;
                    Ok(args.len())
                }),
            },
            _table: PhantomData,
        }
    }

    fn not_between(self, low: Self::RustType, high: Self::RustType) -> SimpleExpr<Self::Table> {
        SimpleExpr {
            column: Self::NAME,
            kind: ExprKind::NotBetween {
                bind_low: Box::new(move |args| {
                    args.add(low)?;
                    Ok(args.len())
                }),
                bind_high: Box::new(move |args| {
                    args.add(high)?;
                    Ok(args.len())
                }),
            },
            _table: PhantomData,
        }
    }

    // ==========================================
    // Null Checks
    // ==========================================
    fn is_null(self) -> SimpleExpr<Self::Table> {
        SimpleExpr { column: Self::NAME, kind: ExprKind::IsNull, _table: PhantomData }
    }

    fn is_not_null(self) -> SimpleExpr<Self::Table> {
        SimpleExpr { column: Self::NAME, kind: ExprKind::IsNotNull, _table: PhantomData }
    }

    // ==========================================
    // Joins & Assignments
    // ==========================================
    /// Compares this column to another column — used for JOIN ON clauses.
    fn eq_col<Other: Column>(self, _other: Other) -> JoinOn<Self::Table, Other::Table> {
        JoinOn::new(Self::NAME, Other::NAME)
    }

    /// Assigns a value to this column for INSERT/UPDATE. For a nullable
    /// column (RustType = Option<Inner>), `.value(None)` sets NULL and
    /// `.value(Some(v))` sets a value — simply not calling `.value()`/
    /// `.set()` for a column at all leaves it untouched.
    fn value(self, v: Self::RustType) -> SetExpr<Self::Table> {
        SetExpr {
            column: Self::NAME,
            bind: Some(Box::new(move |args| {
                args.add(v)?;
                Ok(args.len())
            })),
            _table: PhantomData,
        }
    }

    fn null_val(self) -> SetExpr<Self::Table> {
        SetExpr { column: Self::NAME, bind: None, _table: PhantomData }
    }
}

impl<C: Column + Copy> ColumnTrait for C {}
