use crate::{migration::Migration, pgtype::pg_type::PubType};

#[derive(Debug, Clone)]
pub struct CreateType {
    name: String,
    is_pub_schema: bool,
    sql: String,
}
impl CreateType {
    pub fn new(name: &str, pub_type: PubType, sql: &str) -> Self {
        Self {
            name: name.to_string(),
            is_pub_schema: match pub_type {
                PubType::Pub | PubType::Inb => true,
                PubType::Pri => false,
            },
            sql: sql.to_string(),
        }
    }
    pub fn create_type(&self, mig: &Migration) -> String {
        let type_name;
        if self.is_pub_schema {
            type_name = format!("{}.{}", "public", self.name)
        } else {
            type_name = format!("{}.{}", mig.get_schema(), self.name);
        }

        let ddl = self.sql.clone();
        ddl.replace("#typename", type_name.as_str())
    }
}
