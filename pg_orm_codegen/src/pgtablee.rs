use proc_macro2::TokenStream;
use quote::quote;
use std::env;
use std::fs;
use std::path::Path;
use syn::{Data, DeriveInput, Fields, Type};

// =====================================================================
// ==================== PgTable Implementation =========================
// =====================================================================

#[derive(Default, Debug)]
struct ParsedTable {
    x_name: String,
    name: String,
    partition_kind: Option<String>,
    partition_col: Option<String>,
    rawsql: Vec<String>, // <--- NEW: Store raw SQL statements
}

#[derive(Debug)]
struct ParsedField {
    ident: syn::Ident,
    ty: Type,
    is_option: bool,
    inner_ty: Option<Type>,
    explicit_sql_type: Option<String>,
    pk: bool,
    ai: bool,
    ai_start: Option<i64>,
    unique: bool,
    not_null: bool,
    fk: Option<String>,
    index: bool,
    index_type: Option<String>,
    index_group: Option<String>,
    check: Option<String>,
    immutable: bool,
}

impl ParsedField {
    fn new(ident: syn::Ident, ty: Type) -> Self {
        Self {
            ident,
            ty,
            is_option: false,
            inner_ty: None,
            explicit_sql_type: None,
            pk: false,
            ai: false,
            ai_start: None,
            unique: false,
            not_null: true,
            fk: None,
            index: false,
            index_type: None,
            index_group: None,
            check: None,
            immutable: false,
        }
    }
}

pub fn generate_pg_table(mut input: DeriveInput) -> TokenStream {
    let struct_name = &input.ident;
    let struct_vis = &input.vis;
    let snake_name = to_snake_case(&struct_name.to_string());

    let mut table_meta = ParsedTable::default();

    // Parse struct attributes
    for attr in &input.attrs {
        if attr.path().is_ident("pgtn") {
            if let syn::Meta::NameValue(nv) = &attr.meta {
                if let syn::Expr::Lit(syn::ExprLit {
                    lit: syn::Lit::Str(s),
                    ..
                }) = &nv.value
                {
                    table_meta.x_name = s.value();
                    table_meta.name = format!("{}_{}", "#tableprefix".to_string(), s.value());
                }
            }
        } else if attr.path().is_ident("partition") {
            if let syn::Meta::NameValue(nv) = &attr.meta {
                if let syn::Expr::Lit(syn::ExprLit {
                    lit: syn::Lit::Str(s),
                    ..
                }) = &nv.value
                {
                    if let Some((kind, col)) = parse_partition_str(&s.value()) {
                        table_meta.partition_kind = Some(kind);
                        table_meta.partition_col = Some(col);
                    }
                }
            }
        } else if attr.path().is_ident("rawsql") {
            // NEW: Capture the rawsql strings
            if let syn::Meta::NameValue(nv) = &attr.meta {
                if let syn::Expr::Lit(syn::ExprLit {
                    lit: syn::Lit::Str(s),
                    ..
                }) = &nv.value
                {
                    table_meta.rawsql.push(s.value());
                }
            }
        }
    }

    if table_meta.name.is_empty() {
        table_meta.name = snake_name.clone();
    }

    let fields = match &input.data {
        Data::Struct(s) => match &s.fields {
            Fields::Named(f) => &f.named,
            _ => panic!("PgTable only supports structs with named fields"),
        },
        _ => panic!("PgTable only supports structs"),
    };

    let mut parsed_fields = Vec::new();

    for field in fields {
        let ident = field.ident.clone().unwrap();

        // Auto-qualify the type before generating traits
        //let qualified_ty = qualify_type(&field.ty);
        let qualified_ty = &field.ty;
        let mut pf = ParsedField::new(ident, qualified_ty.clone());

        if let Type::Path(tp) = &qualified_ty {
            if let Some(segment) = tp.path.segments.last() {
                if segment.ident == "Option" {
                    pf.is_option = true;
                    pf.not_null = false;
                    if let syn::PathArguments::AngleBracketed(args) = &segment.arguments {
                        if let Some(syn::GenericArgument::Type(inner)) = args.args.first() {
                            pf.inner_ty = Some(inner.clone());
                        }
                    }
                }
            }
        }

        for attr in &field.attrs {
            if attr.path().is_ident("pgsql") {
                let _ = attr.parse_nested_meta(|meta| {
                    if meta.path.is_ident("type") {
                        let val: syn::LitStr = meta.value()?.parse()?;
                        pf.explicit_sql_type = Some(val.value());
                    } else if meta.path.is_ident("pk") {
                        pf.pk = true;
                    } else if meta.path.is_ident("ai") {
                        pf.ai = true;
                    } else if meta.path.is_ident("ai_start") {
                        let val: syn::LitInt = meta.value()?.parse()?;
                        pf.ai_start = Some(val.base10_parse().unwrap());
                    } else if meta.path.is_ident("unique") {
                        pf.unique = true;
                    } else if meta.path.is_ident("index") {
                        pf.index = true;
                    } else if meta.path.is_ident("index_type") {
                        let val: syn::LitStr = meta.value()?.parse()?;
                        pf.index_type = Some(val.value());
                    } else if meta.path.is_ident("immutable") {
                        pf.immutable = true;
                    } else if meta.path.is_ident("fk") {
                        let val: syn::LitStr = meta.value()?.parse()?;
                        pf.fk = Some(val.value());
                    } else if meta.path.is_ident("check") {
                        let val: syn::LitStr = meta.value()?.parse()?;
                        pf.check = Some(val.value());
                    } else if meta.path.is_ident("index_group") {
                        let val: syn::LitStr = meta.value()?.parse()?;
                        pf.index_group = Some(val.value());

                    // ==========================================
                    // MISSING PIECES ADDED HERE
                    // ==========================================
                    } else if meta.path.is_ident("not_null") {
                        // We MUST consume the `= false` value so the parser doesn't abort!
                        let val: syn::LitBool = meta.value()?.parse()?;
                        pf.not_null = val.value;
                    } else if meta.path.is_ident("default") {
                        // It's just a flag, no value to consume.
                        // (You can track this in ParsedField if you want to implement SQL defaults later)
                    } else {
                        // CATCH-ALL: If we don't recognize the attribute, safely consume its value
                        // if it has one (e.g. `unknown = "foo"`) so we don't crash the rest of the line!
                        if meta.input.peek(syn::Token![=]) {
                            let _ignored_val = meta.value()?;
                        }
                    }
                    Ok(())
                });
            }
        }
        parsed_fields.push(pf);
    }

    let table_name_str = &table_meta.x_name;

    // --- STRUCT CLEANING & AUTO-INJECTION ---
    let mut clean_input = input.clone();

    // Strip our custom macro attributes so the compiler doesn't panic
    clean_input.attrs = clean_input
        .attrs
        .into_iter()
        .filter_map(|attr| {
            let path = attr.path();
            // ADDED `|| path.is_ident("rawsql")` HERE:
            if path.is_ident("pgtn") || path.is_ident("partition") || path.is_ident("rawsql") {
                return None;
            }
            Some(attr)
        })
        .collect();

    // 1. Auto-Inject core derives on the model!
    let extra_derives: syn::Attribute = syn::parse_quote! {
        #[derive(Debug, Clone, sqlx::FromRow)]
    };
    clean_input.attrs.push(extra_derives);

    // 2. Strip #[pgsql] and apply qualified types to the struct fields
    if let syn::Data::Struct(ref mut s) = clean_input.data {
        if let syn::Fields::Named(ref mut fields) = s.fields {
            for field in fields.named.iter_mut() {
                field.attrs.retain(|a| !a.path().is_ident("pgsql"));
                //field.ty = qualify_type(&field.ty);
                //
            }
        }
    }

    let clean_struct = quote! { #clean_input };

    // --- GENERATE TRAITS (COMPILER CODE) ---
    let col_structs = parsed_fields.iter().map(|f| {
        let col_ident = &f.ident;
        let col_name_str = f.ident.to_string();
        let ty = f.inner_ty.as_ref().unwrap_or(&f.ty);

        quote! {
            #[allow(non_camel_case_types)]
            #[derive(Clone, Copy, Debug)]
            pub struct #col_ident;

            impl pg_orm::Column for #col_ident {
                type Table = super::#struct_name;
                type RustType = #ty;
                const NAME: &'static str = #col_name_str;
            }
        }
    });

    let module_name = syn::Ident::new("column", proc_macro2::Span::call_site());
    let columns_module = quote! {

        pub mod #module_name {
            use super::*;
            #(#col_structs)*
        }
    };

    let part_col_ty = if let Some(col) = &table_meta.partition_col {
        let col_ident = syn::Ident::new(col, proc_macro2::Span::call_site());
        quote! { column::#col_ident }
    } else {
        quote! { pg_orm::create_migration::create_table::partition_kind::NoColPart }
    };

    let build_part_override = if let (Some(kind), Some(_)) =
        (&table_meta.partition_kind, &table_meta.partition_col)
    {
        let kind_ident = syn::Ident::new(kind, proc_macro2::Span::call_site());
        quote! {
            type Partition = pg_orm::create_migration::create_table::partition_kind::#kind_ident<#part_col_ty>;
        }
    } else {
        quote! {
            type Partition = pg_orm::create_migration::create_table::partition_kind::NoColPart;
        }
    };

    let fk_list = parsed_fields.iter().filter_map(|f| {
        if let Some(fk) = &f.fk {
            let parts: Vec<&str> = fk.split('.').collect();
            if parts.len() == 2 {
                let col = f.ident.to_string();
                let ref_tab = parts[0].to_string();
                let ref_col = parts[1].to_string();
                Some(quote! { (#col, #ref_tab, #ref_col) })
            } else {
                None
            }
        } else {
            None
        }
    });

    let main_ddl_stream = generate_ddl_stream(&table_meta, &parsed_fields);

    let crate_struct = syn::Ident::new(
        &format!("Create{}", struct_name.clone()),
        proc_macro2::Span::call_site(),
    );

    let all_cols_inserts = parsed_fields.iter().map(|f| {
        let col_name_str = f.ident.to_string();
        let type_node = f.inner_ty.as_ref().unwrap_or(&f.ty);
        let type_name_str = quote!(#type_node).to_string().replace(" ", "");

        let sql_cast_expr = if let Some(explicit) = &f.explicit_sql_type {
            quote! { #explicit.to_string() }
        } else if let Some(mapped) = get_default_sql_type(&type_name_str) {
            quote! { #mapped.to_string() }
        } else {
            quote! { <#type_node as sqlx::Type<sqlx::Postgres>>::type_info().to_string() }
        };

        quote! {
            m.insert(#col_name_str, #sql_cast_expr);
        }
    });

    let create_table_impl = quote! {
        pub struct #crate_struct;
        impl pg_orm::CreateTableTrait for #crate_struct {
            type Table = #struct_name;

            #build_part_override

            fn main_ddl() -> &'static str {
                #main_ddl_stream
            }

            fn partition_ddl() -> &'static str { "" }

            fn fk_list() -> &'static [(&'static str, &'static str, &'static str)] {
                &[ #(#fk_list),* ]
            }
        }
    };

    let insert_name = syn::Ident::new(
        &format!("Insert{}", struct_name),
        proc_macro2::Span::call_site(),
    );
    let update_name = syn::Ident::new(
        &format!("Update{}", struct_name),
        proc_macro2::Span::call_site(),
    );

    let pg_table_impl = quote! {
        impl pg_orm::PgTable for #struct_name {
            type Create = #crate_struct;
            type Insert = #insert_name;
            type Update = #update_name;
            fn table_name() -> &'static str { #table_name_str }

            fn _all_cols() -> rustc_hash::FxHashMap<&'static str, String> {
                let mut m = rustc_hash::FxHashMap::default();
                #(#all_cols_inserts)*
                m
            }

            fn fk_list() -> &'static [(&'static str, &'static str, &'static str)] {
                Self::Create::fk_list()
            }
        }
    };

    let insert_fields = parsed_fields.iter().filter(|f| !f.ai).map(|f| {
        let ident = &f.ident;
        let ty = &f.ty;
        quote! { pub #ident: #ty }
    });

    let update_fields = parsed_fields
        .iter()
        .filter(|f| !f.ai && !f.immutable)
        .map(|f| {
            let ident = &f.ident;
            let ty = f.inner_ty.as_ref().unwrap_or(&f.ty);
            quote! { pub #ident: pg_orm::setval::SetVal<#ty> }
        });

    let update_mapping = parsed_fields
        .iter()
        .filter(|f| !f.ai && !f.immutable)
        .map(|f| {
            let ident = &f.ident;
            quote! {
                if let Some(val) = self.#ident.clone().into_set_expr(column::#ident) {
                    cols.push(val);
                }
            }
        });

    let insert_mapping = parsed_fields
        .iter()
        .filter(|f| !f.ai && !f.immutable)
        .map(|f| {
            let ident = &f.ident;
            quote! {
                cols.push(self.#ident.clone().into_set_expr(column::#ident));
            }
        });

    let pg_row_update = quote! {
        #[derive(Default)]
        #struct_vis struct #insert_name {
            #(#insert_fields,)*
        }
        #[derive(Default)]
        #struct_vis struct #update_name {
            #(#update_fields,)*
        }

        impl pg_orm::PgRowUpdate for #update_name {
            type Table = #struct_name;

            fn get_filled_cols(&self) -> Vec<pg_orm::SetExpr<Self::Table>> {
                let mut cols = Vec::new();
                #(#update_mapping)*
                cols
            }
        }
        impl pg_orm::PgRowUpdate for #insert_name {
            type Table = #struct_name;

            fn get_filled_cols(&self) -> Vec<pg_orm::SetExpr<Self::Table>> {
                let mut cols = Vec::new();
                #(#insert_mapping)*
                cols
            }
        }
    };

    let compiler_code = quote! {
        #columns_module
        #create_table_impl
        #pg_table_impl
        #pg_row_update
    };

    // We MUST output the modified clean_struct along with our traits!
    let final_code = quote! {
        #clean_struct
        #compiler_code
    };

    let file_code = quote! {
        use pg_orm::setval::IntoSetVal;
        use pg_orm::CreateTableTrait;
        #final_code
    };

    // --- WRITE READABLE FILE ---
    crate::write_readable_boilerplate(
        crate::FileType::PgTable,
        &format!("{}", snake_name),
        file_code.clone(),
    );

    file_code
}

fn generate_ddl_stream(table: &ParsedTable, fields: &[ParsedField]) -> TokenStream {
    let mut ddl_parts = Vec::new();
    let mut format_args = Vec::new();

    let mut index_groups: std::collections::HashMap<String, (Option<String>, Vec<String>)> =
        std::collections::HashMap::new();
    let mut single_indexes: Vec<(String, Option<String>)> = Vec::new();
    let mut pks = Vec::new();

    for f in fields {
        let col_name_str = f.ident.to_string();
        let mut base = format!("{} ", col_name_str.clone());

        let type_node = f.inner_ty.as_ref().unwrap_or(&f.ty);
        let type_name_str = quote!(#type_node).to_string().replace(" ", "");

        let sql_type_expr = if let Some(explicit) = &f.explicit_sql_type {
            quote! { #explicit }
        } else if let Some(mapped) = get_default_sql_type(&type_name_str) {
            quote! { #mapped }
        } else {
            quote! { <#type_node as sqlx::Type<sqlx::Postgres>>::type_info().to_string() }
        };

        base.push_str("{}");
        format_args.push(sql_type_expr);

        if f.ai {
            if let Some(start) = f.ai_start {
                base.push_str(&format!(
                    " GENERATED BY DEFAULT AS IDENTITY (START WITH {})",
                    start
                ));
            } else {
                base.push_str(" GENERATED BY DEFAULT AS IDENTITY");
            }
        }
        if f.pk {
            pks.push(col_name_str.clone());
        }
        if f.unique && !f.pk {
            base.push_str(" UNIQUE");
        }
        if f.not_null && !f.pk {
            base.push_str(" NOT NULL");
        }

        if let Some(check_expr) = &f.check {
            base.push_str(&format!(" CHECK ({})", check_expr));
        }

        if f.index {
            single_indexes.push((col_name_str.clone(), f.index_type.clone()));
        }
        if let Some(group) = &f.index_group {
            let entry = index_groups
                .entry(group.clone())
                .or_insert_with(|| (None, Vec::new()));

            entry.1.push(col_name_str.clone());

            // If an index type is specified on any column in the group, apply it to the whole group
            if entry.0.is_none() && f.index_type.is_some() {
                entry.0 = f.index_type.clone();
            }
        }

        ddl_parts.push(base);
    }

    if !pks.is_empty() {
        ddl_parts.push(format!("PRIMARY KEY ({})", pks.join(",")));
    }

    let table_name = &table.name;
    let tn = &table.x_name;

    let mut final_ddl_string = format!(
        "CREATE TABLE {} (\n    {}\n)",
        table_name,
        ddl_parts.join(",\n    ")
    );

    // Append PARTITION BY clause if partition data is present
    if let (Some(kind), Some(col)) = (&table.partition_kind, &table.partition_col) {
        let sql_kind = kind.to_uppercase();
        final_ddl_string.push_str(&format!("\nPARTITION BY {} ({})", sql_kind, col));
    }
    final_ddl_string.push_str(";");

    for (col, idx_type) in single_indexes {
        let idx_name = format!("{}_{}_sidx", tn, col);
        let using_clause = if let Some(t) = idx_type {
            format!(" USING {}", t.to_uppercase())
        } else {
            "".to_string()
        };

        final_ddl_string.push_str(&format!(
            "\nCREATE INDEX {} ON {}{} ({});",
            idx_name, table_name, using_clause, col
        ));
    }

    for (group_name, (idx_type, cols)) in index_groups {
        let idx_name = format!("{}_{}_gidx", tn, group_name);
        let joined_cols = cols.join(", ");
        let using_clause = if let Some(t) = idx_type {
            format!(" USING {}", t.to_uppercase())
        } else {
            "".to_string()
        };

        final_ddl_string.push_str(&format!(
            "\nCREATE INDEX {} ON {}{} ({});",
            idx_name, table_name, using_clause, joined_cols
        ));
    }
    let rawsql_appends = table.rawsql.iter().map(|sql| {
        // Replace {table_name} with `#tableprefix_yourtable` so the migration runner handles it
        let processed_sql = sql.replace("{table_name}", table_name);

        // Safety: ensure it ends with a semicolon
        let processed_sql = if !processed_sql.trim().ends_with(';') {
            format!("{};", processed_sql)
        } else {
            processed_sql
        };

        quote! {
            s.push_str("\n");
            s.push_str(#processed_sql);
        }
    });

    quote! {
        static DDL: std::sync::OnceLock<String> = std::sync::OnceLock::new();
        DDL.get_or_init(|| {
            let mut s = format!(#final_ddl_string, #(#format_args),*);
                        #(#rawsql_appends)*
                        s
        }).as_str()
    }
}

// =====================================================================
// ==================== Shared Helpers =================================
// =====================================================================

fn qualify_type(ty: &Type) -> Type {
    let mut new_ty = ty.clone();

    if let Type::Path(ref mut tp) = new_ty {
        // 1. If path has multiple segments (e.g., `chrono::DateTime`),
        // it is ALREADY explicitly qualified by the user. Do not prefix it!
        if tp.path.segments.len() > 1 {
            // We still recurse into generic arguments just in case (e.g. sqlx::types::Json<EntryStatus>)
            if let Some(segment) = tp.path.segments.last_mut() {
                if let syn::PathArguments::AngleBracketed(ref mut args) = segment.arguments {
                    for arg in args.args.iter_mut() {
                        if let syn::GenericArgument::Type(inner_ty) = arg {
                            *inner_ty = qualify_type(inner_ty);
                        }
                    }
                }
            }
            return new_ty;
        }

        // 2. Path has exactly 1 segment
        if let Some(segment) = tp.path.segments.last_mut() {
            let ident_str = segment.ident.to_string();

            // Recurse into generic wrappers like Option<T>, Json<T>, Vec<T>
            if let syn::PathArguments::AngleBracketed(ref mut args) = segment.arguments {
                for arg in args.args.iter_mut() {
                    if let syn::GenericArgument::Type(inner_ty) = arg {
                        *inner_ty = qualify_type(inner_ty);
                    }
                }

                // If it is a known generic wrapper, return after qualifying its internals.
                if matches!(ident_str.as_str(), "Option" | "Json" | "Vec" | "HashMap") {
                    return new_ty;
                }
            }

            // 3. Prevent auto-qualifying standard bare types.
            let is_standard_bare_type = matches!(
                ident_str.as_str(),
                "String"
                    | "str"
                    | "bool"
                    | "Value"
                    | "DateTime"
                    | "NaiveDateTime"
                    | "NaiveDate"
                    | "NaiveTime"
                    | "Duration"
                    | "Decimal"
                    | "Uuid"
                    | "IpAddr"
                    | "IpNet"
            );

            // If it's not a standard type AND not matched by your SQL default types...
            if !is_standard_bare_type && get_default_sql_type(&ident_str).is_none() {
                // Auto-qualify to `crate::pg_mod::types::...`
                let snake_name = to_snake_case(&ident_str);
                let mod_ident = syn::Ident::new(&snake_name, proc_macro2::Span::call_site());
                let orig_ident = segment.ident.clone();
                return syn::parse_quote!(crate::pg_mod::types::#mod_ident::#orig_ident);
            }
        }
    }

    new_ty
}

fn get_default_sql_type(inner: &str) -> Option<&'static str> {
    match inner {
        "i8" | "i16" => Some("SMALLINT"),
        "i32" => Some("INTEGER"),
        "i64" | "isize" => Some("BIGINT"),
        "i128" => Some("NUMERIC(39,0)"),
        "u8" => Some("SMALLINT"),
        "u16" => Some("INTEGER"),
        "u32" => Some("BIGINT"),
        "u64" | "u128" | "usize" => Some("NUMERIC(20,0)"),
        "f32" => Some("REAL"),
        "f64" => Some("DOUBLE PRECISION"),
        "bool" => Some("BOOLEAN"),
        "String" | "&str" => Some("TEXT"),
        "char" => Some("CHAR(1)"),
        "Uuid" | "uuid::Uuid" => Some("UUID"),
        "DateTime<Utc>" | "chrono::DateTime<Utc>" => Some("TIMESTAMP WITH TIME ZONE"),
        "NaiveDateTime" | "chrono::NaiveDateTime" => Some("TIMESTAMP"),
        "NaiveDate" | "chrono::NaiveDate" => Some("DATE"),
        "NaiveTime" | "chrono::NaiveTime" => Some("TIME"),
        "Duration" | "std::time::Duration" => Some("INTERVAL"),
        "Value" | "serde_json::Value" => Some("JSONB"),
        "Decimal" | "rust_decimal::Decimal" => Some("NUMERIC(19,4)"),
        "Vec<u8>" | "Bytes" | "bytes::Bytes" => Some("BYTEA"),
        "Vec<String>" => Some("TEXT[]"),
        "Vec<i32>" => Some("INTEGER[]"),
        "Vec<i64>" => Some("BIGINT[]"),
        "Vec<f64>" => Some("DOUBLE PRECISION[]"),
        "Vec<bool>" => Some("BOOLEAN[]"),
        "IpAddr" | "std::net::IpAddr" => Some("INET"),
        "IpNet" | "ipnet::IpNet" => Some("CIDR"),
        _ => None,
    }
}

fn parse_partition_str(input: &str) -> Option<(String, String)> {
    if let Some(start) = input.find('(') {
        if let Some(end) = input.find(')') {
            let kind = input[..start].trim().to_string();
            let col = input[start + 1..end].trim().to_string();
            if !kind.is_empty() && !col.is_empty() {
                return Some((kind, col));
            }
        }
    }
    None
}

fn to_snake_case(s: &str) -> String {
    let mut snake = String::new();
    for (i, ch) in s.char_indices() {
        if i > 0 && ch.is_uppercase() {
            snake.push('_');
        }
        snake.push(ch.to_ascii_lowercase());
    }
    snake
}
