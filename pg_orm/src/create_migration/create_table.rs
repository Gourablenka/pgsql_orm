use crate::migration::Migration;
use std::collections::HashMap;

#[derive(Debug, Clone)]
pub struct CreateTable {
    name: String,
    cols: HashMap<String, String>,
    sql: String,
    fks: Vec<(String, String, String)>,
    migration: Migration,
    // Maps base_table_name -> fully_prefixed_table_name
    resolved_fk_targets: HashMap<String, String>,
}

impl CreateTable {
    pub fn new(
        name: String,
        cols: HashMap<String, String>,
        sql: String,
        fks: Vec<(String, String, String)>,
        migration: Migration,
    ) -> Self {
        Self {
            name,
            cols,
            sql,
            fks,
            migration,
            resolved_fk_targets: HashMap::new(),
        }
    }

    // Expose raw FKs to the orchestrator for resolution
    pub fn get_raw_fks(&self) -> Vec<(String, String, String)> {
        self.fks.clone()
    }

    // The orchestrator calls this with the final, fully-resolved prefixed table name
    pub fn set_fk_resolved_name(&mut self, base_t_name: String, fully_prefixed_name: String) {
        self.resolved_fk_targets
            .insert(base_t_name, fully_prefixed_name);
    }

    fn gen_prefixed_fk_sql(&self) -> String {
        if self.fks.is_empty() {
            return String::new();
        }

        let mut sql_list = Vec::new();
        let my_prefixed_name = format!("{}_{}", self.migration.get_schema_prefix(), self.name);

        for (self_col, fk_base_tab, fk_col) in &self.fks {
            let target_tab = if fk_base_tab == "self" {
                my_prefixed_name.clone()
            } else {
                // Should always hit the Some() branch if orchestration ran,
                // but fallback to a standard prefix just in case.
                self.resolved_fk_targets
                    .get(fk_base_tab)
                    .cloned()
                    .unwrap_or_else(|| {
                        format!("{}_{}", self.migration.get_schema_prefix(), fk_base_tab)
                    })
            };
            let con_id = target_tab.replace(".", "_");

            let sql = format!(
                "ADD CONSTRAINT {con_id}_{self_col}_{fk_col}_fk FOREIGN KEY ({self_col}) REFERENCES {target_tab}({fk_col})"
            );

            sql_list.push(sql);
        }

        format!(
            "ALTER TABLE {} \n    {};",
            my_prefixed_name,
            sql_list.join(",\n    ")
        )
    }

    pub fn execute(&self) -> (String, String) {
        let mut sql = self
            .sql
            .replace("#tableprefix", self.migration.get_schema_prefix().as_str());

        for (col, cast) in &self.cols {
            sql = sql.replace(format!("#col_ty_{}", col).as_str(), cast.as_str());
        }

        let fk_sql = self.gen_prefixed_fk_sql();
        (sql, fk_sql)
    }
}

pub mod partition_kind {
    use crate::{Column, Migration, PgTable};
    use std::{fmt::Debug, marker::PhantomData};

    #[derive(Debug, Clone)]
    pub struct Range<T: Column> {
        sql: String,
        _x: PhantomData<T>,
    }
    impl<T: Column> Range<T> {
        pub fn default(mut self) -> Self {
            self.sql = "CREATE TABLE #tabname_default PARTITION OF #tabname DEFAULT;".to_string();
            self
        }
        pub fn range(mut self, from: &T::RustType, to: &T::RustType) -> Self
        where
            T::RustType: std::fmt::Display,
        {
            self.sql = format!(
                "CREATE TABLE #tabname_p{from}_{to} PARTITION OF #tabbame \
             FOR VALUES FROM ({from}) TO ({to});"
            );
            self
        }
    }
    impl<T: Column + std::fmt::Debug> BuildTabPart for Range<T> {
        fn new() -> Self {
            Self {
                sql: String::new(),
                _x: PhantomData,
            }
        }
        fn get_sql(&self, mig: &Migration) -> String {
            let sql = &self.sql;
            let table_name = &T::Table::prefixed_table_name_w_mig(&mig);
            sql.replace("#tabname", table_name)
        }
    }

    #[derive(Debug, Clone)]
    pub struct List<T: Column> {
        sql: String,
        _x: PhantomData<T>,
    }
    impl<T: Column> List<T> {
        pub fn default(mut self) -> Self {
            self.sql = "CREATE TABLE #tabname_default PARTITION OF #tabname DEFAULT;".to_string();
            self
        }
        pub fn list(mut self, list: Vec<T::RustType>) -> Self
        where
            T::RustType: std::fmt::Display,
        {
            let vals = list.iter().map(|v| format!("{}", v)).collect::<Vec<_>>();
            self.sql = format!(
                "CREATE #tabname_list_of_{valname} PARTITION OF #tabbame \
             FOR VALUES IN ({vals});",
                valname = vals.join("-"),
                vals = vals.join(",")
            );
            self
        }
    }
    impl<T: Column + std::fmt::Debug> BuildTabPart for List<T> {
        fn new() -> Self {
            Self {
                sql: String::new(),
                _x: PhantomData,
            }
        }
        fn get_sql(&self, mig: &Migration) -> String {
            let sql = &self.sql;
            let table_name = T::Table::prefixed_table_name_w_mig(&mig);
            sql.replace("#tabname", &table_name)
        }
    }

    #[derive(Debug, Clone)]
    pub struct Hash<T: Column> {
        sql: String,
        _x: PhantomData<T>,
    }
    impl<T: Column> Hash<T> {
        pub fn default(mut self) -> Self {
            self.sql = "CREATE TABLE #tabname_default PARTITION OF #tabname DEFAULT;".to_string();
            self
        }
        pub fn hash(mut self, modulus: i32, remainder: i32) -> Self {
            self.sql = format!(
                "CREATE TABLE #tabname_hash_{remainder} PARTITION OF #tabname \
             FOR VALUES WITH (MODULUS {modulus}, REMAINDER {remainder});",
                modulus = modulus,
                remainder = remainder
            );
            self
        }
    }
    impl<T: Column + std::fmt::Debug> BuildTabPart for Hash<T> {
        fn new() -> Self {
            Self {
                sql: String::new(),
                _x: PhantomData,
            }
        }
        fn get_sql(&self, mig: &Migration) -> String {
            let sql = &self.sql;
            let table_name = T::Table::prefixed_table_name_w_mig(&mig);
            sql.replace("#tabname", &table_name)
        }
    }
    #[derive(Debug, Clone)]
    pub struct Default<T: Column> {
        sql: String,
        _x: PhantomData<T>,
    }
    impl<T: Column> Default<T> {
        pub fn default(mut self) -> Self {
            self.sql = "CREATE TABLE #tabname_default PARTITION OF #tabname DEFAULT;".to_string();
            self
        }
    }
    impl<T: Column + std::fmt::Debug> BuildTabPart for Default<T> {
        fn new() -> Self {
            Self {
                sql: String::new(),
                _x: PhantomData,
            }
        }
        fn get_sql(&self, mig: &Migration) -> String {
            let sql = &self.sql;
            let table_name = T::Table::prefixed_table_name_w_mig(&mig);
            sql.replace("#tabname", &table_name)
        }
    }
    #[derive(Debug, Clone)]
    pub struct NoColPart;
    impl BuildTabPart for NoColPart {
        fn new() -> Self {
            NoColPart
        }
        fn get_sql(&self, _mig: &Migration) -> String {
            String::new()
        }
        fn is_partitioned() -> bool {
            false
        }
    }

    pub trait BuildTabPart: Debug {
        fn new() -> Self;
        fn is_partitioned() -> bool {
            true
        }
        fn get_sql(&self, mig: &Migration) -> String;
    }
}
