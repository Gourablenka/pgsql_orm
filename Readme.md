<div align="center">

# pg_orm

**A lightning-fast, schema-aware, macro-driven PostgreSQL ORM for Rust.**

Built on top of [`sqlx`](https://github.com/launchbadge/sqlx) — compile-time query building, automatic DDL generation, dynamic tenant prefixing, advanced PostgreSQL extensions (JSONB / LTREE), and seamless partition management.

[![Rust](https://img.shields.io/badge/rust-stable-orange.svg)](https://www.rust-lang.org)
[![sqlx](https://img.shields.io/badge/built%20on-sqlx-blue.svg)](https://github.com/launchbadge/sqlx)
[![PostgreSQL](https://img.shields.io/badge/postgres-%3E%3D13-336791.svg)](https://www.postgresql.org)
[![License](https://img.shields.io/badge/license-proprietary-lightgrey.svg)](#)

</div>

---

## Table of Contents

- [Defining Types (Enums)](#1-defining-types-enums)
- [Defining Tables](#2-defining-tables)
- [Special Types (JSONB & LTREE)](#3-special-types-jsonb--ltree)
- [Insertions](#4-insertions)
- [Selecting & Joining](#5-selecting--joining)
- [Updates & JSONB Mutations](#6-updates--jsonb-mutations)
- [Deletions](#7-deletions)
- [Advanced Filtering (Where Clauses)](#8-advanced-filtering-where-clauses)
- [Migrations & DDL Generation](#9-migrations--ddl-generation)
- [Debugging (File Generation)](#10-debugging-file-generation)
- [🤖 LLM Context Prompts](#11--llm-context-prompts)

---

## 1. Defining Types (Enums)

Use the `#[PgType]` attribute macro for custom PostgreSQL enums or composite types.

> ✨ **Magic:** the macro automatically injects standard derives (`Debug`, `Clone`, `Default`, `serde`, `sqlx::Type`) and maps the type to the database.

```rust
use pg_orm_derive::PgType;

#[PgType]
#[pgtype(name = "status", public = true)] // Configures DDL generation & sqlx mapping
pub enum Status {
    Active,
    #[default]
    Dead,
}
```

---

## 2. Defining Tables

Use the `#[PgTable]` attribute macro to define tables. The macro handles standard type resolution (e.g. `chrono::DateTime`) automatically, but leaves your local enums untouched so they work natively.

### Supported `#[pgsql(...)]` attributes

| Attribute | Description |
|---|---|
| `pk`, `ai`, `ai_start = 1000` | Primary key, auto-increment (with optional start value) |
| `unique` | Unique constraint |
| `not_null = false` | Marks the column optional (`Option<T>`) |
| `immutable` | Excludes the column from updates |
| `fk = "table.column"` | Foreign key reference |
| `index`, `index_type = "gin"` | Standard or specialized index |
| `index_group = "name"` | Composite index across multiple columns |
| `check = "amount >= 0"` | Inline SQL check constraint |

### Table-level attributes

| Attribute | Description |
|---|---|
| `#[pgtn = "table_name"]` | Base table name |
| `#[partition = "Hash(id)"]` | Table partitioning strategy |
| `#[rawsql = "..."]` | Inject raw SQL (e.g. RLS policies, triggers). Supports `{table_name}` placeholder |

```rust
use pg_orm_derive::PgTable;

#[PgTable]
#[pgtn = "journal_lines"]
#[rawsql = "ALTER TABLE {table_name} ENABLE ROW LEVEL SECURITY;"]
#[rawsql = "CREATE POLICY tenant_iso ON {table_name} USING (tenant_id = current_setting('app.tenant')::BIGINT);"]
pub struct JournalLine {
    #[pgsql(pk, ai)]
    pub id: i64,

    pub tenant_id: i64,

    // Composite GIST index example
    #[pgsql(index_group = "date_ref", index_type = "gist")]
    pub entry_date: chrono::DateTime<chrono::Utc>,

    #[pgsql(not_null = false, index_group = "date_ref")]
    pub reference: Option<String>,

    // Multi-column row-level constraint applied inline
    #[pgsql(check = "debit >= 0 AND credit >= 0")]
    pub debit: rust_decimal::Decimal,

    pub status: self::Status, // Uses locally defined PgType
}
```

---

## 3. Special Types (JSONB & LTREE)

The ORM natively supports powerful PostgreSQL extensions.

### JSONB

Wrap any `serde_json::Value` or serializable struct in `sqlx::types::Json`.

```rust
#[pgsql(index, index_type = "gin")]
pub dynamic_dimensions: sqlx::types::Json<serde_json::Value>,
```

### LTREE (hierarchical paths)

Use the custom `Ltree<T>` wrapper to store paths (e.g. `"Electronics.Computers"`). It automatically handles encoding/decoding `Vec<T>` to `ltree` strings.

```rust
#[pgsql(index, index_type = "gist")]
pub path: crate::pg_mod::types::ltree::Ltree<String>,
```

---

## 4. Insertions

```rust
let new_line = InsertJournalLine {
    tenant_id: 1,
    debit: rust_decimal::Decimal::new(100, 0),
    status: Status::Active,
    ..Default::default()
};

let line: JournalLine = JournalLine::insert(new_line)
    .returning(&["*"])
    .exec(&pool, &migration_state)
    .await?;
```

---

## 5. Selecting & Joining

```rust
let active_lines = JournalLine::find()
    .inner_join_related::<Account>()
    .filter_joined::<Account>(account_column::is_active.eq(true))
    .filter(column::tenant_id.eq(1))
    .all(&pool, &migration_state)
    .await?;
```

---

## 6. Updates & JSONB Mutations

Standard fields are updated using `SetVal` wrappers (`Some(val).into()`).

```rust
let mut update_data = UpdateJournalLine::default();
update_data.status = Some(Status::Dead).into();

JournalLine::update(update_data)
    .filter(column::id.eq(5))
    .exec(&pool, &migration_state)
    .await?;
```

### Dynamic JSONB updates

Append to or delete from a JSONB object directly in the database — no fetch required.

```rust
// column = column || {"new_key": "value"}
let append_op = column::dynamic_dimensions.jsonb_concat(serde_json::json!({"new_key": "value"}));

// column = column - "old_key"
let delete_op = column::dynamic_dimensions.jsonb_delete_key("old_key".to_string());
```

---

## 7. Deletions

By default, deletions require a `.filter()` to prevent accidental table wipes.

```rust
JournalLine::delete()
    .filter(column::status.eq(Status::Dead))
    .exec(&pool, &migration_state)
    .await?;

// Unconditional wipe (requires explicit opt-in)
JournalLine::delete().allow_unconditional().exec(&pool, &mig).await?;
```

---

## 8. Advanced Filtering (Where Clauses)

All columns grant access to rich SQL operators via `column::col_name`.

**Standard & text**
```
.eq()  .ne()  .gt()  .gte()  .lt()  .lte()
.is_null()  .is_not_null()
.is_in(vec)  .not_in(vec)
.between(low, high)
.like()  .ilike()  .regex()   // (~)
```

**JSONB filtering**
```
.jsonb_contains(json_value)     // (@>)
.jsonb_is_contained(json_value) // (<@)
.jsonb_has_key("key")           // (?)
.jsonb_has_any_keys(vec)        // (?|)
```

**LTREE filtering**
```
.ltree_ancestor_of("Top.Science")  // (@>)
.ltree_descendant_of("Top")        // (<@)
.ltree_matches("*.Science.*")      // (~)
```

---

## 9. Migrations & DDL Generation

`CreateMigration` generates the full schema — tables, enums, indexes, checks, and raw SQL.

```rust
use pg_orm::create_migration::CreateMigration;

let mut migrator = CreateMigration::new(current_migration_state);
migrator.add_type::<Status>();
migrator.add_table::<JournalLine::Create>();

let sql_script = migrator.prepare();
sqlx::query(&sql_script).execute(&pool).await?;
```

---

## 10. Debugging (File Generation)

By default, the macros compile purely in-memory for maximum speed. To generate human-readable boilerplate files (for IDE reference or debugging), run Cargo with the `PG_ORM_GEN` environment variable:

```bash
# Linux / macOS
PG_ORM_GEN=1 cargo build

# Windows (PowerShell)
$env:PG_ORM_GEN=1; cargo build; Remove-Item Env:\PG_ORM_GEN
```

This outputs the generated code into `src/pg_mod/tables/` and `src/pg_mod/types/`.

---

## 11. 🤖 LLM Context Prompts

> Copy and paste one of these blocks into ChatGPT, Claude, or Gemini when starting a new session.

<details>
<summary><strong>Standard Context (Recommended)</strong></summary>

```
# Context: Custom Rust PostgreSQL ORM Framework

I am using a custom Rust ORM built on top of `sqlx`. Please follow these exact rules when generating code for database operations:

## 1. Table Definitions
- Use `#[PgTable]` and `#[pgtn = "table_name"]`. Do NOT manually derive `sqlx::FromRow`, `Clone`, or `Debug`.
- `#[pgsql(...)]` constraints: `pk`, `ai`, `unique`, `not_null = false`, `fk = "table.col"`, `index`, `index_type="gin"`, `index_group="group_name"`, `check="val > 0"`.
- Table-level raw SQL: `#[rawsql = "ALTER TABLE {table_name} ENABLE ROW LEVEL SECURITY;"]`.
- Types like `chrono::DateTime`, `sqlx::types::Json`, and `Ltree` are supported automatically. Prefix local custom enums with `self::`.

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
```

</details>

<details>
<summary><strong>Ultra-Condensed Context (&lt; 300 tokens)</strong></summary>

````
# Custom Rust `pg_orm` (sqlx) Context
Macros auto-inject derives (Debug, Clone, sqlx::FromRow/Type, serde, etc.). Do not add manually.

**1. Types:**
`#[PgType] #[pgtype(name="status", public=true)] pub enum Status { Active, #[default] Dead }`

**2. Tables:**
```rust
#[PgTable]
#[pgtn = "users"]
#[rawsql = "ALTER TABLE {table_name} ENABLE ROW LEVEL SECURITY;"]
pub struct User {
    #[pgsql(pk, ai)] pub id: i64,
    #[pgsql(unique, index, index_type="hash")] pub email: String,
    #[pgsql(not_null=false, fk="other.id", index_group="dim_idx")] pub bio: Option<String>,
    #[pgsql(check="amount > 0")] pub amount: Decimal,
    pub tags: sqlx::types::Json<serde_json::Value>,
    pub path: crate::pg_mod::types::ltree::Ltree<String>,
    pub status: self::Status,
}
```
Auto-generates: `InsertUser`, `UpdateUser`, and `column::*` markers.

**3. Queries** (Executors need `(&pool, &mig)`):

Insert:
`User::insert(InsertUser { email: "a".into(), ..Default::default() }).returning(&["*"]).exec(&pool, &mig).await?;`

Select/Join:
`User::find().inner_join_related::<Post>().filter(column::id.eq(1)).all(&pool, &mig).await?;`

Update (uses `SetVal` wrappers):
```rust
let mut u = UpdateUser::default();
u.email = Some("b".into()).into();
User::update(u).filter(column::id.is_in(vec![1])).exec(&pool, &mig).await?;
```

**4. Operators** (`column::col_name.operator(...)`):
- Standard: `.eq()`, `.gt()`, `.like()`, `.is_in()`, `.between()`, `.is_null()`
- JSONB: `.jsonb_contains()`, `.jsonb_has_key()`, `.jsonb_concat()`
- LTREE: `.ltree_ancestor_of()`, `.ltree_descendant_of()`, `.ltree_matches()`
````

</details>

---

<div align="center">

Built on <a href="https://github.com/launchbadge/sqlx">sqlx</a> · Powered by Rust macros

</div>
