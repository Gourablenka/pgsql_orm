/// Declares which columns a row-mapped type actually needs, so `FetchReturning`
/// can build a precise `RETURNING col_a, col_b` instead of always defaulting
/// to `RETURNING *`.
pub trait FromRRow {
    /// Column names to project. An empty slice means "all columns" (`*`).
    fn columns() -> &'static [&'static str];

    fn returning_sql() -> String {
        match Self::columns() {
            [] => "*".to_string(),
            cols => cols.join(", "),
        }
    }
}
pub use pg_orm_derive::FromRRow;

