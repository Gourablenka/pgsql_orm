Here is the fully updated, GitHub-ready README.md. It now highlights the associated constants query syntax (e.g., Account::is_active), multiple tables per file, and the updated LLM Context Prompts.

Copy the entire code block below and paste it directly into your README.md file:

Markdown
<h1 align="center">🚀 pg_orm</h1>

<p align="center">
  <strong>A lightning-fast, schema-aware, macro-driven PostgreSQL ORM for Rust, built on top of <code>sqlx</code>.</strong>
</p>

<p align="center">
  <code>pg_orm</code> is designed for high-performance enterprise applications. It provides compile-time query building, automatic DDL generation, dynamic tenant prefixing, advanced PostgreSQL extensions (JSONB/LTREE), seamless partition management, and an incredibly intuitive <b>associated-constant query syntax</b>—all powered by deeply optimized Rust macros.
</p>

---

## 📑 Table of Contents
1. [Defining Types (Enums)](#1-defining-types-enums)
2. [Defining Tables](#2-defining-tables)
3. [Special Types (JSONB & LTREE)](#3-special-types-jsonb--ltree)
4. [Insertions](#4-insertions)
5. [Selecting & Joining](#5-selecting--joining)
6. [Updates & JSONB Mutations](#6-updates--jsonb-mutations)
7. [Deletions](#7-deletions)
8. [Advanced Filtering](#8-advanced-filtering)
9. [Migrations & DDL Generation](#9-migrations--ddl-generation)
10. [Debugging (File Generation)](#10-debugging-file-generation)
11. [🤖 LLM Context Prompts](#11--llm-context-prompts)

---

## 1. Defining Types (Enums)

Use the `#[PgType]` attribute macro for custom PostgreSQL Enums or Composite Types.

> ✨ **Magic:** The macro automatically injects standard derives (`Debug`, `Clone`, `Default`, `serde::Serialize`, `serde::Deserialize`, `sqlx::Type`) and handles the database mapping!

```rust
use pg_orm_derive::PgType;

#[PgType]
#[pgtype(name = "status", public = true)] 
pub enum Status {
    Active,
    #[default]
    Dead,
}
2. Defining Tables
Use the #[PgTable] attribute macro to define tables. You can define multiple tables in a single file without namespace collisions. The macro seamlessly supports locally defined Enums/Types natively.

Table-Level Attributes:

#[pgtn = "table_name"] - Base table name.

#[partition = "Hash(id)"] - Table partitioning logic.

#[rawsql = "..."] - Inject raw SQL (e.g., RLS policies, triggers). Supports the {table_name} placeholder.

Column-Level #[pgsql(...)] Attributes:

Keys & Identity: pk, ai, ai_start = 1000

Constraints: unique, not_null = false, immutable, check = "amount >= 0", default = "'{}'::jsonb"

Foreign Keys: fk = "other_table.id". Tip: Use fk = "self.id" for self-referential hierarchies!

Indexes: index, index_type = "gin", index_group = "composite_name"

Rust
use pg_orm_derive::PgTable;

#[PgTable]
#[pgtn = "account"]
#[rawsql = "ALTER TABLE {table_name} ENABLE ROW LEVEL SECURITY;"]
pub struct Account {
    #[pgsql(pk, ai)]
    pub account_id: i64,

    #[pgsql(unique, type = "VARCHAR(30)", not_null = true)]
    pub name: String,

    // Natively use your local PgTypes!
    pub status: Status, 

    // Automatically resolves "self" to this table's dynamically generated name
    #[pgsql(not_null = false, fk = "self.account_id", index)]
    pub parent_id: Option<i64>,
    
    // Multi-column composite index
    #[pgsql(index_group = "tenant_currency")]
    pub tenant_id: i64,
    
    #[pgsql(not_null = false, index_group = "tenant_currency")]
    pub currency_code: Option<String>,
}

// You can easily define a second table in the exact same file!
#[PgTable]
#[pgtn = "journal_entry"]
pub struct JournalEntry {
    #[pgsql(pk, ai)]
    pub entry_id: i64,
    #[pgsql(fk = "account.account_id")]
    pub account_id: i64,
}
3. Special Types (JSONB & LTREE)
The ORM natively supports powerful PostgreSQL extensions.

📦 JSONB:
Wrap any serde_json::Value or serializable struct in sqlx::types::Json.

Rust
#[pgsql(index, index_type = "gin", default = "'{}'::jsonb")]
pub dynamic_dimensions: sqlx::types::Json<serde_json::Value>,
🌳 LTREE (Hierarchical Paths):
Use the custom Ltree<T> wrapper to store paths (e.g., "Electronics.Computers"). It automatically handles encoding/decoding.

Rust
#[pgsql(index, index_type = "gist")]
pub path: pg_orm::pgtype::LTree<String>,
4. Insertions
Rust
let new_account = InsertAccount {
    name: "Revenue".to_string(),
    status: Status::Active,
    ..Default::default()
};

let account: Account = Account::insert(new_account)
    .returning(&["*"])
    .exec(&pool, &migration_state)
    .await?;
5. Selecting & Joining
The query builder uses associated constants attached directly to your struct for unmatched IDE autocomplete and safety!

Rust
let active_accounts = Account::find()
    // Type Account:: and your IDE will auto-complete the columns!
    .filter(Account::tenant_id.eq(1))
    .filter(Account::status.eq(Status::Active))
    
    .inner_join_related::<JournalEntry>()
    .filter_joined::<JournalEntry>(JournalEntry::entry_id.gt(100))
    
    .all(&pool, &migration_state)
    .await?;
6. Updates & JSONB Mutations
Standard fields are updated using SetVal wrappers (e.g., Some(val).into()).

Rust
let mut update_data = UpdateAccount::default();
update_data.status = Some(Status::Dead).into();

Account::update(update_data)
    .filter(Account::account_id.eq(5))
    .exec(&pool, &migration_state)
    .await?;
🔥 Dynamic JSONB Updates:
Append to or delete from a JSONB object directly in the database without fetching it first!

Rust
// Generates: meta = meta || {"new_key": "value"}
let mut update = UpdateAccount::default();
update.meta = Account::meta.jsonb_concat(serde_json::json!({"new_key": "value"})).into();

// Generates: meta = meta - "old_key"
let delete_op = Account::meta.jsonb_delete_key("old_key".to_string());
7. Deletions
By default, deletions require a .filter() to prevent accidental table wipes.

Rust
Account::delete()
    .filter(Account::status.eq(Status::Dead))
    .exec(&pool, &migration_state)
    .await?;

// Unconditional wipe (requires explicit opt-in)
Account::delete().allow_unconditional().exec(&pool, &mig).await?;
8. Advanced Filtering
All columns grant access to rich SQL operators via Model::column_name:

Standard & Text: .eq(), .ne(), .gt(), .lte(), .is_null(), .is_in(vec), .between(l, h), .like(), .ilike(), .regex() (~)

JSONB Filters: .jsonb_contains(val), .jsonb_is_contained(val), .jsonb_has_key("key"), .jsonb_has_any_keys(vec)

LTREE Filters: .ltree_ancestor_of("A.B"), .ltree_descendant_of("A"), .ltree_matches("*.B.*")

9. Migrations & DDL Generation
CreateMigration acts as your single source of truth, dynamically generating the full schema (Tables, Enums, Indexes, Checks, Default values, and Raw SQL).

Rust
use pg_orm::create_migration::CreateMigration;

let mut migrator = CreateMigration::new(current_migration_state);
migrator.add_type::<Status>();
migrator.add_table::<Account::Create>();
migrator.add_table::<JournalEntry::Create>();

let sql_script = migrator.prepare();
sqlx::query(&sql_script).execute(&pool).await?;
10. Debugging (File Generation)
By default, the macros compile purely in-memory for maximum compilation speed. To generate human-readable boilerplate files (for IDE reference or debugging), run Cargo with the PG_ORM_GEN environment variable:

Bash
# Linux / macOS
PG_ORM_GEN=1 cargo build

# Windows (PowerShell)
$env:PG_ORM_GEN=1; cargo build; Remove-Item Env:\PG_ORM_GEN
This writes the generated code into src/pg_mod/tables/ and src/pg_mod/types/.

11. 🤖 LLM Context Prompts
(Copy and paste one of these blocks into ChatGPT, Claude, or Gemini to give it instant context on how to write code for this framework).

Standard Context (Recommended)
Plaintext
# Context: Custom Rust PostgreSQL ORM Framework

I am using a custom Rust ORM built on top of `sqlx`. Please follow these exact rules when generating code for database operations:

## 1. Table Definitions
- Use `#[PgTable]` and `#[pgtn = "table_name"]`. Do NOT manually derive `sqlx::FromRow`, `Clone`, or `Debug`.
- `#[pgsql(...)]` constraints: `pk`, `ai`, `unique`, `not_null = false`, `fk = "table.col"`, `index`, `index_type="gin"`, `index_group="group_name"`, `check="val > 0"`, `default="'{}'::jsonb"`.
- Table-level raw SQL: `#[rawsql = "ALTER TABLE {table_name} ENABLE ROW LEVEL SECURITY;"]`.
- To reference a column in the same table for a foreign key, use `fk = "self.column_name"`.
- Custom enums and local types can be used natively without module prefixes (e.g., `pub status: Status`).
- Types like `chrono::DateTime`, `sqlx::types::Json`, and `Ltree` are supported automatically. Multiple tables can be declared in one file.

## 2. Type Definitions (Enums)
- Use `#[PgType]` and `#[pgtype(name = "enum_name", public = true)]`.
- Do NOT manually add `sqlx::Type` or `serde` derives; the macro injects them.

## 3. Query Building (Associated Constants)
- The macro generates `Insert{Model}` and `Update{Model}` structs automatically.
- Column references are associated constants on the struct itself (e.g., `User::email.eq("a@b.com")`). Do NOT use `column::email`.
- **Filters:** `.eq()`, `.gt()`, `.is_in(vec)`, `.between(low, high)`, `.ilike()`, `.regex()`.
- **JSONB Filters:** `.jsonb_contains()`, `.jsonb_has_key()`.
- **JSONB Updates:** `.jsonb_concat(json)`, `.jsonb_delete_key("key")`.
- **LTREE Filters:** `.ltree_ancestor_of()`, `.ltree_descendant_of()`.

## 4. Execution
- Executors (`.exec()`, `.all()`, `.one()`, `.fetch_one()`) require TWO arguments: `(&pool, &migration_state)`.
- **Insert Example:** `User::insert(InsertUser { email: "a".into(), ..Default::default() }).returning(&["*"]).exec(&pool, &mig).await?;`
- **Update Example:** (Fields use `SetVal`)
  `let mut data = UpdateUser::default(); data.email = Some("b".into()).into(); User::update(data).filter(User::id.eq(1)).exec(&pool, &mig).await?;`
Ultra-Condensed Context (< 300 Tokens)
Plaintext
# Custom Rust `pg_orm` (sqlx) Context
Macros auto-inject derives (Debug, Clone, sqlx::FromRow/Type, serde). Multiple tables per file are supported.

**1. Types:**
`#[PgType] #[pgtype(name="status", public=true)] pub enum Status { Active, #[default] Dead }`

**2. Tables:**
#[PgTable]
#[pgtn = "users"]
#[rawsql = "ALTER TABLE {table_name} ENABLE ROW LEVEL SECURITY;"]
pub struct User {
    #[pgsql(pk, ai)] pub id: i64,
    #[pgsql(unique, index, index_type="hash")] pub email: String,
    #[pgsql(not_null=false, fk="self.id", index_group="dim_idx")] pub parent_id: Option<i64>,
    #[pgsql(check="amount > 0", default="'{}'::jsonb")] pub meta: sqlx::types::Json<serde_json::Value>,
    pub path: pg_orm::pgtype::LTree<String>,
    pub status: Status, // Local types used natively
}

Auto-generates: InsertUser, UpdateUser, and `User::col_name` query markers.

**3. Queries (Executors need `(&pool, &mig)`):**
- **Insert:** `User::insert(InsertUser { email: "a".into(), ..Default::default() }).returning(&["*"]).exec(&pool, &mig).await?;`
- **Select/Join:** `User::find().inner_join_related::<Post>().filter(User::id.eq(1)).all(&pool, &mig).await?;`
- **Update (Uses `SetVal` wrappers):** `let mut u = UpdateUser::default(); u.email = Some("b".into()).into(); User::update(u).filter(User::id.is_in(vec![1])).exec(&pool, &mig).await?;`

**4. Operators (`Model::col_name.operator(...)`):**
- *Standard:* `.eq(), .gt(), .like(), .is_in(), .between(), .is_null()`
- *JSONB:* `.jsonb_contains(), .jsonb_has_key(), .jsonb_concat()`
- *LTREE:* `.ltree_ancestor_of(), .ltree_descendant_of(), .ltree_matches()`
