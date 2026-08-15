//mod pg_mod;
//mod pg_type;

//pub mod pg_table;
/*
use pg_orm::Buildable;
use pg_orm::ColumnTrait;
use pg_orm::Condition;
use pg_orm::CreateTableTrait;
use pg_orm::FromRRow;
use pg_orm::PgTable;
use pg_table::userl::Userl;
use pg_table::user::User;
use pg_orm::create_migration::create_table::partition_kind::BuildTabPart;
use crate::pg_table::user;
use crate::pg_table::user::InsertUser;
use crate::pg_type::status::Status;
fn main(){
    println!("Db SQL:::{}\n",<Userl as PgTable>::Create::main_ddl());

    let mut mig = pg_orm::Migration::new(&"".to_string(), &"".to_string()).create();
    mig.add_table::<<Userl as PgTable>::Create>();
    mig.add_table::<<User as PgTable>::Create>();
    mig.add_type::<Status>();

    let exe = mig.prepare();
    println!("\n\n\n\nDb All SQL:::-----------------------------------------------------------------------------------------------\n:::-----------------------------------------------------------------------------------------------\n{}\n\n\n\n",exe);
    let partsql=pg_table::user::CreateUser::build_partitioned().hash(4,3 ).get_sql(&mig.migration);
    let lt = User::find().filter(Condition::all().add(user::column::id.eq(33)).add(user::column::role.eq(36))).build_sql(&mig.migration);
    match lt {
        Ok((select,_)) =>println!("{}", select),
        Err(err)=>println!("Not Found::{}", err)
    }
    let lt = User::insert(InsertUser{username:"ahhhhe".to_string(),role:35,profile_data:Some(true),created_at:3}).returning(&vec!["id"]).build_sql(&mig.migration);
    match lt {
        Ok((pdate,_)) =>println!("{}", pdate),
        Err(err)=>println!("Not Found::{}", err)
    }
     println!("\n\n\n\n Returning cols: {}", Userl::returning_sql());
}
*/
fn main() {}
