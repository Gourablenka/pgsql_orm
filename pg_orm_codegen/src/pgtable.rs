// =====================================================================
// ==================== PgTable Implementation =========================
// =====================================================================

use proc_macro2::TokenStream;
use quote::quote;
use std::env;
use std::fs;
use std::path::Path;
use syn::{Data, DeriveInput, Fields, Type};



#[derive(Default, Debug)]
struct ParsedTable {
    x_name: String,
    name: String,
    partition_kind: Option<String>,
    partition_col: Option<String>,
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
            index_group: None,
            check: None,
            immutable: false,
        }
    }
}

pub fn generate_pg_table(input: DeriveInput) -> TokenStream {
    let struct_name = &input.ident;
    let struct_vis = &input.vis;
    let snake_name = crate::to_snake_case(&struct_name.to_string());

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
                    if let Some((kind, col)) = crate::parse_partition_str(&s.value()) {
                        table_meta.partition_kind = Some(kind);
                        table_meta.partition_col = Some(col);
                    }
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
        let mut pf = ParsedField::new(ident, field.ty.clone());

        if let Type::Path(tp) = &field.ty {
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
    clean_input.attrs = clean_input
        .attrs
        .into_iter()
        .filter_map(|attr| {
            let path = attr.path();
            // Strip macro attributes so compiler doesn't panic
            if path.is_ident("pgtn") || path.is_ident("partition") {
                return None;
            }
            Some(attr)
        })
        .collect();
        
    // 1. Automatically inject standard database derives onto the struct!
    let extra_derives: syn::Attribute = syn::parse_quote! {
        #[pg_orm::FromRRow]
    };
    clean_input.attrs.push(extra_derives);

    // 2. Strip #[pgsql] from the struct's fields
    if let syn::Data::Struct(ref mut s) = clean_input.data {
        if let syn::Fields::Named(ref mut fields) = s.fields {
            for field in fields.named.iter_mut() {
                field.attrs.retain(|a| !a.path().is_ident("pgsql"));
            }
        }
    }
    
    // This is the clean, fully-compilable struct
    let clean_struct = quote! { #clean_input };

    // --- GENERATE TRAITS (COMPILER CODE) ---
    let col_structs = parsed_fields.iter().map(|f| {
        let col_ident = &f.ident;
        let col_name_str = f.ident.to_string();
        let ty = f.inner_ty.as_ref().unwrap_or(&f.ty);

        quote! {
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
            #(#col_structs)*
        }
    };

    let part_col_ty = if let Some(col) = &table_meta.partition_col {
        let col_ident = syn::Ident::new(col, proc_macro2::Span::call_site());
        quote! { column::#col_ident }
    } else {
        quote! { pg_orm::create_migration::create_table::partition_kind::NoColPart }
    };

    let build_part_override =
        if let (Some(kind), Some(_)) = (&table_meta.partition_kind, &table_meta.partition_col) {
            let kind_ident = syn::Ident::new(kind, proc_macro2::Span::call_site());
            quote! {
                type Pratition = pg_orm::create_migration::create_table::partition_kind::#kind_ident<#part_col_ty>;
            }
        } else {
            quote! {
                type Pratition = pg_orm::create_migration::create_table::partition_kind::NoColPart;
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
        } else if let Some(mapped) = crate::get_default_sql_type(&type_name_str) {
            quote! { #mapped.to_string() }
        } else {
            quote! { <#type_node as pg_orm::PgType>::get_schema_type_name() }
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
        use pg_orm::setval::IntoSetVal;
        use pg_orm::CreateTableTrait;
        use pg_orm::PgType;

        #columns_module
        #create_table_impl
        #pg_table_impl
        #pg_row_update
    };
    let outtttt= quote! {};

    // --- RETURN BOTH STRUCT AND TRAITS TO COMPILER ---
    let final_code = quote! {
        #clean_struct
        #compiler_code
    };

    // --- WRITE READABLE FILE ---
    // (Note: Removed 'PgTable' identifier from this function call which was throwing a compilation error)
    let syntax_tree: syn::File =
        syn::parse2(final_code.clone()).expect("Generated PgTable code must be valid Rust syntax");
    let formatted_code = prettyplease::unparse(&syntax_tree);
    crate::write_readable_boilerplate(crate::FileType::PgTable,&snake_name, &formatted_code);

    // ONLY return the combined Struct + Traits back to rustc
    outtttt
}
fn generate_ddl_stream(table: &ParsedTable, fields: &[ParsedField]) -> TokenStream {
    let mut ddl_parts = Vec::new();
    let mut format_args = Vec::new();

    let mut index_groups: std::collections::HashMap<String, Vec<String>> =
        std::collections::HashMap::new();
    let mut single_indexes = Vec::new();
    let mut pks = Vec::new();

    for f in fields {
        let col_name_str = f.ident.to_string();
        let mut base = format!("{} ", col_name_str.clone());

        let type_node = f.inner_ty.as_ref().unwrap_or(&f.ty);
        let type_name_str = quote!(#type_node).to_string().replace(" ", "");

        let sql_type_expr = if let Some(explicit) = &f.explicit_sql_type {
            quote! { #explicit }
        } else if let Some(mapped) = crate::get_default_sql_type(&type_name_str) {
            quote! { #mapped }
        } else {
            quote! { <#type_node>::get_schema_type_name() }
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
        /*
        if let Some(fk) = &f.fk {
            let parts: Vec<&str> = fk.split('.').collect();
            if parts.len() == 2 {
                base.push_str(&format!(" REFERENCES {}({})", parts[0], parts[1]));
            }
        }
         */
        if f.index {
            single_indexes.push(col_name_str.clone());
        }
        if let Some(group) = &f.index_group {
            index_groups
                .entry(group.clone())
                .or_default()
                .push(col_name_str.clone());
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
    // 2. Append the PARTITION BY clause if partition data is present
    if let (Some(kind), Some(col)) = (&table.partition_kind, &table.partition_col) {
        let sql_kind = kind.to_uppercase(); // Converts "Hash" to "HASH", "Range" to "RANGE", etc.
        final_ddl_string.push_str(&format!("\nPARTITION BY {} ({})", sql_kind, col));
    }
    final_ddl_string.push_str(";");

    for col in single_indexes {
        let idx_name = format!("{}_{}_sidx", tn, col);
        final_ddl_string.push_str(&format!(
            "\nCREATE INDEX {} ON {} ({});",
            idx_name, table_name, col
        ));
    }

    for (group_name, cols) in index_groups {
        let idx_name = format!("{}_{}_gidx", tn, group_name);
        let joined_cols = cols.join(", ");
        final_ddl_string.push_str(&format!(
            "\nCREATE INDEX {} ON {} ({});",
            idx_name, table_name, joined_cols
        ));
    }

    quote! {
        static DDL: std::sync::OnceLock<String> = std::sync::OnceLock::new();
        DDL.get_or_init(|| {
            format!(#final_ddl_string, #(#format_args),*)
        }).as_str()
    }
}