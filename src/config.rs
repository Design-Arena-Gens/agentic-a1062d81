use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::env;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    pub rpc_url: String,
    pub private_key: String,
    pub database_url: String,
    pub api_port: u16,

    pub dex_router_address: String,
    pub weth_address: String,
    pub factory_address: String,

    pub scan_interval_ms: u64,
    pub min_liquidity_usd: f64,
    pub max_liquidity_usd: f64,
    pub min_score_threshold: f64,

    pub trade_amount_eth: f64,
    pub max_slippage_percent: f64,
    pub take_profit_percent: f64,
    pub stop_loss_percent: f64,
    pub gas_price_gwei: u64,

    pub auto_trade: bool,
    pub max_concurrent_positions: usize,

    pub honeypot_check_enabled: bool,
    pub contract_verification_required: bool,
    pub min_holder_count: usize,
    pub max_holder_concentration: f64,
    pub min_token_age_seconds: u64,
}

impl Config {
    pub fn from_env() -> Result<Self> {
        dotenv::dotenv().ok();

        Ok(Config {
            rpc_url: env::var("RPC_URL")?,
            private_key: env::var("PRIVATE_KEY")?,
            database_url: env::var("DATABASE_URL").unwrap_or_else(|_| "sqlite://trading.db".to_string()),
            api_port: env::var("API_PORT").unwrap_or_else(|_| "3001".to_string()).parse()?,

            dex_router_address: env::var("DEX_ROUTER").unwrap_or_else(|_|
                "0x7a250d5630B4cF539739dF2C5dAcb4c659F2488D".to_string()),
            weth_address: env::var("WETH_ADDRESS").unwrap_or_else(|_|
                "0xC02aaA39b223FE8D0A0e5C4F27eAD9083C756Cc2".to_string()),
            factory_address: env::var("FACTORY_ADDRESS").unwrap_or_else(|_|
                "0x5C69bEe701ef814a2B6a3EDD4B1652CB9cc5aA6f".to_string()),

            scan_interval_ms: env::var("SCAN_INTERVAL_MS").unwrap_or_else(|_| "2000".to_string()).parse()?,
            min_liquidity_usd: env::var("MIN_LIQUIDITY_USD").unwrap_or_else(|_| "5000".to_string()).parse()?,
            max_liquidity_usd: env::var("MAX_LIQUIDITY_USD").unwrap_or_else(|_| "500000".to_string()).parse()?,
            min_score_threshold: env::var("MIN_SCORE").unwrap_or_else(|_| "70.0".to_string()).parse()?,

            trade_amount_eth: env::var("TRADE_AMOUNT_ETH").unwrap_or_else(|_| "0.1".to_string()).parse()?,
            max_slippage_percent: env::var("MAX_SLIPPAGE").unwrap_or_else(|_| "2.0".to_string()).parse()?,
            take_profit_percent: env::var("TAKE_PROFIT").unwrap_or_else(|_| "50.0".to_string()).parse()?,
            stop_loss_percent: env::var("STOP_LOSS").unwrap_or_else(|_| "20.0".to_string()).parse()?,
            gas_price_gwei: env::var("GAS_PRICE_GWEI").unwrap_or_else(|_| "50".to_string()).parse()?,

            auto_trade: env::var("AUTO_TRADE").unwrap_or_else(|_| "false".to_string()).parse()?,
            max_concurrent_positions: env::var("MAX_POSITIONS").unwrap_or_else(|_| "5".to_string()).parse()?,

            honeypot_check_enabled: env::var("HONEYPOT_CHECK").unwrap_or_else(|_| "true".to_string()).parse()?,
            contract_verification_required: env::var("REQUIRE_VERIFIED").unwrap_or_else(|_| "false".to_string()).parse()?,
            min_holder_count: env::var("MIN_HOLDERS").unwrap_or_else(|_| "50".to_string()).parse()?,
            max_holder_concentration: env::var("MAX_HOLDER_CONCENTRATION").unwrap_or_else(|_| "30.0".to_string()).parse()?,
            min_token_age_seconds: env::var("MIN_TOKEN_AGE").unwrap_or_else(|_| "300".to_string()).parse()?,
        })
    }
}
