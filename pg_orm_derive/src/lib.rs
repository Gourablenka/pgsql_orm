use proc_macro::TokenStream;
use quote::quote;
use syn::{parse_macro_input,ItemStruct,Fields, DeriveInput};


#[proc_macro_attribute]
pub fn PgTable(_attr: TokenStream, item: TokenStream) -> TokenStream {
    // Parse the entire struct attached to the macro
    let input = parse_macro_input!(item as DeriveInput);
    
    let expanded = pg_orm_codegen::pgtablee::generate_pg_table(input);
    
    TokenStream::from(expanded)
}

#[proc_macro_attribute]
pub fn PgType(_attr: TokenStream, item: TokenStream) -> TokenStream {
    // We parse the item exactly like a derive input!
    let input = parse_macro_input!(item as DeriveInput);
    
    let expanded = pg_orm_codegen::generate_pg_type(input);
    TokenStream::from(expanded)
}




#[proc_macro_attribute]
pub fn FromRRow(_attr: TokenStream, item: TokenStream) -> TokenStream {
    // Parse the input TokenStream into a syntax tree representing a struct
    let input = parse_macro_input!(item as ItemStruct);
    let struct_name = &input.ident;

    // Extract the field names from the struct
    let mut column_names = Vec::new();
    
    match &input.fields {
        Fields::Named(fields_named) => {
            for field in &fields_named.named {
                if let Some(ident) = &field.ident {
                    // Convert the identifier to a string
                    column_names.push(ident.to_string());
                }
            }
        }
        _ => {
            return syn::Error::new_spanned(
                &input.ident, 
                "#[returning_columns] can only be used on structs with named fields"
            )
            .to_compile_error()
            .into();
        }
    }

    // Generate the output Rust code
    let expanded = quote! {
        // 1. Re-emit the struct and derive sqlx::FromRow for Postgres compatibility
        #[derive(sqlx::FromRow,Debug,Clone,serde::Deserialize)]
        #input

        // 2. Implement the FromRRow trait
        impl pg_orm::FromRRow for #struct_name {
            fn columns() -> &'static [&'static str] {
                &[ #( #column_names ),* ]
            }
        }
    };

    // Return the generated tokens back to the compiler
    TokenStream::from(expanded)
}
