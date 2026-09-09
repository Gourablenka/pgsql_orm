use super::error::QueryBuildError;
use super::expr::SimpleExpr;
use crate::{Migration, PgTable};
use sqlx::postgres::PgArguments;

#[derive(Debug, Clone)]
enum Combinator {
    And,
    Or,
}

enum CondNode<T: PgTable> {
    Leaf(SimpleExpr<T>),
    Nested(Condition<T>),
}

pub struct Condition<T: PgTable> {
    combinator: Combinator,
    nodes: Vec<CondNode<T>>,
}

impl<T: PgTable> Condition<T> {
    pub fn all() -> Self {
        Self {
            combinator: Combinator::And,
            nodes: Vec::new(),
        }
    }
    pub fn any() -> Self {
        Self {
            combinator: Combinator::Or,
            nodes: Vec::new(),
        }
    }
    pub fn add(mut self, expr: SimpleExpr<T>) -> Self {
        self.nodes.push(CondNode::Leaf(expr));
        self
    }
    pub fn add_condition(mut self, cond: Condition<T>) -> Self {
        self.nodes.push(CondNode::Nested(cond));
        self
    }
    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    pub(crate) fn build_into(
        self,
        sql: &mut String,
        args: &mut PgArguments,
        migration: &Migration,
    ) -> Result<(), QueryBuildError> {
        if self.nodes.is_empty() {
            return Ok(());
        }
        sql.push('(');
        for (i, node) in self.nodes.into_iter().enumerate() {
            if i > 0 {
                sql.push_str(match self.combinator {
                    Combinator::And => " AND ",
                    Combinator::Or => " OR ",
                });
            }
            match node {
                CondNode::Leaf(expr) => expr.build_into(sql, args, migration)?,
                CondNode::Nested(cond) => cond.build_into(sql, args, migration)?,
            }
        }
        sql.push(')');
        Ok(())
    }

    pub fn build(self, migration: &Migration) -> Result<(String, PgArguments), QueryBuildError> {
        let mut sql = String::new();
        let mut args = PgArguments::default();
        self.build_into(&mut sql, &mut args, migration)?;
        Ok((sql, args))
    }
}

impl<T: PgTable> From<SimpleExpr<T>> for Condition<T> {
    fn from(expr: SimpleExpr<T>) -> Self {
        Condition::all().add(expr)
    }
}
