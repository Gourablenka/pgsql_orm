Here is the comprehensive AI context prompt for your `pg_orm` framework. You can paste this directly into any LLM (ChatGPT, Claude, Gemini) when starting a new session to ensure it writes perfectly compatible, compile-ready code for your custom architecture.

---

```markdown
# Context: Custom Rust PostgreSQL ORM Framework (`pg_orm`)

I am using a custom, macro-driven Rust ORM built on top of `sqlx`. It handles automatic DDL generation, dynamic schema prefixing, partitioned tables, and compile-time query building. 

**CRITICAL RULE:** Do NOT manually derive standard database traits (`Clone`, `Debug`, `sqlx::FromRow`, `sqlx::Type`, etc.) on tables or enums. The custom attribute macros (`#[PgTable]` and `#[PgType]`) auto-inject these into the AST.

## 1. Defining Types (Enums)
Use the `#[PgType]` attribute macro. It auto-injects `#[derive(Debug, Clone, Default, serde::Deserialize, sqlx::Type)]` and `#[sqlx(type_name="...")]`.
*   Requires `#[pgtype(name = "...", public = true/false)]`.
```rust
use pg_orm_derive::PgType;

#[PgType]
#[pgtype(name = "status", public = true)]
pub enum Status { Active, #[default] Dead }

```

## 2. Defining Tables

Use the `#[PgTable]` attribute macro. It auto-injects `#[derive(Debug, Clone, sqlx::FromRow)]`.

* **Table Name:** `#[pgtn = "table_name"]`
* **Partitioning (Optional):** `#[partition = "Hash(id)"]`, `Range(date)`, or `List(category)`
* **Column Constraints (`#[pgsql(...)]`):**
* `pk` (Primary Key), `ai` (Auto-Increment / Identity), `ai_start = 1000`
* `unique`, `not_null = false` (Use with `Option<T>`), `immutable` (Excludes from Updates)
* `index`, `index_group = "group_name"`
* `fk = "table_name.col_name"` (Foreign Key)
* `type = "VARCHAR(50)"` (Explicit SQL cast)
* `check = "debit >= 0 AND credit >= 0"` (Multi-column row-level checks are placed on individual fields)



```rust
use pg_orm_derive::PgTable;

#[PgTable]
#[pgtn = "journal_lines"]
pub struct JournalLine {
    #[pgsql(pk, ai)] pub id: i64,
    #[pgsql(fk = "users.id", index)] pub user_id: i64,
    #[pgsql(unique, not_null = false)] pub receipt_id: Option<String>,
    #[pgsql(check = "amount >= 0")] pub amount: rust_decimal::Decimal,
    pub status: Status, // Custom types are auto-qualified seamlessly
}

```

## 3. Auto-Generated Boilerplate

For a table named `User`, the macro generates:

1. `InsertUser`: A struct containing all fields EXCEPT `#[pgsql(ai)]`.
2. `UpdateUser`: A struct containing all fields EXCEPT `#[pgsql(ai)]` and `#[pgsql(immutable)]`. Fields use internal `SetVal` logic (assign via `Some(val).into()`).
3. `column::*`: A module containing column identifiers (e.g., `column::id`, `column::email`) used for query building.

## 4. Query Building & Execution

All executors (`.exec()`, `.all()`, `.one()`, `.fetch_one()`, `.fetch_all()`) take two arguments: `(&pool, &migration_state)`.

### Insert

```rust
let new_line = InsertJournalLine {
    user_id: 1,
    amount: Decimal::new(100, 0),
    ..Default::default()
};
// Use .returning(&["*"]) to map back to the main struct
let line: JournalLine = JournalLine::insert(new_line)
    .returning(&["*"])
    .exec(&pool, &mig).await?;

```

### Select & Join

```rust
// Simple Select
let lines = JournalLine::find()
    .filter(column::amount.gt(Decimal::ZERO))
    .all(&pool, &mig).await?;

// Joins (Automatic ON clause via fk_list)
let user_lines = JournalLine::find()
    .inner_join_related::<User>()
    .filter_joined::<User>(user_column::status.eq(Status::Active))
    .filter(column::amount.between(10, 100))
    .all(&pool, &mig).await?;

```

### Update

```rust
let mut data = UpdateJournalLine::default();
data.status = Some(Status::Dead).into();

let updated = JournalLine::update(data)
    .filter(column::id.eq(5))
    .returning(&["id", "status"])
    .fetch_one(&pool, &mig).await?; // Or .exec() for rows_affected

```

### Delete

Deletions require `.filter()` by default. Use `.allow_unconditional()` to bypass.

```rust
let deleted_ids: Vec<(i64,)> = JournalLine::delete()
    .filter(column::status.eq(Status::Dead))
    .returning(&["id"])
    .fetch_all(&pool, &mig).await?;

```

## 5. Advanced Filtering (Where Clauses)

Use generated `column::col_name` with `ColumnTrait` methods:

* **Standard:** `.eq(val)`, `.ne(val)`, `.gt(val)`, `.gte(val)`, `.lt(val)`, `.lte(val)`
* **Nulls:** `.is_null()`, `.is_not_null()`
* **Sets/Ranges:** `.is_in(vec)`, `.not_in(vec)`, `.between(low, high)`, `.not_between(low, high)`
* **Text/Pattern:** `.like(pat)`, `.not_like(pat)`, `.ilike(pat)`, `.not_ilike(pat)`
* **Regex (Postgres):** `.regex(pat)` (`~`), `.iregex(pat)` (`~*`), `.not_regex(pat)` (`!~`), `.not_iregex(pat)` (`!~*`)
* **Joins:** `.eq_col(other_column)`

**Complex AND/OR Trees:**

```rust
use pg_orm::Condition;
// (status = 'Active' OR amount > 1000) AND receipt_id IS NOT NULL
let cond = Condition::all()
    .add_condition(
        Condition::any()
            .add(column::status.eq(Status::Active))
            .add(column::amount.gt(1000))
    )
    .add(column::receipt_id.is_not_null());

JournalLine::find().filter(cond).all(&pool, &mig).await?;

```

## 6. DDL & Migrations Orchestration

```rust
let mut migrator = CreateMigration::new(migration_state);
migrator.add_type::<Status>(); // Add PgTypes first
migrator.add_table::<User::Create>(); // Add tables via T::Create
migrator.add_table::<JournalLine::Create>();

let sql_script = migrator.prepare(); // Generates all DDL, handling FK prefixes automatically
sqlx::query(&sql_script).execute(&pool).await?;

```

```

```