use crate::{CURRENT_PGDB_STATE, Migration};
use crate::{Delete, Insert, QueryBuildError, Select, SetExpr, Update};
use sqlx::Postgres;

use crate::create_migration::create_table::partition_kind::BuildTabPart;
//////////////////////
/// Column
/// /////////////////
///
/// SqlType will be the column rust type
pub trait Column: Send + Sync + 'static {
    type Table: PgTable;
    type RustType: Clone
        + sqlx::Encode<'static, Postgres>
        + sqlx::Type<Postgres>
        + Send
        + Sync
        + 'static;
    const NAME: &'static str;
}

pub trait CreateTableTrait {
    type Table: PgTable;
    type Partition: crate::create_migration::create_table::partition_kind::BuildTabPart;
    /////////////////////////////////////
    /// //returns partitioned type struct
    //use full path like pg_orm::create_migration::create_table::partition_kind::{Kind name like "Hash<T: Column>"}  options are: List<T: Column>,Range<T: Column>,Hash<T: Column>
    fn build_partitioned() -> Self::Partition {
        Self::Partition::new()
    }
    fn main_ddl() -> &'static str;
    fn partition_ddl() -> &'static str;
    fn fk_list() -> &'static [(&'static str, &'static str, &'static str)];
}

pub trait PgTable: Sync + Send + Sized {
    type Create: CreateTableTrait<Table = Self>;
    type Insert: PgRowUpdate<Table = Self>;
    type Update: PgRowUpdate<Table = Self>;

    fn table_name() -> &'static str;

    fn prefixed_table_name() -> String {
        // Streamlined the thread-local state extraction
        let mig = CURRENT_PGDB_STATE
            .try_with(|state| state.migration.clone())
            .expect("CURRENT_PGDB_STATE is not set");

        format!("{}_{}", mig.get_prefix(), Self::table_name())
    }

    fn prefixed_table_name_w_mig(mig: &Migration) -> String {
        format!("{}_{}", mig.get_prefix(), Self::table_name())
    }

    fn _all_cols() -> rustc_hash::FxHashMap<&'static str, String>; // (col_name, Cast)

    // CHANGED: Return type is now Result<String, ...> because _all_cols returns Strings
    fn cast_for(col: &'static str) -> Result<String, QueryBuildError> {
        Self::_all_cols()
            .get(col)
            .cloned() // Use .cloned() instead of .copied() for Strings
            .ok_or_else(|| QueryBuildError::UnknownColumn(col.to_string(), Self::table_name()))
    }

    fn fk_list() -> &'static [(&'static str, &'static str, &'static str)] {
        Self::Create::fk_list()
    }

    fn find() -> Select<Self> {
        Select::<Self>::new()
    }

    fn insert(data: Self::Insert) -> Insert<Self> {
        Insert::new().set_bulk(data.get_filled_cols())
    }
    fn insert_many(data: Vec<Self::Insert>) -> Insert<Self> {
        let mut insert = Insert::new();
        let mut rows = data.into_iter();

        if let Some(first) = rows.next() {
            insert = insert.set_bulk(first.get_filled_cols());
        }
        for row in rows {
            insert = insert.new_row().set_bulk(row.get_filled_cols());
        }
        insert
    }

    fn update(data: Self::Update) -> Update<Self> {
        Update::new().set_bulk(data.get_filled_cols())
    }

    fn delete() -> Delete<Self> {
        Delete::new()
    }
}
//query example :: INSERT INTO 2355536POD.sales_orders (customer_name, current_status) VALUES ('Jane Doe'::TEXT, 'shipped'::public.order_status);
/*use sqlx::{Type, Encode, Decode, Postgres};
use crate::CURRENT_PGDB_STATE;

pub trait PgType: Sync + Send + Type<Postgres> + for<'r> Decode<'r, Postgres> + for<'q> Encode<'q, Postgres> {
    fn type_name() -> &'static str;

    fn is_public()->bool{
        true
    }

    fn get_schema_type_name() -> String {
        let schema;
        if !Self::is_public(){
           schema = CURRENT_PGDB_STATE.try_with(|state| {
            state.clone().migration.get_schema()
        })
        // FIX: Use `unwrap_or` for a direct value,
        // OR use `unwrap_or_else(|_| "public".to_string())`
        .unwrap();
        }else {
           schema = "public".to_string();
        }
        format!("{}.{}", schema, Self::type_name())
    }

    fn sql_ddl() -> &'static str;
}

macro created on these and columns config variation parameters should be minimum these
    pg_type: String,
    pk: bool,
    ai: bool,
    ai_opts: Vec<(String, String)>,
    unique: bool,
    not_null: bool,
    fk: Option<(String, String)>,
    default: Option<String>,
    checks: Vec<String>,
    index: bool,
    idx_group: Option<String>,
    idx_type: Option<String>,
    idx_order: Option<String>,
    idx_where: Option<String>,
    mutable: bool,

these code will be created by PgTable macros and also impliment Insert and update macros accourding to the struct
avoid immutable cols field adding in the  update struct

->Main Struct
#[derive(Debug, Clone, PgTable, FromRow, Deserialize)]
#[pgtn = "gl_accounts", partition:Colname]
pub struct User {
#[pgsql(type = "BIGINT", ai, pk, ai_start = 100000, immutable)]
    pub id:i64;
    pub name: String,          // required
    pub age: Option<i32>,      // optional
    pub address: Option<String>, // optional
    pub phone: String,         // required
    pub email: String,         // required
    pub department: String,    // required
    #[pgsql(type = "VARCHAR(20)", fk = "role.code")]
    pub role: String,          // required
    pub nickname: Option<String>, // optional
    #[pgsql(type = "VARCHAR(30)", immutable,unique,index)]
    pub username:String //required. immutable
    pub status:UserStatus// it will fetch pgsql type from UserStatus
}
macro generated code
struct User impl with PgTable
pub mod user{
pub mod column{
    pub struct id;
    pub struct name;         // required
    pub struct age;,      // optional
    pub struct address; // optional
    pub struct phone;         // required
    pub struct email;         // required
    pub struct department;    // required
    pub struct role;        // required
    pub struct nickname; // optional
    pub struct username;
    pub struct status;
    impl for all these struct with trait crate::querybuilder::Column and crate::querybuilder::ColumnTrait{ColumnTrait is a bland impl trait}

    from crate::querybuilder
    pub trait Column: Send + Sync + 'static {
    type Table: PgTable;
    type SqlType: sqlx::Encode<'static, Postgres> + sqlx::Type<Postgres> + Send + Sync + 'static;
    const NAME: &'static str;
    }
}

pub struct Insert {
    pub name: String,          // required
    pub age: Option<i32>,      // optional
    pub address: Option<String>, // optional
    pub phone: String,         // required
    pub email: String,         // required
    pub department: String,    // required
    pub role: String,          // required
    pub nickname: Option<String>, // optional
    pub username:String //required. immutable
    pub status:UserStatus,
}

//username and will be omited
pub struct Update {
    pub name: pgorm::setval::SetVal<String>,             // required column, optional in update
    pub age: pgorm::setval::SetVal<i32>,         // optional column with double wrap
    pub address: pgorm::setval::SetVal<String>,  // optional column with double wrap
    pub phone: pgorm::setval::SetVal<String>,            // required column
    pub email: pgorm::setval::SetVal<String>,            // required column
    pub department: pgorm::setval::SetVal<String>,       // required column
    pub role: pgorm::setval::SetVal<String>,             // required column
    pub nickname: pgorm::setval::SetVal<String>>, // optional column with double wrap
}
impl PgRowUpdate for Insert and Update




}






SOME TABLE MAY NOT HAVE ID , INSTADE THEY HAVE THE CODE VACHAR 50 HOW TO UPDATE THEM find out



pub struct SetExpr<T: PgTable> {
    column: &'static str,
    bind: BindFn,
    _table: PhantomData<T>,
}
type BindFn = Box<dyn FnOnce(&mut PgArguments) -> Result<usize, QueryBuildError> + Send>;


*/
pub trait PgRowUpdate {
    type Table: PgTable;

    //incase for SetVal.into_set.expr(v:Column) and in case of option SetExpr::form(option)
    fn get_filled_cols(&self) -> Vec<SetExpr<Self::Table>>;
}
