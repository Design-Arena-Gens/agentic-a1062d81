mod config;
mod scanner;
mod analyzer;
mod executor;
mod safety;
mod database;
mod metrics;
mod api;
mod dex;
mod wallet;
mod signals;

use anyhow::Result;
use tracing::{info, error};
use tracing_subscriber;
use std::sync::Arc;
use tokio::sync::RwLock;
use parking_lot::Mutex as ParkingMutex;

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .with_target(false)
        .init();

    info!("🚀 Starting Memecoin Trading Bot v1.0.0");

    let config = config::Config::from_env()?;
    info!("✅ Configuration loaded");

    let db = database::Database::new(&config.database_url).await?;
    info!("✅ Database initialized");

    let scanner = Arc::new(scanner::Scanner::new(config.clone()));
    let analyzer = Arc::new(analyzer::Analyzer::new(config.clone()));
    let safety_checker = Arc::new(safety::SafetyChecker::new(config.clone()));
    let executor = Arc::new(executor::Executor::new(config.clone()).await?);
    let metrics = Arc::new(ParkingMutex::new(metrics::Metrics::new()));

    let bot = TradingBot {
        config: config.clone(),
        scanner: scanner.clone(),
        analyzer: analyzer.clone(),
        safety_checker: safety_checker.clone(),
        executor: executor.clone(),
        db: Arc::new(RwLock::new(db)),
        metrics: metrics.clone(),
        active_positions: Arc::new(RwLock::new(Vec::new())),
    };

    let api_server = tokio::spawn(api::start_api_server(
        config.api_port,
        metrics.clone(),
        bot.active_positions.clone(),
    ));

    info!("✅ API server started on port {}", config.api_port);

    let bot_task = tokio::spawn(async move {
        bot.run().await
    });

    tokio::select! {
        _ = api_server => error!("API server stopped"),
        _ = bot_task => error!("Bot stopped"),
    }

    Ok(())
}

struct TradingBot {
    config: config::Config,
    scanner: Arc<scanner::Scanner>,
    analyzer: Arc<analyzer::Analyzer>,
    safety_checker: Arc<safety::SafetyChecker>,
    executor: Arc<executor::Executor>,
    db: Arc<RwLock<database::Database>>,
    metrics: Arc<ParkingMutex<metrics::Metrics>>,
    active_positions: Arc<RwLock<Vec<executor::Position>>>,
}

impl TradingBot {
    async fn run(&self) -> Result<()> {
        info!("🔍 Starting trading loop");

        loop {
            match self.trading_cycle().await {
                Ok(_) => {},
                Err(e) => error!("Trading cycle error: {}", e),
            }

            tokio::time::sleep(tokio::time::Duration::from_millis(self.config.scan_interval_ms)).await;
        }
    }

    async fn trading_cycle(&self) -> Result<()> {
        let tokens = self.scanner.scan_new_tokens().await?;

        if tokens.is_empty() {
            return Ok(());
        }

        info!("📊 Found {} new tokens", tokens.len());

        for token in tokens {
            let safety_result = self.safety_checker.check(&token).await?;

            if !safety_result.is_safe {
                info!("⚠️  Token {} failed safety check: {:?}", token.address, safety_result.reasons);
                continue;
            }

            let analysis = self.analyzer.analyze(&token).await?;

            if analysis.score >= self.config.min_score_threshold {
                info!("💎 GEM DETECTED: {} (score: {:.2})", token.symbol, analysis.score);

                if self.config.auto_trade {
                    match self.executor.execute_buy(&token, &analysis).await {
                        Ok(position) => {
                            info!("✅ Bought {} tokens at {}", token.symbol, position.entry_price);
                            self.active_positions.write().await.push(position.clone());
                            self.db.write().await.save_position(&position).await?;
                            self.metrics.lock().total_trades += 1;
                        }
                        Err(e) => {
                            error!("❌ Failed to buy {}: {}", token.symbol, e);
                            self.metrics.lock().failed_trades += 1;
                        }
                    }
                } else {
                    info!("📢 Signal: BUY {} at current price", token.symbol);
                }
            }
        }

        self.manage_positions().await?;

        Ok(())
    }

    async fn manage_positions(&self) -> Result<()> {
        let mut positions = self.active_positions.write().await;
        let mut to_remove = Vec::new();

        for (idx, position) in positions.iter_mut().enumerate() {
            let current_price = self.executor.get_current_price(&position.token_address).await?;
            let pnl_percent = ((current_price - position.entry_price) / position.entry_price) * 100.0;

            position.current_price = current_price;
            position.pnl_percent = pnl_percent;

            let should_sell = pnl_percent >= self.config.take_profit_percent
                || pnl_percent <= -self.config.stop_loss_percent
                || self.safety_checker.detect_rug_pull(&position.token_address).await?;

            if should_sell {
                match self.executor.execute_sell(position).await {
                    Ok(_) => {
                        info!("✅ Sold {} with {:.2}% PnL", position.symbol, pnl_percent);
                        self.db.write().await.update_position_closed(position).await?;

                        if pnl_percent > 0.0 {
                            self.metrics.lock().winning_trades += 1;
                            self.metrics.lock().total_profit += pnl_percent;
                        } else {
                            self.metrics.lock().losing_trades += 1;
                            self.metrics.lock().total_loss += pnl_percent.abs();
                        }

                        to_remove.push(idx);
                    }
                    Err(e) => error!("❌ Failed to sell {}: {}", position.symbol, e),
                }
            }
        }

        for idx in to_remove.iter().rev() {
            positions.remove(*idx);
        }

        Ok(())
    }
}
