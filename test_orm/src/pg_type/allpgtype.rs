use pg_orm::PgType;
#[PgType]

#[pgtype(name = "status", public = true)]
pub enum Status {
    Active,
    #[default]
    Dead,
}

#[PgType]
#[pgtype(name = "hello", public = true)]
pub struct Hello {
    id: i32,
    name: String,
}