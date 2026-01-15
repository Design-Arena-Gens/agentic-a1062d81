use anyhow::Result;
use sqlx::{SqlitePool, sqlite::SqlitePoolOptions};
use crate::executor::Position;

pub struct Database {
    pool: SqlitePool,
}

impl Database {
    pub async fn new(database_url: &str) -> Result<Self> {
        let pool = SqlitePoolOptions::new()
            .max_connections(5)
            .connect(database_url)
            .await?;

        sqlx::query(
            r#"
            CREATE TABLE IF NOT EXISTS positions (
                id TEXT PRIMARY KEY,
                token_address TEXT NOT NULL,
                symbol TEXT NOT NULL,
                entry_price REAL NOT NULL,
                current_price REAL NOT NULL,
                amount REAL NOT NULL,
                entry_time INTEGER NOT NULL,
                exit_time INTEGER,
                pnl_percent REAL NOT NULL,
                tx_hash TEXT NOT NULL,
                status TEXT NOT NULL
            )
            "#,
        )
        .execute(&pool)
        .await?;

        sqlx::query(
            r#"
            CREATE TABLE IF NOT EXISTS signals (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                token_address TEXT NOT NULL,
                symbol TEXT NOT NULL,
                score REAL NOT NULL,
                timestamp INTEGER NOT NULL,
                action TEXT NOT NULL
            )
            "#,
        )
        .execute(&pool)
        .await?;

        Ok(Database { pool })
    }

    pub async fn save_position(&self, position: &Position) -> Result<()> {
        sqlx::query(
            r#"
            INSERT INTO positions (id, token_address, symbol, entry_price, current_price, amount, entry_time, pnl_percent, tx_hash, status)
            VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
            "#,
        )
        .bind(&position.id)
        .bind(&position.token_address)
        .bind(&position.symbol)
        .bind(position.entry_price)
        .bind(position.current_price)
        .bind(position.amount)
        .bind(position.entry_time)
        .bind(position.pnl_percent)
        .bind(&position.tx_hash)
        .bind("OPEN")
        .execute(&self.pool)
        .await?;

        Ok(())
    }

    pub async fn update_position_closed(&self, position: &Position) -> Result<()> {
        sqlx::query(
            r#"
            UPDATE positions
            SET current_price = ?, pnl_percent = ?, exit_time = ?, status = ?
            WHERE id = ?
            "#,
        )
        .bind(position.current_price)
        .bind(position.pnl_percent)
        .bind(chrono::Utc::now().timestamp())
        .bind("CLOSED")
        .bind(&position.id)
        .execute(&self.pool)
        .await?;

        Ok(())
    }
}
