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
    // NOTE: pattern is always `String`/text, independent of the column's
    // `RustType`. Using `Self::RustType` here was wrong — it made these
    // methods uncallable on any non-String column, and semantically
    // conflated "the column's stored type" with "the text pattern you
    // match against" (Postgres casts non-text columns to text for LIKE
    // anyway, so the pattern itself is always text).
    fn like(self, pattern: String) -> SimpleExpr<Self::Table> {
        SimpleExpr {
            column: Self::NAME,
            kind: ExprKind::Cmp {
                op: "LIKE",
                bind: Box::new(move |args| {
                    args.add(pattern)?;
                    Ok(args.len())
                }),
            },
            _table: PhantomData,
        }
    }
    fn not_like(self, pattern: String) -> SimpleExpr<Self::Table> {
        SimpleExpr {
            column: Self::NAME,
            kind: ExprKind::Cmp {
                op: "NOT LIKE",
                bind: Box::new(move |args| {
                    args.add(pattern)?;
                    Ok(args.len())
                }),
            },
            _table: PhantomData,
        }
    }
    fn ilike(self, pattern: String) -> SimpleExpr<Self::Table> {
        SimpleExpr {
            column: Self::NAME,
            kind: ExprKind::Cmp {
                op: "ILIKE",
                bind: Box::new(move |args| {
                    args.add(pattern)?;
                    Ok(args.len())
                }),
            },
            _table: PhantomData,
        }
    }
    fn not_ilike(self, pattern: String) -> SimpleExpr<Self::Table> {
        SimpleExpr {
            column: Self::NAME,
            kind: ExprKind::Cmp {
                op: "NOT ILIKE",
                bind: Box::new(move |args| {
                    args.add(pattern)?;
                    Ok(args.len())
                }),
            },
            _table: PhantomData,
        }
    }

    // ==========================================
    // PostgreSQL Regex Matching
    // ==========================================
    // Same reasoning as LIKE/ILIKE above: pattern is always text.
    fn regex(self, pattern: String) -> SimpleExpr<Self::Table> {
        SimpleExpr {
            column: Self::NAME,
            kind: ExprKind::Cmp {
                op: "~",
                bind: Box::new(move |args| {
                    args.add(pattern)?;
                    Ok(args.len())
                }),
            },
            _table: PhantomData,
        }
    }
    fn iregex(self, pattern: String) -> SimpleExpr<Self::Table> {
        SimpleExpr {
            column: Self::NAME,
            kind: ExprKind::Cmp {
                op: "~*",
                bind: Box::new(move |args| {
                    args.add(pattern)?;
                    Ok(args.len())
                }),
            },
            _table: PhantomData,
        }
    }
    fn not_regex(self, pattern: String) -> SimpleExpr<Self::Table> {
        SimpleExpr {
            column: Self::NAME,
            kind: ExprKind::Cmp {
                op: "!~",
                bind: Box::new(move |args| {
                    args.add(pattern)?;
                    Ok(args.len())
                }),
            },
            _table: PhantomData,
        }
    }
    fn not_iregex(self, pattern: String) -> SimpleExpr<Self::Table> {
        SimpleExpr {
            column: Self::NAME,
            kind: ExprKind::Cmp {
                op: "!~*",
                bind: Box::new(move |args| {
                    args.add(pattern)?;
                    Ok(args.len())
                }),
            },
            _table: PhantomData,
        }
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
    fn jsonb_contains(self, value: Self::RustType) -> SimpleExpr<Self::Table> {
        cmp::<Self>("@>", value)
    }

    fn jsonb_is_contained(self, value: Self::RustType) -> SimpleExpr<Self::Table> {
        cmp::<Self>("<@", value)
    }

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
            op: None,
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
