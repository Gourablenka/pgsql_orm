use dashmap::DashMap;
use sqlx::postgres::PgPoolOptions;
use sqlx::{Error, PgConnection, PgPool};
use std::sync::{Arc, LazyLock};

/// Database connection credentials
#[derive(Debug, Clone)]
pub struct ConnCred {
    db_name: String,
    domain: String,
    port: u16,
    user: String,
    pass: String,
}

impl ConnCred {
    pub fn new(db_name: String, domain: String, port: u16, user: String, pass: String) -> Self {
        Self {
            db_name,
            domain,
            port,
            user,
            pass,
        }
    }

    pub fn get_id(&self) -> String {
        self.db_name.clone()
    }

    pub fn build_url(&self) -> String {
        format!(
            "postgres://{}:{}@{}:{}/{}",
            self.user, self.pass, self.domain, self.port, self.db_name
        )
    }

    pub async fn connect(&self, max_connections: u32) -> Result<PgPool, Error> {
        PgPoolOptions::new()
            .max_connections(max_connections)
            .after_release(|conn: &mut PgConnection, _meta| {
                Box::pin(async move {
                    // reset to default; RESET is a keyword-only stmt, no bind needed
                    sqlx::query("RESET search_path").execute(&mut *conn).await?;
                    Ok(true) // true = return conn to pool, false = drop it
                })
            })
            .connect(&self.build_url())
            .await
    }
}

/// Unified connection manager
#[derive(Clone)]
pub struct PgConnectionManager {
    creds: DashMap<String, ConnCred>,
    pools: DashMap<String, Arc<PgPool>>,
}

impl PgConnectionManager {
    pub fn new() -> Self {
        Self {
            creds: DashMap::new(),
            pools: DashMap::new(),
        }
    }

    pub fn add_cred(&self, cred: ConnCred) {
        self.creds.insert(cred.get_id(), cred);
    }

    pub fn add_creds<I>(&self, creds: I)
    where
        I: IntoIterator<Item = ConnCred>,
    {
        for cred in creds {
            self.creds.insert(cred.get_id(), cred);
        }
    }

    pub async fn get_or_connect(&self, dbid: &str, max_connections: u32) -> Option<Arc<PgPool>> {
        if let Some(pool) = self.pools.get(dbid) {
            return Some(Arc::clone(&pool));
        }
        if let Some(cred) = self.creds.get(dbid) {
            match cred.connect(max_connections).await {
                Ok(pool) => {
                    let arc_pool = Arc::new(pool);
                    self.pools.insert(dbid.to_string(), Arc::clone(&arc_pool));
                    Some(arc_pool)
                }
                Err(e) => {
                    eprintln!("Failed to connect to {}: {:?}", dbid, e);
                    None
                }
            }
        } else {
            None
        }
    }

    pub async fn check_pool(&self, dbid: &str) -> bool {
        if let Some(pool) = self.pools.get(dbid) {
            match sqlx::query("SELECT 1").execute(pool.as_ref()).await {
                Ok(_) => true,
                Err(e) => {
                    eprintln!("Connection check failed for {}: {:?}", dbid, e);
                    false
                }
            }
        } else {
            false
        }
    }

    /// Drop and reconnect a single pool
    pub async fn drop_and_reconnect(&self, dbid: &str, max_connections: u32) -> bool {
        self.pools.remove(dbid);
        if let Some(cred) = self.creds.get(dbid) {
            match cred.connect(max_connections).await {
                Ok(pool) => {
                    self.pools.insert(dbid.to_string(), Arc::new(pool));
                    println!("Reconnected pool for {}", dbid);
                    true
                }
                Err(e) => {
                    eprintln!("Failed to reconnect {}: {:?}", dbid, e);
                    false
                }
            }
        } else {
            eprintln!("No credentials found for {}", dbid);
            false
        }
    }

    /// Drop all pools and reconnect them
    pub async fn drop_and_reconnect_all(&self, max_connections: u32) {
        self.pools.clear();
        for entry in self.creds.iter() {
            let dbid = entry.key().clone();
            let cred = entry.value().clone();
            match cred.connect(max_connections).await {
                Ok(pool) => {
                    self.pools.insert(dbid.clone(), Arc::new(pool));
                    println!("Reconnected pool for {}", dbid);
                }
                Err(e) => {
                    eprintln!("Failed to reconnect {}: {:?}", dbid, e);
                }
            }
        }
    }
    pub fn clear(&self) {
        self.pools.clear();
        self.creds.clear();
    }
}

/// Global singleton manager
pub static GLOBAL_PGBD_MANAGER: LazyLock<PgConnectionManager> =
    LazyLock::new(PgConnectionManager::new);

//////////////////////////////////////////////////////
/// TEST
//////////////////////////////////////////////////////
///
///

#[tokio::test]
async fn test_GLOBAL_PGBD_MANAGER() {
    // Add credentials globally
    GLOBAL_PGBD_MANAGER.add_creds(vec![
        ConnCred::new(
            "ondx_erp".to_string(),
            "localhost".to_string(),
            5432,
            "ondx_ac".to_string(),
            "9861".to_string(),
        ),
        ConnCred::new(
            "ondx_test".to_string(),
            "localhost".to_string(),
            5432,
            "ondx_ac".to_string(),
            "9861".to_string(),
        ),
    ]);

    // Lazy connect
    if let Some(pool) = GLOBAL_PGBD_MANAGER.get_or_connect("ondx_test", 8).await {
        println!(
            "Connected to ondx_test, healthy: {}",
            GLOBAL_PGBD_MANAGER.check_pool("ondx_test").await
        );
    }

    // Drop and reconnect single
    GLOBAL_PGBD_MANAGER.drop_and_reconnect("ondx_test", 8).await;

    // Drop and reconnect all
    GLOBAL_PGBD_MANAGER.drop_and_reconnect_all(8).await;

    assert!(GLOBAL_PGBD_MANAGER.check_pool("ondx_erp").await);
    assert!(GLOBAL_PGBD_MANAGER.check_pool("ondx_test").await);
    GLOBAL_PGBD_MANAGER.clear();
    multi_task_test().await;
}

async fn multi_task_test() {
    GLOBAL_PGBD_MANAGER.add_creds(vec![
        ConnCred::new(
            "ondx_erp".to_string(),
            "localhost".to_string(),
            5432,
            "ondx_ac".to_string(),
            "9861".to_string(),
        ),
        ConnCred::new(
            "ondx_test".to_string(),
            "localhost".to_string(),
            5432,
            "ondx_ac".to_string(),
            "9861".to_string(),
        ),
        ConnCred::new(
            "ofbiztenant".to_string(),
            "localhost".to_string(),
            5432,
            "ondx_ac".to_string(),
            "9861".to_string(),
        ),
    ]);

    let t1 = tokio::spawn(async {
        GLOBAL_PGBD_MANAGER.get_or_connect("ondx_erp", 8).await;
        GLOBAL_PGBD_MANAGER.check_pool("ondx_erp").await
    });

    let t2 = tokio::spawn(async {
        GLOBAL_PGBD_MANAGER.get_or_connect("ondx_test", 8).await;
        GLOBAL_PGBD_MANAGER.check_pool("ondx_test").await
    });

    let t3 = tokio::spawn(async {
        GLOBAL_PGBD_MANAGER.get_or_connect("ofbiztenant", 8).await;
        GLOBAL_PGBD_MANAGER.check_pool("ofbiztenant").await
    });

    let (r1, r2, r3) = tokio::join!(t1, t2, t3);

    println!("ondx_erp healthy: {:?}", r1.unwrap());
    println!("ondx_test healthy: {:?}", r2.unwrap());
    println!("ofbiztenant healthy: {:?}", r3.unwrap());
}
