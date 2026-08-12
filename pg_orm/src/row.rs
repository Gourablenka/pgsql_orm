
pub trait PgFromRow{
    fn col_list()->Vec<& 'static str>;
}

impl<T> PgFromRow for T {
    fn col_list() -> Vec<&'static str> {
        Vec::new() // default: no columns
    }
}