<div align="center">

# pg_orm

**A lightning-fast, schema-aware, macro-driven PostgreSQL ORM for Rust.**

Built on top of [`sqlx`](https://github.com/launchbadge/sqlx) — compile-time query building, automatic DDL generation, dynamic tenant prefixing, and seamless partition management.

[![Rust](https://img.shields.io/badge/rust-stable-orange.svg)](https://www.rust-lang.org)
[![PostgreSQL](https://img.shields.io/badge/postgres-13%2B-336791.svg)](https://www.postgresql.org)
[![sqlx](https://img.shields.io/badge/built%20on-sqlx-blue.svg)](https://github.com/launchbadge/sqlx)
[![License](https://img.shields.io/badge/license-Proprietary-red.svg)](#license)

</div>

---

## Table of Contents

- [Features](#features)
- [Defining Types (Enums)](#1-defining-types-enums)
- [Defining Tables](#2-defining-tables)
- [Insertions](#3-insertions)
- [Selecting & Joining](#4-selecting--joining)
- [Updates](#5-updates)
- [Deletions](#6-deletions)
- [Advanced Filtering (Where Clauses)](#7-advanced-filtering-where-clauses)
- [Migrations & DDL Generation](#8-migrations--ddl-generation)
- [LLM Context Prompts](#9-llm-context-prompts)
  - [Standard Context](#-standard-llm-context-prompt)
  - [Ultra-Condensed Context](#-ultra-condensed-llm-context--300-tokens)
- [License](#license)

---

## Features

- 🔒 **Compile-time query building** — column and type errors caught before you ship
- 🧬 **Macro-driven schema** — `#[derive(PgTable)]` / `#[derive(PgType)]` auto-generate DDL, DTOs, and column markers
- 🏢 **Multi-tenant aware** — dynamic tenant prefixing baked into the query layer
- 🗂️ **Partition management** — declarative `#[partition = "..."]` support
- 🧩 **Rich operator set** — standard, JSONB, and LTREE operators out of the box
- 🛡️ **Safe deletes by default** — unconditional wipes require explicit opt-in

---

## 1. Defining Types (Enums)

Use the `#[derive(PgType)]` attribute macro for custom PostgreSQL Enums or Composite Types.

> ✨ **Magic:** the macro auto-injects `#[derive(Debug, Clone, Default, serde::Deserialize, sqlx::Type)]` and the `#[sqlx(type_name = "...")]` mapping for you.

```rust
use pg_orm_derive::PgType;

#[derive(PgType)]
#[pgtype(name = "status", public = true)] // Configures DDL generation & sqlx mapping
pub enum Status {
    Active,
    #[default]
    Dead,
}
```

## 2. Defining Tables

Use the `#[derive(PgTable)]` attribute macro to define tables.

> ✨ **Magic:** the macro auto-injects `#[derive(Debug, Clone, sqlx::FromRow)]` and auto-qualifies custom types.

```rust
use pg_orm_derive::PgTable;

#[derive(PgTable)]
#[pgtn = "users"]              // Base table name
#[partition = "hash(id)"]      // Optional partitioning
pub struct User {
    #[pgsql(pk, ai)] // Primary Key, Auto-Increment
    pub id: i64,

    #[pgsql(unique, index, index_type = "hash")] // Unique constraint, HASH index
    pub email: String,

    #[pgsql(not_null = false, index_group = "date_ref", index_type = "gist")]
    pub bio: Option<String>,

    #[pgsql(check = "amount >= 0")] // Multi-column or single column checks
    pub amount: rust_decimal::Decimal,

    pub role: Status, // Custom PgType (auto-imported by the macro!)
}
```

Behind the scenes, this generates:

- `InsertUser` and `UpdateUser` structs (with `Default` derived)
- A column module (e.g. `column::id`, `column::email`) for type-safe query building
- Full DDL generation instructions

## 3. Insertions

The macro generates an `Insert{TableName}` struct. Use it to insert rows.

```rust
// Initialize using the generated Insert struct
let new_user = InsertUser {
    email: "test@example.com".to_string(),
    role: Status::Active,
    bio: Some("Hello World".to_string()),
    ..Default::default() // Skips 'id' since it's auto-increment
};

// Execute and return the inserted row
let user: User = User::insert(new_user)
    .returning(&["*"])
    .exec(&pool, &migration_state)
    .await?;
```

## 4. Selecting & Joining

Use `Table::find()` to start a select query. Use the generated `column::` markers for type-safe filtering.

```rust
// Simple Select
let active_users: Vec<User> = User::find()
    .filter(column::role.eq(Status::Active))
    .all(&pool, &migration_state)
    .await?;

// Select One
let single_user: Option<User> = User::find()
    .filter(column::id.eq(5))
    .one(&pool, &migration_state)
    .await?;

// Joins
let users_with_posts = User::find()
    .inner_join_related::<Post>() // Uses fk_list() relationships automatically
    .filter(column::role.eq(Status::Active))
    .filter_joined::<Post>(post_column::published.eq(true)) // Filter on joined table
    .all(&pool, &migration_state)
    .await?;
```

## 5. Updates

Updates use the generated `Update{TableName}` struct. Fields are wrapped in `Option`/`SetVal` behind the scenes, so only the fields you explicitly set are updated.

```rust
let mut update_data = UpdateUser::default();
update_data.bio = Some("Updated Bio!".to_string()).into();

// Execute and get the updated row back
let updated_user: User = User::update(update_data)
    .filter(column::id.eq(5))
    .returning(&["*"])
    .fetch_one(&pool, &migration_state)
    .await?;
```

## 6. Deletions

By default, deletions require a `.filter()` to prevent accidental table wipes.

```rust
// Delete and get rows affected
let deleted_count = User::delete()
    .filter(column::id.eq(5))
    .exec(&pool, &migration_state)
    .await?;

// Delete and return a specific column (e.g. IDs of deleted rows)
let deleted_ids: Vec<(i64,)> = User::delete()
    .filter(column::role.eq(Status::Dead))
    .returning(&["id"])
    .fetch_all(&pool, &migration_state)
    .await?;

// Unconditional wipe (requires explicit opt-in)
User::delete().allow_unconditional().exec(&pool, &migration_state).await?;
```

## 7. Advanced Filtering (Where Clauses)

All columns implement `ColumnTrait`, granting access to a rich set of SQL operators:

```rust
// Standard
column::age.eq(30)
column::age.gt(18)
column::age.lte(65)

// Null checks
column::bio.is_null()
column::bio.is_not_null()

// Arrays / Sets
column::id.is_in(vec![1, 2, 3])
column::id.not_in(vec![4, 5, 6])

// Ranges
column::age.between(18, 35)

// Text & Pattern Matching
column::email.like("%@gmail.com".to_string())
column::email.ilike("%admin%".to_string())   // Case insensitive
column::email.regex("^a.*".to_string())      // Regex (Postgres ~)

// JSONB Operators
column::tags.jsonb_contains(json_value)
column::tags.jsonb_has_key("is_admin".to_string())

// LTREE Operators
column::path.ltree_descendant_of("Top.Science".to_string())
```

**Complex AND/OR Logic:**

```rust
use pg_orm::Condition;

// (role = 'Active' OR age > 18) AND bio IS NOT NULL
let query = User::find()
    .filter(
        Condition::any()
            .add(column::role.eq(Status::Active))
            .add(column::age.gt(18))
    )
    .filter(column::bio.is_not_null());
```

## 8. Migrations & DDL Generation

The framework acts as the single source of truth for your schema. `CreateMigration` dynamically resolves foreign key prefixes and generates the full `CREATE TABLE` and `CREATE TYPE` SQL.

```rust
use pg_orm::create_migration::CreateMigration;

let mut migrator = CreateMigration::new(current_migration_state);

// Add Types first
migrator.add_type::<Status>();

// Add Tables
migrator.add_table::<User>(Create::Yes);
migrator.add_table::<Post>(Create::Yes);

// Generate the massive SQL string
let full_sql_script = migrator.prepare();

// Execute against DB
sqlx::query(&full_sql_script).execute(&pool).await?;
```

---

## 9. LLM Context Prompts

Copy either section below into a new LLM chat to give it instant context on how to write code for this framework.

### 🤖 Standard LLM Context Prompt

```
Context: Custom Rust PostgreSQL ORM Framework
I am using a custom Rust ORM built on top of sqlx. Please follow these exact rules when generating code for database operations:

1. Table Definitions
Use the #[derive(PgTable)] attribute macro to define tables. Do NOT manually add #[derive(Clone, Debug, sqlx::FromRow)] (the attribute macro auto-injects them).
Use #[pgtn = "table_name"].
Use #[pgsql(...)] for constraints: pk, ai, unique, not_null = false, fk = "table.col", index, index_type="gin", check="val > 0".

Example:
#[derive(PgTable)]
#[pgtn = "users"]
pub struct User {
    #[pgsql(pk, ai)] pub id: i64,
    #[pgsql(unique)] pub email: String,
    pub role: Status, // Custom types are auto-qualified by the macro
}

2. Type Definitions (Enums)
Use the #[derive(PgType)] attribute macro for Enums. Do NOT manually add #[derive(Clone, Debug, Default, sqlx::Type)] or #[sqlx(type_name="...")] (the attribute macro auto-injects them based on your name arg).
You MUST provide #[pgtype(name = "enum_name", public = true)].

Example:
#[derive(PgType)]
#[pgtype(name = "status", public = true)]
pub enum Status { Active, #[default] Dead }

3. Query Building
The macro generates Insert{Model} and Update{Model} structs automatically (e.g., InsertUser).
It generates a column module for type-safe filtering (e.g., column::id, column::email).
Filter Operators: Use .eq(), .gt(), .is_null(), .is_in(vec![...]), .between(low, high), .ilike(), .regex(), .jsonb_contains(), .ltree_descendant_of().

Insert:
let user = User::insert(InsertUser { email: "a@b.com".to_string(), ..Default::default() })
    .returning(&["*"]).exec(&pool, &mig).await?;

Select:
let users = User::find().filter(column::email.eq("a@b.com".to_string())).all(&pool, &mig).await?;

Update:
let mut data = UpdateUser::default();
data.email = Some("new@b.com".to_string()).into(); // Updates use SetVal wrappers
User::update(data).filter(column::id.eq(1)).exec(&pool, &mig).await?;

Delete:
User::delete().filter(column::id.eq(1)).exec(&pool, &mig).await?;

4. Execution Arguments
All query executor methods (.exec(), .all(), .one(), .fetch_one(), .fetch_all()) take TWO arguments: (&pool, &migration_state).
Never use standard sqlx::query! macros for these managed tables. Always use the ORM's builder pattern.
```

### ⚡ Ultra-Condensed LLM Context (< 300 Tokens)

*(Use this if you have strict context limits.)*

````
# Custom Rust `pg_orm` (sqlx) Context
Macros auto-inject derives (Debug, Clone, sqlx::FromRow/Type, etc.). Do not add manually.

**1. Types:**
`#[derive(PgType)] #[pgtype(name="status", public=true)] pub enum Status { Active, #[default] Dead }`

**2. Tables:**
```rust
#[derive(PgTable)]
#[pgtn = "users"]
pub struct User {
    #[pgsql(pk, ai)] pub id: i64,
    #[pgsql(unique, index, index_type="hash")] pub email: String,
    #[pgsql(not_null=false, fk="other.id", index_group="dim_idx")] pub bio: Option<String>,
    #[pgsql(check="amount > 0")] pub amount: Decimal,
    pub tags: sqlx::types::Json<serde_json::Value>,
    pub path: crate::pg_mod::types::ltree::Ltree<String>,
}
```
Auto-generates: InsertUser, UpdateUser, and column::* markers.

**3. Queries** (Executors need `(&pool, &mig)`):

Insert:
`User::insert(InsertUser { email: "a".into(), ..Default::default() }).returning(&["*"]).exec(&pool, &mig).await?;`

Select/Join:
`User::find().inner_join_related::<Post>().filter(column::id.eq(1)).all(&pool, &mig).await?;`

Update (Uses SetVal wrappers):
```rust
let mut u = UpdateUser::default();
u.email = Some("b".into()).into();
User::update(u).filter(column::id.is_in(vec![1])).exec(&pool, &mig).await?;
```

Delete:
`User::delete().filter(column::bio.is_not_null()).exec(&pool, &mig).await?;`

**4. Operators** (`column::col_name.operator(...)`):
- Standard: `.eq()`, `.gt()`, `.like()`, `.ilike()`, `.is_in()`, `.between()`, `.is_null()`, `.regex()`
- JSONB: `.jsonb_contains()`, `.jsonb_has_key()`, `.jsonb_concat()` (use for updates to append)
- LTREE: `.ltree_ancestor_of()`, `.ltree_descendant_of()`, `.ltree_matches()`
````

---

## License

Proprietary. All rights reserved — no license is granted for use, copying, modification, or distribution without prior written permission.
