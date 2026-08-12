use pg_orm::PgTable;


#[PgTable]
#[pgtn = "system_users"]
#[partition = "Hash(id)"]
pub struct User {
    // Implicitly mapped to BIGINT via the macro's `get_default_sql_type`
    #[pgsql(ai, pk,immutable)]
    pub id: i64,

    // Explicit override: ignores `get_default_sql_type("String")` and forces VARCHAR(50)
    #[pgsql(type = "VARCHAR(50)",index,fk = "system_u.username")]
    pub username: String,

    // Custom enum fallback -> injects `UserRole::get_schema_type_name()`
    pub role: i64,

    // Custom struct fallback inside an Option -> injects `UserProfile::get_schema_type_name()` 
    // The macro strips `Option` and automatically flags it as nullable (NOT NULL is omitted)
    pub profile_data: Option<bool>,

    // Implicitly mapped to TIMESTAMP WITH TIME ZONE
    pub created_at: i8,
}

#[PgTable]
#[pgtn = "system_u"]
pub struct Userl {
    // Implicitly mapped to BIGINT via the macro's `get_default_sql_type`
    #[pgsql(ai, pk, ai_start = 100000, immutable)]
    pub iddf: i64,

    // Explicit override: ignores `get_default_sql_type("String")` and forces VARCHAR(50)
    #[pgsql(type = "VARCHAR(50)", unique, index)]
    pub username: String,
    // Custom enum fallback -> injects `UserRole::get_schema_type_name()`
    pub roldfe: Status,

    // Custom struct fallback inside an Option -> injects `UserProfile::get_schema_type_name()` 
    // The macro strips `Option` and automatically flags it as nullable (NOT NULL is omitted)
    pub profiledf_data: Option<rust_decimal::Decimal>,

    // Implicitly mapped to TIMESTAMP WITH TIME ZONE

    pub created_dfat: i8,
}