#[derive(Debug, thiserror::Error)]
pub enum QueryBuildError {
    #[error("unknown column `{0}` on table `{1}` (check _all_cols())")]
    UnknownColumn(String, &'static str),
    #[error("no FK relationship from `{0}` to `{1}` in fk_list()")]
    NoForeignKey(&'static str, &'static str),
    #[error(
        "refusing to delete all rows in `{0}` with no filter — call .allow_unconditional() if that's intended"
    )]
    MissingWhereClause(&'static str),
    #[error("failed to bind parameter: {0}")]
    Bind(#[from] sqlx::error::BoxDynError),
    #[error("database error: {0}")]
    Db(#[from] sqlx::Error),
    #[error("Update query set not found ")]
    UpdateSet,
    #[error("insert has no rows to build")]
    EmptyInsert,
    #[error("row {0} has {1} column(s), expected {2} (all rows must set the same columns)")]
    ColumnMismatch(usize, usize, usize),
}
