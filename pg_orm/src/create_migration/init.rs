use crate::{
    CreateTableTrait,
    create_migration::{create_table::CreateTable, create_type::CreateType},
    create_schema,
    migration::Migration,
    pgtable::pg_table::PgTable,
    pgtype::pg_type::PgType,
};
use std::collections::HashMap;

pub struct CreateMigration {
    pub migration: Migration,
    type_list: Vec<CreateType>,
    table_list: Vec<CreateTable>,
    // THE REGISTRY: Maps base table name -> fully prefixed table name
    table_registry: HashMap<String, String>,
}

impl CreateMigration {
    pub fn new(migration: Migration) -> Self {
        Self {
            migration,
            table_list: Vec::new(),
            type_list: Vec::new(),
            table_registry: HashMap::new(),
        }
    }

    pub fn add_type<T: PgType>(&mut self) {
        let _type = CreateType::new(T::type_name().as_str(), T::is_public(), T::sql_ddl());
        self.type_list.push(_type);
    }

    pub fn add_table<D: PgTable>(&mut self) {
        let base_name = D::table_name().to_string();
        let prefix = self.migration.get_schema_prefix();
        let mod_prefix = "";
        let prefixed_name;
        if mod_prefix.is_empty() {
            prefixed_name = format!("{}_{}", prefix, base_name);
        } else {
            prefixed_name = format!("{}_{}_{}", prefix, mod_prefix, base_name);
        }

        // 1. Calculate the final prefixed name for this table

        // 2. Register it so other tables can find it during FK resolution
        self.table_registry.insert(base_name.clone(), prefixed_name);

        let cols: HashMap<String, String> = D::_all_cols()
            .into_iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();

        let tab = CreateTable::new(
            base_name,
            cols,
            D::Create::main_ddl().into(),
            D::Create::fk_list()
                .iter()
                .map(|(a, b, c)| (a.to_string(), b.to_string(), c.to_string()))
                .collect(),
            self.migration.clone(),
        );

        self.table_list.push(tab);
    }

    fn create_all_types(&self) -> String {
        let ty_sqls: Vec<String> = self
            .type_list
            .iter()
            .map(|t| t.create_type(&self.migration))
            .collect();

        ty_sqls.join("\n")
    }

    fn create_all_tables(&mut self) -> (String, String) {
        // ALGORITHM STEP 2: Resolve FKs before execution
        let current_prefix = self.migration.get_schema_prefix();

        for tab in &mut self.table_list {
            let fks_to_resolve = tab.get_raw_fks();

            for (_, target_base_tab, _) in fks_to_resolve {
                if target_base_tab == "self" {
                    continue;
                }

                // Lookup in registry. If not found, fallback to assuming it shares the current prefix.
                let resolved_target_name =
                    if let Some(registered_name) = self.table_registry.get(&target_base_tab) {
                        registered_name.clone()
                    } else {
                        format!("{}_{}", current_prefix, target_base_tab)
                    };

                // Inject the resolved name into the table's state
                tab.set_fk_resolved_name(target_base_tab.clone(), resolved_target_name);
            }
        }

        // ALGORITHM STEP 3: Execute (Extract DDLs)
        let (tabsqls, fksqls): (Vec<_>, Vec<_>) =
            self.table_list.iter().map(|t| t.execute()).unzip();

        let tabsql = tabsqls.join("\n\n");
        let fksql = fksqls.join("\n\n");
        (tabsql, fksql)
    }

    pub fn prepare(&mut self) -> String {
        let mut sqls = Vec::new();
        sqls.push("CREATE EXTENSION IF NOT EXISTS ltree;".to_string());
        sqls.push(create_schema(
            &self.migration.get_dbname().as_str(),
            self.migration.get_schema().as_str(),
        ));
        sqls.push(self.create_all_types());

        // Note: create_all_tables requires &mut self now because it resolves FKs internally
        let (tabs, fks) = self.create_all_tables();

        sqls.push(tabs);
        sqls.push(fks);

        sqls.join("\n\n")
    }
}
