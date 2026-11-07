use proc_macro2::TokenStream;
use quote::quote;
use std::env;
use std::fs;
use std::path::Path;
use syn::{Data, DeriveInput, Fields, Type};

pub mod pgtablee;
enum FileType {
    PgType,
    PgTable,
}

// =====================================================================
// ==================== PgType Implementation ==========================
// =====================================================================

#[derive(Debug)]
struct ParsedPgType {
    name: String,
    is_public: bool,
    rawsql: Option<String>,
}

impl Default for ParsedPgType {
    fn default() -> Self {
        Self {
            name: String::new(),
            is_public: true,
            rawsql: None,
        }
    }
}

// Notice input is now `mut input` so we can modify its attributes
pub fn generate_pg_type(mut input: DeriveInput) -> TokenStream {
    let struct_name = &input.ident;
    let snake_name = to_snake_case(&struct_name.to_string());

    let mut type_meta = ParsedPgType::default();

    // Parse your #[pgtype(name = "...")] configurations just like before
    for attr in &input.attrs {
        if attr.path().is_ident("pgtype") {
            let _ = attr.parse_nested_meta(|meta| {
                if meta.path.is_ident("name") {
                    let val: syn::LitStr = meta.value().unwrap().parse().unwrap();
                    type_meta.name = val.value();
                } else if meta.path.is_ident("public") {
                    let val: syn::LitBool = meta.value().unwrap().parse().unwrap();
                    type_meta.is_public = val.value;
                } else if meta.path.is_ident("rawsql") {
                    let val: syn::LitStr = meta.value().unwrap().parse().unwrap();
                    type_meta.rawsql = Some(val.value());
                }
                Ok(())
            });
        }
    }

    if type_meta.name.is_empty() {
        type_meta.name = snake_name.clone();
    }

    let is_pub = if type_meta.is_public {
        quote!(pg_orm::PubType::Pub)
    } else {
        quote!(pg_orm::PubType::Pri)
    };
    let type_name_str = &type_meta.name;

    let sql_ddl_stream = if let Some(raw) = &type_meta.rawsql {
        let safe_raw = raw.replace("{type_name}", "{}");
        quote! {
            static DDL: std::sync::OnceLock<String> = std::sync::OnceLock::new();
            DDL.get_or_init(|| {
                let full_name = <Self as pg_orm::PgTypeCast>::get_schema_type_name();
                format!(#safe_raw, full_name)
            }).as_str()
        }
    } else {
        match &input.data {
            Data::Enum(e) => generate_enum_ddl(&type_meta, e),
            Data::Struct(s) => match &s.fields {
                Fields::Named(fields) => generate_composite_ddl(&type_meta, fields),
                Fields::Unnamed(_) => quote! { "" },
                Fields::Unit => quote! { "" },
            },
            _ => panic!("PgType only supports Enums and Structs"),
        }
    };

    // =========================================================
    // NEW: Inject Automatic Derives and SQLx Attributes!
    // =========================================================

    // 1. Strip the custom `#[pgtype]` attribute from the final output so the compiler doesn't complain
    input.attrs.retain(|attr| !attr.path().is_ident("pgtype"));

    // 2. Inject standard derives
    let extra_derives: syn::Attribute = syn::parse_quote! {
        #[derive(Debug, Clone, sqlx::Type, serde::Deserialize,serde::Serialize, Default)]
    };
    input.attrs.push(extra_derives);

    // 3. Inject sqlx type configuration to map it to the database
    let sqlx_config: syn::Attribute = syn::parse_quote! {
        #[sqlx(type_name = #type_name_str)]
    };
    input.attrs.push(sqlx_config);

    // =========================================================

    // Now compiler code INCLUDES the struct (because attribute macros replace the original)
    let compiler_code = quote! {
        #input // The struct with all auto-injected attributes!

        impl pg_orm::PgType for #struct_name {
                fn sql_ddl() -> &'static str {
                #sql_ddl_stream
            }
        }
        impl pg_orm::IsPublic for #struct_name {
            fn is_public() -> pg_orm::PubType {
                #is_pub
            }
        }

        impl std::fmt::Display for #struct_name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                std::fmt::Debug::fmt(self, f)
            }
        }
    };

    let file_code = quote! {
        #compiler_code
    };

    write_readable_boilerplate(
        FileType::PgType,
        &format!("{}", snake_name),
        file_code.clone(),
    );

    compiler_code
}

fn generate_enum_ddl(_type_meta: &ParsedPgType, enum_data: &syn::DataEnum) -> TokenStream {
    let variants: Vec<String> = enum_data
        .variants
        .iter()
        .map(|v| format!("'{}'", v.ident))
        .collect();

    let ddl_string = format!("CREATE TYPE {{}} AS ENUM ({});", variants.join(", "));

    quote! {
        static DDL: std::sync::OnceLock<String> = std::sync::OnceLock::new();
        DDL.get_or_init(|| {
            let full_name = <Self as pg_orm::PgTypeCast>::get_schema_type_name();
            format!(#ddl_string, full_name)
        }).as_str()
    }
}

fn generate_composite_ddl(_type_meta: &ParsedPgType, fields: &syn::FieldsNamed) -> TokenStream {
    let mut ddl_parts = Vec::new();
    let mut format_args = Vec::new();

    for field in &fields.named {
        let ident = field.ident.as_ref().unwrap().to_string();
        let mut base = format!("{} ", ident);

        let mut inner_ty = None;
        if let Type::Path(tp) = &field.ty {
            if let Some(segment) = tp.path.segments.last() {
                if segment.ident == "Option" {
                    if let syn::PathArguments::AngleBracketed(args) = &segment.arguments {
                        if let Some(syn::GenericArgument::Type(inner)) = args.args.first() {
                            inner_ty = Some(inner.clone());
                        }
                    }
                }
            }
        }

        let type_node = inner_ty.as_ref().unwrap_or(&field.ty);
        let type_name_str = quote!(#type_node).to_string().replace(" ", "");

        let sql_type_expr = if let Some(mapped) = get_default_sql_type(&type_name_str) {
            quote! { #mapped }
        } else {
            quote! { <#type_node as pg_orm::PgType>::get_schema_type_name() }
        };

        base.push_str("{}");
        format_args.push(sql_type_expr);
        ddl_parts.push(base);
    }

    let ddl_template = format!(
        "CREATE TYPE {{}} AS (\n    {}\n);",
        ddl_parts.join(",\n    ")
    );

    quote! {
        static DDL: std::sync::OnceLock<String> = std::sync::OnceLock::new();
        DDL.get_or_init(|| {
            let full_name = <Self as pg_orm::PgTypeCast>::get_schema_type_name();
            format!(#ddl_template, full_name, #(#format_args),*)
        }).as_str()
    }
}

// =====================================================================
// ==================== Shared Helpers =================================
// =====================================================================

fn write_readable_boilerplate(
    filetype: FileType,
    snake_name: &str,
    file_code: proc_macro2::TokenStream,
) {
    if !cfg!(feature = "gen-files") {
        return ();
    }
    use std::{env, fs, path::Path};
    let syntax_tree: syn::File =
        syn::parse2(file_code).expect("Generated code must be valid Rust syntax");
    let file_content = prettyplease::unparse(&syntax_tree);

    let folder = match filetype {
        FileType::PgTable => "tables",
        FileType::PgType => "types",
    };

    let manifest_dir = env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR not set");
    let src_dir = Path::new(&manifest_dir).join("src");
    let pgmod_dir = src_dir.join("pg_mod");
    fs::create_dir_all(&pgmod_dir).expect("Failed to create pg_mod directory");

    // --- ensure pg_mod/mod.rs exists ---
    let pgmod_path = pgmod_dir.join("mod.rs");
    if !pgmod_path.exists() {
        fs::File::create(&pgmod_path).expect("Failed to create pg_mod/mod.rs");
    }
    let mut pgmod_mod = fs::read_to_string(&pgmod_path).unwrap_or_default();
    let mut pgmod_mod_append = String::new();

    // --- inject pub mod tables/types into pg_mod/mod.rs ---
    let pgmod_entry = format!("pub mod {};", folder);
    if !pgmod_mod.contains(&pgmod_entry) {
        pgmod_mod_append.push_str(&format!("{}\n", pgmod_entry));
    }
    if !pgmod_mod_append.is_empty() {
        use std::io::Write;
        let mut file = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&pgmod_path)
            .expect("Failed to open pg_mod/mod.rs");
        file.write_all(pgmod_mod_append.as_bytes())
            .expect("Failed to append to pg_mod/mod.rs");
    }

    // --- ensure lib.rs/main.rs has mod pg_mod; ---
    /*
    let lib_rs = src_dir.join("lib.rs");
    let main_rs = src_dir.join("main.rs");
    let entry_line = "mod pg_mod;";
    for entry in [&lib_rs, &main_rs] {
        if entry.exists() {
            let content = fs::read_to_string(entry).unwrap_or_default();
            if !content.contains(entry_line) {
                let new_content = format!("{}\n{}", entry_line, content);
                //fs::write(entry, new_content).expect("Failed to write lib.rs/main.rs");
            }
        }
    }
    */
    // --- generate readable file in tables/types ---
    let out_dir = pgmod_dir.join(folder);
    fs::create_dir_all(&out_dir).expect("Failed to create pg_mod subdir");

    let file_path = out_dir.join(format!("{}.rs", snake_name));
    let header = format!(
        "// ==================================================================\n\
         // AUTO-GENERATED BOILERPLATE FOR {}\n\
         // This file is strictly for human readability and IDE reference.\n\
         // The actual code is compiled dynamically in-memory by the macro.\n\
         // DO NOT EDIT THIS FILE DIRECTLY.\n\
         // ==================================================================\n\n",
        snake_name.to_uppercase()
    );
    let final_content = format!("{}{}", header, file_content);
    fs::write(&file_path, final_content).expect("Failed to write readable file");

    // --- ensure tables/types/mod.rs has pub mod {snake_name}; ---
    let mod_path = out_dir.join("mod.rs");
    let mod_entry = format!("pub mod {};", snake_name);
    let mut existing_mod = fs::read_to_string(&mod_path).unwrap_or_default();
    if !existing_mod.contains(&mod_entry) {
        use std::io::Write;
        let mut file = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&mod_path)
            .expect("Failed to open subdir mod.rs");
        file.write_all(format!("{}\n", mod_entry).as_bytes())
            .expect("Failed to append to subdir mod.rs");
    }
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
