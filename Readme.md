Here is the fully updated documentation. I have updated both sections and the GPT context block to reflect that `PgType` and `PgTable` are both **Attribute Macros** (using PascalCase `#[PgType]` and `#[PgTable]`) that automatically inject all their respective standard derives.

---

# `pg_orm` Documentation

A lightning-fast, schema-aware, macro-driven PostgreSQL ORM for Rust, built on top of `sqlx`. It provides compile-time query building, automatic DDL generation, dynamic tenant prefixing, and seamless partition management.

## Table of Contents

1. [Defining Types (Enums)](https://www.google.com/search?q=%231-defining-types-enums)
2. [Defining Tables](https://www.google.com/search?q=%232-defining-tables)
3. [Insertions](https://www.google.com/search?q=%233-insertions)
4. [Selecting & Joining](https://www.google.com/search?q=%234-selecting--joining)
5. [Updates](https://www.google.com/search?q=%235-updates)
6. [Deletions](https://www.google.com/search?q=%236-deletions)
7. [Advanced Filtering (Where Clauses)](https://www.google.com/search?q=%237-advanced-filtering-where-clauses)
8. [Migrations & DDL Generation](https://www.google.com/search?q=%238-migrations--ddl-generation)
9. [🤖 LLM / GPT Context Prompt](https://www.google.com/search?q=%239--llm--gpt-context-prompt)

---

## 1. Defining Types (Enums)

Use the `#[PgType]` attribute macro for custom PostgreSQL Enums or Composite Types.
*✨ **Magic:** The macro automatically injects `#[derive(Debug, Clone, Default, serde::Deserialize, sqlx::Type)]` and the `#[sqlx(type_name = "...")]` mapping into your struct!*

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

## 2. Defining Tables

Use the `#[PgTable]` attribute macro to define tables.
*✨ **Magic:** The macro automatically injects `#[derive(Debug, Clone, sqlx::FromRow)]` into your struct, and auto-qualifies custom types!*

```rust
use pg_orm_derive::PgTable;

#[PgTable]
#[pgtn = "users"] // Base table name
#[partition = "Hash(id)"] // Optional partitioning
pub struct User {
    #[pgsql(pk, ai)] // Primary Key, Auto-Increment
    pub id: i64,

    #[pgsql(unique, index)] // Unique constraint, creates an index
    pub email: String,

    #[pgsql(not_null = false)] // Nullable (Option)
    pub bio: Option<String>,

    pub role: Status, // Custom PgType (auto-imported by the macro!)
}

```

Behind the scenes, this generates:

* `InsertUser` and `UpdateUser` structs (with `Default` derived).
* A `column` module (e.g., `column::id`, `column::email`) for type-safe query building.
* Full DDL generation instructions.

---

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

---

## 4. Selecting & Joining

Use `Table::find()` to start a select query. Use the generated `column::*` markers for type-safe filtering.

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
    // Filter on the joined table's columns:
    .filter_joined::<Post>(post_column::published.eq(true))
    .all(&pool, &migration_state)
    .await?;

```

---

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

---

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

---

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
column::age.not_between(1, 17)

// Text Matching
column::email.like("%@gmail.com".to_string())
column::email.ilike("%admin%".to_string()) // Case insensitive
column::email.regex("^a.*".to_string())    // Regex (Postgres ~)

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

---

## 8. Migrations & DDL Generation

The framework acts as the single source of truth for your schema. `CreateMigration` dynamically resolves foreign key prefixes and generates the full `CREATE TABLE` and `CREATE TYPE` SQL.

```rust
use pg_orm::create_migration::CreateMigration;

let mut migrator = CreateMigration::new(current_migration_state);

// Add Types first
migrator.add_type::<Status>();

// Add Tables
migrator.add_table::<User::Create>();
migrator.add_table::<Post::Create>();

// Generate the massive SQL string
let full_sql_script = migrator.prepare();

// Execute against DB
sqlx::query(&full_sql_script).execute(&pool).await?;

```

---

---

## 9. 🤖 LLM / GPT Context Prompt

*(Copy and paste this section into a new LLM chat to give it instant context on how to write code for this framework).*

```text
# Context: Custom Rust PostgreSQL ORM Framework

I am using a custom Rust ORM built on top of `sqlx`. Please follow these exact rules when generating code for database operations:

## 1. Table Definitions
- Use the `#[PgTable]` attribute macro to define tables. Do NOT manually add `#[derive(Clone, Debug, sqlx::FromRow)]` (the attribute macro auto-injects them).
- Use `#[pgtn = "table_name"]`.
- Use `#[pgsql(...)]` for constraints: `pk`, `ai`, `unique`, `not_null = false`, `fk = "table.col"`, `index`.
- Example:
  ```rust
  #[PgTable]
  #[pgtn = "users"]
  pub struct User {
      #[pgsql(pk, ai)] pub id: i64,
      #[pgsql(unique)] pub email: String,
      pub role: Status, // Custom types are auto-qualified by the macro
  }

```

## 2. Type Definitions (Enums)

* Use the `#[PgType]` attribute macro for Enums. Do NOT manually add `#[derive(Clone, Debug, Default, sqlx::Type)]` or `#[sqlx(type_name="...")]` (the attribute macro auto-injects them based on your `name` arg).
* You MUST provide `#[pgtype(name = "enum_name", public = true)]`.
* Example:

```rust
#[PgType]
#[pgtype(name = "status", public = true)]
pub enum Status { Active, #[default] Dead }

```

## 3. Query Building

* The macro generates `Insert{Model}` and `Update{Model}` structs automatically (e.g., `InsertUser`).
* It generates a `column` module for type-safe filtering (e.g., `column::id`, `column::email`).
* **Filter Operators:** Use `.eq()`, `.gt()`, `.is_null()`, `.is_in(vec![...])`, `.between(low, high)`, `.ilike()`, `.regex()`.
* **Insert:**

```rust
let user = User::insert(InsertUser { email: "a@b.com".to_string(), ..Default::default() })
    .returning(&["*"])
    .exec(&pool, &mig).await?;

```

* **Select:**

```rust
let users = User::find().filter(column::email.eq("a@b.com".to_string())).all(&pool, &mig).await?;

```

* **Update:**

```rust
let mut data = UpdateUser::default();
data.email = Some("new@b.com".to_string()).into(); // Updates use SetVal wrappers
User::update(data).filter(column::id.eq(1)).exec(&pool, &mig).await?;

```

* **Delete:**

```rust
User::delete().filter(column::id.eq(1)).exec(&pool, &mig).await?;

```

## 4. Execution Arguments

* All query executor methods (`.exec()`, `.all()`, `.one()`, `.fetch_one()`, `.fetch_all()`) take TWO arguments: `(&pool, &migration_state)`.
* Never use standard `sqlx::query!` macros for these managed tables. Always use the ORM's builder pattern.
