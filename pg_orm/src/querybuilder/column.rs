use super::expr::{ExprKind, SetExpr, SimpleExpr, cmp};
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
        SimpleExpr {
            column: Self::NAME,
            kind: ExprKind::IsNull,
            _table: PhantomData,
        }
    }

    fn is_not_null(self) -> SimpleExpr<Self::Table> {
        SimpleExpr {
            column: Self::NAME,
            kind: ExprKind::IsNotNull,
            _table: PhantomData,
        }
    }

    // ==========================================
    // JSONB Filtering (Where Clauses)
    // ==========================================
    /// Does the left JSON value contain the right JSON path/value?
    fn jsonb_contains(self, value: Self::RustType) -> SimpleExpr<Self::Table> {
        cmp::<Self>("@>", value)
    }

    /// Is the left JSON value contained within the right JSON value?
    fn jsonb_is_contained(self, value: Self::RustType) -> SimpleExpr<Self::Table> {
        cmp::<Self>("<@", value)
    }

    /// Does the JSON string exist as a top-level key?
    fn jsonb_has_key(self, key: String) -> SimpleExpr<Self::Table> {
        SimpleExpr {
            column: Self::NAME,
            kind: ExprKind::Cmp {
                op: "?",
                bind: Box::new(move |args| {
                    args.add(key)?;
                    Ok(args.len())
                }),
            },
            _table: PhantomData,
        }
    }

    /// Do ANY of these strings exist as top-level keys?
    fn jsonb_has_any_keys(self, keys: Vec<String>) -> SimpleExpr<Self::Table> {
        SimpleExpr {
            column: Self::NAME,
            kind: ExprKind::Cmp {
                op: "?|",
                bind: Box::new(move |args| {
                    args.add(keys)?;
                    Ok(args.len())
                }),
            },
            _table: PhantomData,
        }
    }

    /// Do ALL of these strings exist as top-level keys?
    fn jsonb_has_all_keys(self, keys: Vec<String>) -> SimpleExpr<Self::Table> {
        SimpleExpr {
            column: Self::NAME,
            kind: ExprKind::Cmp {
                op: "?&",
                bind: Box::new(move |args| {
                    args.add(keys)?;
                    Ok(args.len())
                }),
            },
            _table: PhantomData,
        }
    }

    // ==========================================
    // JSONB Mutations (Update Clauses)
    // ==========================================
    /// Adds or updates a JSONB object into the existing column.
    /// Generates: `column = column || $1`
    fn jsonb_concat(self, value: Self::RustType) -> SetExpr<Self::Table> {
        SetExpr {
            column: Self::NAME,
            bind: Some(Box::new(move |args| {
                args.add(value)?;
                Ok(args.len())
            })),
            op: Some("||"),
            _table: PhantomData,
        }
    }

    /// Deletes a key from the JSONB object.
    /// Generates: `column = column - $1`
    fn jsonb_delete_key(self, key: String) -> SetExpr<Self::Table> {
        SetExpr {
            column: Self::NAME,
            bind: Some(Box::new(move |args| {
                args.add(key)?;
                Ok(args.len())
            })),
            op: Some("-"),
            _table: PhantomData,
        }
    }

    /// Deletes a path (nested keys/array indices) from the JSONB object.
    /// Generates: `column = column #- $1`
    fn jsonb_delete_path(self, path: Vec<String>) -> SetExpr<Self::Table> {
        SetExpr {
            column: Self::NAME,
            bind: Some(Box::new(move |args| {
                args.add(path)?;
                Ok(args.len())
            })),
            op: Some("#-"),
            _table: PhantomData,
        }
    }

    // ==========================================
    // LTREE Filtering (Where Clauses)
    // ==========================================
    /// Is the column an ancestor of the provided path? (e.g. 'Top.Science' is ancestor of 'Top.Science.Astronomy')
    fn ltree_ancestor_of(self, path: String) -> SimpleExpr<Self::Table> {
        SimpleExpr {
            column: Self::NAME,
            kind: ExprKind::Cmp {
                op: "@>",
                bind: Box::new(move |args| {
                    args.add(path)?;
                    Ok(args.len())
                }),
            },
            _table: PhantomData,
        }
    }

    /// Is the column a descendant of the provided path?
    fn ltree_descendant_of(self, path: String) -> SimpleExpr<Self::Table> {
        SimpleExpr {
            column: Self::NAME,
            kind: ExprKind::Cmp {
                op: "<@",
                bind: Box::new(move |args| {
                    args.add(path)?;
                    Ok(args.len())
                }),
            },
            _table: PhantomData,
        }
    }

    /// Does the column match an lquery? (e.g. 'Top.*.Astronomy')
    fn ltree_matches(self, lquery: String) -> SimpleExpr<Self::Table> {
        SimpleExpr {
            column: Self::NAME,
            kind: ExprKind::Cmp {
                op: "~",
                bind: Box::new(move |args| {
                    args.add(lquery)?;
                    Ok(args.len())
                }),
            },
            _table: PhantomData,
        }
    }

    // ==========================================
    // Joins & Assignments
    // ==========================================
    fn eq_col<Other: Column>(self, _other: Other) -> JoinOn<Self::Table, Other::Table> {
        JoinOn::new(Self::NAME, Other::NAME)
    }

    fn value(self, v: Self::RustType) -> SetExpr<Self::Table> {
        SetExpr {
            column: Self::NAME,
            bind: Some(Box::new(move |args| {
                args.add(v)?;
                Ok(args.len())
            })),
            op: None, // Standard assignment
            _table: PhantomData,
        }
    }

    fn null_val(self) -> SetExpr<Self::Table> {
        SetExpr {
            column: Self::NAME,
            bind: None,
            op: None,
            _table: PhantomData,
        }
    }
}

impl<C: Column + Copy> ColumnTrait for C {}
