<h1 align="center">🚀 pg_orm</h1>

<p align="center">
  <strong>A lightning-fast, schema-aware, macro-driven PostgreSQL ORM for Rust, built on top of <code>sqlx</code>.</strong>
</p>

<p align="center">
  <code>pg_orm</code> is designed for high-performance enterprise applications. It provides compile-time query building, automatic DDL generation, dynamic tenant prefixing, advanced PostgreSQL extensions (JSONB/LTREE), and seamless partition management—all powered by deeply optimized Rust macros.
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
Use the #[PgTable] attribute macro to define tables. The macro automatically handles standard type resolution and seamlessly supports locally defined Enums/Types.

Table-Level Attributes:

#[pgtn = "table_name"] - Base table name.

#[partition = "Hash(id)"] - Table partitioning logic.

#[rawsql = "..."] - Inject raw SQL (e.g., RLS policies, triggers). Supports the {table_name} placeholder.

Column-Level #[pgsql(...)] Attributes:

Keys & Identity: pk, ai, ai_start = 1000

Constraints: unique, not_null = false, immutable, check = "amount >= 0"

Foreign Keys: fk = "other_table.id". Tip: Use fk = "self.id" for self-referential hierarchies!

Indexes: index, index_type = "gin", index_group = "composite_name"

Rust
use pg_orm_derive::PgTable;

#[PgTable]
#[pgtn = "account"]
#[rawsql = "ALTER TABLE {table_name} ENABLE ROW LEVEL SECURITY;"]
#[rawsql = "CREATE POLICY tenant_iso ON {table_name} USING (tenant_id = current_setting('app.tenant')::BIGINT);"]
pub struct Account {
    #[pgsql(pk, ai)]
    pub account_id: i64,

    #[pgsql(unique, index, index_type = "hash")]
    pub account_code: String,

    // Natively use your local PgTypes!
    pub status: Status, 
    pub norm_balance: NormalBalance,

    // Automatically resolves "self" to this table's dynamically generated name
    #[pgsql(not_null = false, fk = "self.account_id", index)]
    pub parent_id: Option<i64>,
    
    // Multi-column composite index
    #[pgsql(index_group = "tenant_currency")]
    pub tenant_id: i64,
    
    #[pgsql(not_null = false, index_group = "tenant_currency")]
    pub currency_code: Option<String>,
}
3. Special Types (JSONB & LTREE)
The ORM natively supports powerful PostgreSQL extensions.

📦 JSONB:
Wrap any serde_json::Value or serializable struct in sqlx::types::Json.

Rust
#[pgsql(index, index_type = "gin")]
pub dynamic_dimensions: sqlx::types::Json<serde_json::Value>,
🌳 LTREE (Hierarchical Paths):
Use the custom Ltree<T> wrapper to store paths (e.g., "Electronics.Computers"). It automatically handles encoding/decoding.

Rust
#[pgsql(index, index_type = "gist")]
pub path: crate::pg_mod::types::ltree::Ltree<String>,
4. Insertions
Rust
let new_account = InsertAccount {
    account_code: "1000".to_string(),
    status: Status::Active,
    norm_balance: NormalBalance::Debit,
    ..Default::default()
};

let account: Account = Account::insert(new_account)
    .returning(&["*"])
    .exec(&pool, &migration_state)
    .await?;
5. Selecting & Joining
Rust
let active_accounts = Account::find()
    .inner_join_related::<JournalLine>()
    .filter_joined::<JournalLine>(journal_line_column::is_posted.eq(true))
    .filter(column::tenant_id.eq(1))
    .all(&pool, &migration_state)
    .await?;
6. Updates & JSONB Mutations
Standard fields are updated using SetVal wrappers (e.g., Some(val).into()).

Rust
let mut update_data = UpdateAccount::default();
update_data.status = Some(Status::Dead).into();

Account::update(update_data)
    .filter(column::account_id.eq(5))
    .exec(&pool, &migration_state)
    .await?;
🔥 Dynamic JSONB Updates:
Append to or delete from a JSONB object directly in the database without fetching it first!

Rust
// Generates: column = column || {"new_key": "value"}
let append_op = column::dynamic_dimensions.jsonb_concat(serde_json::json!({"new_key": "value"}));

// Generates: column = column - "old_key"
let delete_op = column::dynamic_dimensions.jsonb_delete_key("old_key".to_string());
7. Deletions
By default, deletions require a .filter() to prevent accidental table wipes.

Rust
Account::delete()
    .filter(column::status.eq(Status::Dead))
    .exec(&pool, &migration_state)
    .await?;

// Unconditional wipe (requires explicit opt-in)
Account::delete().allow_unconditional().exec(&pool, &mig).await?;
8. Advanced Filtering
All columns grant access to rich SQL operators via column::col_name:

Standard & Text: .eq(), .ne(), .gt(), .lte(), .is_null(), .is_in(vec), .between(l, h), .like(), .ilike(), .regex() (~)

JSONB Filters: .jsonb_contains(val), .jsonb_is_contained(val), .jsonb_has_key("key"), .jsonb_has_any_keys(vec)

LTREE Filters: .ltree_ancestor_of("A.B"), .ltree_descendant_of("A"), .ltree_matches("*.B.*")

9. Migrations & DDL Generation
CreateMigration acts as your single source of truth, dynamically generating the full schema (Tables, Enums, Indexes, Checks, and Raw SQL).

Rust
use pg_orm::create_migration::CreateMigration;

let mut migrator = CreateMigration::new(current_migration_state);
migrator.add_type::<Status>();
migrator.add_table::<Account::Create>();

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
- `#[pgsql(...)]` constraints: `pk`, `ai`, `unique`, `not_null = false`, `fk = "table.col"`, `index`, `index_type="gin"`, `index_group="group_name"`, `check="val > 0"`.
- Table-level raw SQL: `#[rawsql = "ALTER TABLE {table_name} ENABLE ROW LEVEL SECURITY;"]`.
- To reference a column in the same table for a foreign key, use `fk = "self.column_name"`.
- Custom enums and local types can be used natively without module prefixes (e.g., `pub status: Status`).
- Types like `chrono::DateTime`, `sqlx::types::Json`, and `Ltree` are supported automatically.

## 2. Type Definitions (Enums)
- Use `#[PgType]` and `#[pgtype(name = "enum_name", public = true)]`.
- Do NOT manually add `sqlx::Type` or `serde` derives; the macro injects them.

## 3. Query Building
- The macro generates `Insert{Model}` and `Update{Model}` structs automatically.
- It generates a `column` module for type-safe filtering.
- **Filters:** `.eq()`, `.gt()`, `.is_in(vec)`, `.between(low, high)`, `.ilike()`, `.regex()`.
- **JSONB Filters:** `.jsonb_contains()`, `.jsonb_has_key()`.
- **JSONB Updates:** `.jsonb_concat(json)`, `.jsonb_delete_key("key")`.
- **LTREE Filters:** `.ltree_ancestor_of()`, `.ltree_descendant_of()`.

## 4. Execution
- Executors (`.exec()`, `.all()`, `.one()`, `.fetch_one()`) require TWO arguments: `(&pool, &migration_state)`.
- **Insert Example:** `User::insert(InsertUser { email: "a".into(), ..Default::default() }).returning(&["*"]).exec(&pool, &mig).await?;`
- **Update Example:** (Fields use `SetVal`)
  `let mut data = UpdateUser::default(); data.email = Some("b".into()).into(); User::update(data).filter(column::id.eq(1)).exec(&pool, &mig).await?;`
Ultra-Condensed Context (< 300 Tokens)
Plaintext
# Custom Rust `pg_orm` (sqlx) Context
Macros auto-inject derives (Debug, Clone, sqlx::FromRow/Type, serde, etc.). Do not add manually.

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
    #[pgsql(check="amount > 0")] pub amount: Decimal,
    pub tags: sqlx::types::Json<serde_json::Value>,
    pub path: crate::pg_mod::types::ltree::Ltree<String>,
    pub status: Status, // Local types used natively
}

Auto-generates: InsertUser, UpdateUser, and column::* markers.

**3. Queries (Executors need `(&pool, &mig)`):**
- **Insert:** `User::insert(InsertUser { email: "a".into(), ..Default::default() }).returning(&["*"]).exec(&pool, &mig).await?;`
- **Select/Join:** `User::find().inner_join_related::<Post>().filter(column::id.eq(1)).all(&pool, &mig).await?;`
- **Update (Uses `SetVal` wrappers):** `let mut u = UpdateUser::default(); u.email = Some("b".into()).into(); User::update(u).filter(column::id.is_in(vec![1])).exec(&pool, &mig).await?;`

**4. Operators (`column::col_name.operator(...)`):**
- *Standard:* `.eq(), .gt(), .like(), .is_in(), .between(), .is_null()`
- *JSONB:* `.jsonb_contains(), .jsonb_has_key(), .jsonb_concat()`
- *LTREE:* `.ltree_ancestor_of(), .ltree_descendant_of(), .ltree_matches()`
