//! SQLiteに注文・在庫・配送の状態を保存するアダプター。

use crate::{DomainResult, RepositoryError, Shop, ShopRepository};
use rusqlite::{Connection, TransactionBehavior};
use std::{
    path::{Path, PathBuf},
    time::Duration,
};

#[derive(Clone)]
pub struct SqliteShopRepository {
    path: PathBuf,
}

#[derive(Debug)]
pub enum StoreError {
    Sqlite(rusqlite::Error),
    Snapshot(serde_json::Error),
}

impl From<rusqlite::Error> for StoreError {
    fn from(error: rusqlite::Error) -> Self {
        Self::Sqlite(error)
    }
}

impl From<serde_json::Error> for StoreError {
    fn from(error: serde_json::Error) -> Self {
        Self::Snapshot(error)
    }
}

impl SqliteShopRepository {
    pub fn open(path: impl AsRef<Path>, initial: &Shop) -> Result<Self, StoreError> {
        let repository = Self {
            path: path.as_ref().to_owned(),
        };
        let db = repository.connection()?;
        db.execute_batch(
            "CREATE TABLE IF NOT EXISTS shop_state (
                singleton INTEGER PRIMARY KEY CHECK (singleton = 1),
                snapshot TEXT NOT NULL
            );",
        )?;
        db.execute(
            "INSERT OR IGNORE INTO shop_state VALUES (1, ?1)",
            [serde_json::to_string(initial)?],
        )?;
        Ok(repository)
    }

    fn connection(&self) -> Result<Connection, StoreError> {
        let db = Connection::open(&self.path)?;
        db.busy_timeout(Duration::from_secs(5))?;
        Ok(db)
    }
}

impl SqliteShopRepository {
    fn transact_inner<T>(
        &self,
        change: impl FnOnce(&mut Shop) -> DomainResult<T>,
    ) -> Result<DomainResult<T>, StoreError> {
        let mut db = self.connection()?;
        // 読み込みより先に書き込み権を確保し、別接続による在庫の二重確保を防ぐ。
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let before: String = tx.query_row(
            "SELECT snapshot FROM shop_state WHERE singleton = 1",
            [],
            |row| row.get(0),
        )?;
        let mut shop: Shop = serde_json::from_str(&before)?;
        let result = change(&mut shop);
        // 注文が拒否されても、先に行った期限切れの仮押さえ解放は保存する。
        let after = serde_json::to_string(&shop)?;
        if after != before {
            tx.execute(
                "UPDATE shop_state SET snapshot = ?1 WHERE singleton = 1",
                [after],
            )?;
        }
        tx.commit()?;
        Ok(result)
    }
}

impl ShopRepository for SqliteShopRepository {
    fn transact<T>(
        &self,
        change: impl FnOnce(&mut Shop) -> DomainResult<T>,
    ) -> Result<DomainResult<T>, RepositoryError> {
        self.transact_inner(change).map_err(|error| match error {
            StoreError::Sqlite(rusqlite::Error::SqliteFailure(code, _))
                if matches!(
                    code.code,
                    rusqlite::ErrorCode::DatabaseBusy | rusqlite::ErrorCode::DatabaseLocked
                ) =>
            {
                RepositoryError::Unavailable
            }
            error => {
                eprintln!("Repository failure: {error:?}");
                RepositoryError::Failed
            }
        })
    }
}
