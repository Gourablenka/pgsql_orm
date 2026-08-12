use crate::{ ColumnTrait, PgTable, SetExpr};

#[derive(Debug, Clone, Default)]
pub enum SetVal<T> {
    #[default]
    UnSet,
    Set(T),
    Null,
}
impl<T> SetVal<T> {
    pub fn into_set_expr<C: ColumnTrait<RustType = T>>(self, col: C) -> Option<SetExpr<C::Table>> {
        match self {
            SetVal::UnSet => None,
            SetVal::Null => Some(col.null_val()),
            SetVal::Set(v) => Some(col.value(v)),
        }
    }
}


pub trait IntoSetVal<T> {
    fn into_set_expr<C>(self, col: C) -> SetExpr<C::Table>
    where
        C: ColumnTrait<RustType = T>;
}

// 1. Implementation for raw non-option values
impl<T> IntoSetVal<T> for T {
    fn into_set_expr<C>(self, col: C) -> SetExpr<C::Table>
    where
        C: ColumnTrait<RustType = T>,
    {
        col.value(self)
    }
}

// 2. Implementation for Option<T>
impl<T> IntoSetVal<T> for Option<T> {
    fn into_set_expr<C>(self, col: C) -> SetExpr<C::Table>
    where
        C: ColumnTrait<RustType = T>,
    {
        match self {
            Some(v) => col.value(v),
            None => col.null_val(),
        }
    }
}
