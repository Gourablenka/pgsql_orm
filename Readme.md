<div align="center">

# 🚀 `pg_orm` Technical Documentation

**A lightning-fast, schema-aware, macro-driven PostgreSQL ORM for Rust — built on top of `sqlx`.**

[![Rust](https://img.shields.io/badge/Rust-macro--driven-CE422B?logo=rust&logoColor=white)](#)
[![sqlx](https://img.shields.io/badge/built%20on-sqlx-4E9BCD)](#)
[![PostgreSQL](https://img.shields.io/badge/PostgreSQL-JSONB%20%7C%20LTREE-336791?logo=postgresql&logoColor=white)](#)
[![Compile-time](https://img.shields.io/badge/queries-compile--time%20safe-brightgreen)](#)

</div>

---

## 📑 Table of Contents

| Section | Description |
| :--- | :--- |
| **1. [Workspace Architecture](#1--workspace-architecture)** | Overview of crates inside the workspace |
| **2. [Core Types & Functions](#2--core-types--functions)** | `DbState`, connection handling, task-local states |
| **3. [Defining Enums & Types](#3--defining-enums--types)** | Custom PostgreSQL enum and composite type declarations |
| **4. [Defining Tables](#4--defining-tables)** | Struct-to-table mappings, columns, constraints, and indexes |
| **5. [Query Builders & CRUD Operations](#5--query-builders--crud-operations)** | Inserts, selections, joins, updates, and deletes |
| **6. [Migrations & DDL Generation](#6--migrations--ddl-generation)** | Schema and table migration builder |

---

## 1. 📂 Workspace Architecture

The workspace is structured into the following modular crates:

- **`pg_orm`**: Core runtime library providing query builders, connection pooling, context management, migration builders, and type wrappers.
- **`pg_orm_derive`**: Procedural macro crate (`#[PgTable]`, `#[PgType]`, `FromRRow`) for auto-generating table models, column constants, insert/update structs, and DDL builders.
- **`pg_orm_codegen`**: Internal code generation helper supporting macro expansion and feature-gated file outputs (`gen-files`).
- **`test_orm`**: Comprehensive integration test suite validating end-to-end ORM capabilities.

---

## 2. ⚙️ Core Types & Functions

### `DbState`
Manages the application database execution state, holding connection pools and migration rules.

| Method | Parameters | Return Value | Description |
| :--- | :--- | :--- | :--- |
| `get_connection` | `&self` | `Result<PoolConnection<Postgres>, Error>` | Acquires a connection from the pool and sets the `search_path` to the active schema and `public`. |
| `get_migration` | `&self` | `Migration` | Retrieves a clone of the underlying migration configuration. |

---

### `CURRENT_PGDB_STATE`
A Tokio task-local variable storing the active `DbState` for the current asynchronous execution context.

| Function | Parameters | Return Value | Description |
| :--- | :--- | :--- | :--- |
| `get_current_db_state` | *None* | `Arc<DbState>` | Fetches the current `DbState` from task-local storage. Panics if not scoped. |

---

## 3. 🏷️ Defining Enums & Types

Use the `#[PgType]` attribute macro to declare custom PostgreSQL Enums or Composite types.

### Macro: `#[PgType]`
- **Attributes**: `#[pgtype(name = "enum_name", public = true, rawsql = "CUSTOM SQL;")]`
- **Injected Traits**: `Debug`, `Clone`, `Default`, `serde::Serialize`, `serde::Deserialize`, `sqlx::Type`.
- **Custom DDL / Bypassing Default DDL**: You can use `rawsql = "..."` (supporting `{type_name}` placeholder) to inject custom type definitions or extension creation statements.

#### Usage Example
```rust
use pg_orm_derive::PgType;

#[PgType]
#[pgtype(name = "status", public = true)]
pub enum Status {
    Active,
    #[default]
    Inactive,
}

// Example wrapping an extension type (e.g. citext) with custom raw DDL:
#[PgType]
#[pgtype(name = "citext", rawsql = "CREATE EXTENSION IF NOT EXISTS citext;")]
pub struct CiText(pub String);
```
```

---

## 4. 🧱 Defining Tables

Use the `#[PgTable]` attribute macro on Rust structs to map them to PostgreSQL tables.

### Attributes Reference
- **Table-level**: `#[pgtn = "table_name"]`, `#[partition = "Hash(col)"]`, `#[rawsql = "..."]`
- **Column-level `#[pgsql(...)]`**: `pk`, `ai`, `ai_start = 1000`, `unique`, `unique_group = "name"`, `not_null = false`, `immutable`, `check = "expr"`, `default = "val"`, `fk = "table.col"`, `index`, `index_type = "gin"`, `index_group = "name"`.

#### Usage Example
```rust
use pg_orm_derive::PgTable;

#[PgTable]
#[pgtn = "account"]
pub struct Account {
    #[pgsql(pk, ai)]
    pub account_id: i64,

    #[pgsql(unique, type = "VARCHAR(30)", not_null = true)]
    pub name: String,

    pub status: Status,

    #[pgsql(not_null = false, fk = "self.account_id", index)]
    pub parent_id: Option<i64>,
}
```

---

## 5. 🔍 Query Builders & CRUD Operations

### 1. Insertions (`Table::insert`, `Table::insert_many`)

| Method | Parameters | Return Value | Description |
| :--- | :--- | :--- | :--- |
| `insert` | `data: Self::Insert` | `Insert<Self>` | Initializes an insert query for a single row. |
| `insert_many` | `data: Vec<Self::Insert>` | `Insert<Self>` | Initializes a bulk insert query for multiple rows. |

**Example:**
```rust
let new_account = InsertAccount {
    name: "Revenue".to_string(),
    status: Status::Active,
    ..Default::default()
};

let account: Account = Account::insert(new_account)
    .returning(&["*"])
    .exec(&pool, &migration_state)
    .await?;
```

---

### 2. Selections & Joins (`Table::find`)

| Method | Parameters | Return Value | Description |
| :--- | :--- | :--- | :--- |
| `find` | *None* | `Select<Self>` | Initializes a select query builder for the table. |
| `filter` | `expr: impl Into<Condition<T>>` | `Self` | Adds a filter condition on the primary table columns. |
| `inner_join_related` | *None* | `Result<Self, QueryBuildError>` | Automatically joins a related table via defined foreign keys. |
| `all` | `executor: E, mig: &Migration` | `Result<Vec<T>, Error>` | Executes the select query and fetches all matching records. |

**Example:**
```rust
let active_accounts = Account::find()
    .filter(Account::status.eq(Status::Active))
    .all(&pool, &migration_state)
    .await?;
```

---

### 3. Updates (`Table::update`)

| Method | Parameters | Return Value | Description |
| :--- | :--- | :--- | :--- |
| `update` | `data: Self::Update` | `Update<Self>` | Initializes an update query using `SetVal` wrappers. |

**Example:**
```rust
let mut update_data = UpdateAccount::default();
update_data.status = Some(Status::Inactive).into();

Account::update(update_data)
    .filter(Account::account_id.eq(5))
    .exec(&pool, &migration_state)
    .await?;
```

---

### 4. Deletions (`Table::delete`)

| Method | Parameters | Return Value | Description |
| :--- | :--- | :--- | :--- |
| `delete` | *None* | `Delete<Self>` | Initializes a delete query builder. Requires filters or explicit opt-in. |

**Example:**
```rust
Account::delete()
    .filter(Account::account_id.eq(5))
    .exec(&pool, &migration_state)
    .await?;
```

---

## 6. 🛠️ Migrations & DDL Generation

### `CreateMigration`
Acts as the central builder for generating complete database DDL scripts (tables, enums, constraints, indexes, and custom raw SQL).

| Method | Parameters | Return Value | Description |
| :--- | :--- | :--- | :--- |
| `new` | `migration: Migration` | `CreateMigration` | Initializes a new migration builder instance. |
| `add_type` | `&mut self` | *None* | Registers a custom `PgType` enum/composite type into the DDL script. |
| `add_table` | `&mut self` | *None* | Registers a table create trait (`Table::Create`) into the DDL script. |
| `prepare` | `&self` | `String` | Generates and returns the complete SQL DDL migration script. |

**Example:**
```rust
use pg_orm::create_migration::CreateMigration;

let mut migrator = CreateMigration::new(current_migration_state);
migrator.add_type::<Status>();
migrator.add_table::<Account::Create>();

let sql_script = migrator.prepare();
sqlx::query(&sql_script).execute(&pool).await?;
```

---

<div align="center">

Built for high-performance, multi-tenant Rust applications on PostgreSQL 🐘

</div>
