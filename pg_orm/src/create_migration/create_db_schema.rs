pub fn create_db(dbname:&str)-> String {
    format!("CREATE DATABASE {};", dbname)
}
pub fn drop_db(dbname:&str)-> String {
    format!("DROP DATABASE {};", dbname)
}
pub fn create_schema(dbname:&str, schema_name:&str)-> String {
    format!("CREATE SCHEMA {}.{};", dbname, schema_name)
}
pub fn drop_schema(dbname:&str, schema_name:&str)-> String {
    format!("DROP SCHEMA {}.{};", dbname, schema_name)
}
