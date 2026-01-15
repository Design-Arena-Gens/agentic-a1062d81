use anyhow::Result;
use ethers::prelude::*;
use ethers::providers::{Provider, Http};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use dashmap::DashMap;
use crate::config::Config;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Token {
    pub address: String,
    pub symbol: String,
    pub name: String,
    pub decimals: u8,
    pub total_supply: String,
    pub pair_address: String,
    pub liquidity_eth: f64,
    pub liquidity_usd: f64,
    pub creation_time: i64,
    pub creation_block: u64,
}

pub struct Scanner {
    config: Config,
    provider: Arc<Provider<Http>>,
    seen_tokens: Arc<DashMap<String, bool>>,
    last_block: Arc<parking_lot::Mutex<u64>>,
}

impl Scanner {
    pub fn new(config: Config) -> Self {
        let provider = Provider::<Http>::try_from(&config.rpc_url)
            .expect("Failed to create provider");

        Scanner {
            config,
            provider: Arc::new(provider),
            seen_tokens: Arc::new(DashMap::new()),
            last_block: Arc::new(parking_lot::Mutex::new(0)),
        }
    }

    pub async fn scan_new_tokens(&self) -> Result<Vec<Token>> {
        let current_block = self.provider.get_block_number().await?.as_u64();
        let mut last_block = self.last_block.lock();

        if *last_block == 0 {
            *last_block = current_block.saturating_sub(10);
        }

        let from_block = *last_block;
        let to_block = current_block;
        *last_block = current_block;

        drop(last_block);

        let factory_address: Address = self.config.factory_address.parse()?;

        let pair_created_topic = ethers::core::utils::keccak256(b"PairCreated(address,address,address,uint256)");

        let filter = Filter::new()
            .address(factory_address)
            .topic0(H256::from_slice(&pair_created_topic))
            .from_block(from_block)
            .to_block(to_block);

        let logs = self.provider.get_logs(&filter).await?;

        let mut tokens = Vec::new();

        for log in logs {
            if log.topics.len() < 3 {
                continue;
            }

            let token0 = Address::from(log.topics[1]);
            let token1 = Address::from(log.topics[2]);
            let pair_address = Address::from_slice(&log.data[12..32]);

            let weth_address: Address = self.config.weth_address.parse()?;

            let token_address = if token0 == weth_address { token1 } else { token0 };
            let token_address_str = format!("{:?}", token_address);

            if self.seen_tokens.contains_key(&token_address_str) {
                continue;
            }

            self.seen_tokens.insert(token_address_str.clone(), true);

            if let Ok(token) = self.fetch_token_details(token_address, pair_address, log.block_number.unwrap().as_u64()).await {
                if token.liquidity_usd >= self.config.min_liquidity_usd
                    && token.liquidity_usd <= self.config.max_liquidity_usd {
                    tokens.push(token);
                }
            }
        }

        Ok(tokens)
    }

    async fn fetch_token_details(&self, address: Address, pair_address: Address, block: u64) -> Result<Token> {
        let erc20_abi = r#"[{"constant":true,"inputs":[],"name":"name","outputs":[{"name":"","type":"string"}],"type":"function"},{"constant":true,"inputs":[],"name":"symbol","outputs":[{"name":"","type":"string"}],"type":"function"},{"constant":true,"inputs":[],"name":"decimals","outputs":[{"name":"","type":"uint8"}],"type":"function"},{"constant":true,"inputs":[],"name":"totalSupply","outputs":[{"name":"","type":"uint256"}],"type":"function"}]"#;

        let contract = Contract::new(
            address,
            serde_json::from_str::<ethers::abi::Abi>(erc20_abi)?,
            self.provider.clone()
        );

        let name: String = contract.method("name", ())?.call().await.unwrap_or_else(|_| "Unknown".to_string());
        let symbol: String = contract.method("symbol", ())?.call().await.unwrap_or_else(|_| "???".to_string());
        let decimals: u8 = contract.method("decimals", ())?.call().await.unwrap_or(18);
        let total_supply: U256 = contract.method("totalSupply", ())?.call().await.unwrap_or(U256::zero());

        let pair_abi = r#"[{"constant":true,"inputs":[],"name":"getReserves","outputs":[{"name":"reserve0","type":"uint112"},{"name":"reserve1","type":"uint112"},{"name":"blockTimestampLast","type":"uint32"}],"type":"function"}]"#;

        let pair_contract = Contract::new(
            pair_address,
            serde_json::from_str::<ethers::abi::Abi>(pair_abi)?,
            self.provider.clone()
        );

        let reserves: (u128, u128, u32) = pair_contract.method("getReserves", ())?.call().await?;

        let liquidity_eth = (reserves.0.max(reserves.1) as f64) / 1e18;
        let eth_price_usd = self.get_eth_price().await?;
        let liquidity_usd = liquidity_eth * eth_price_usd;

        Ok(Token {
            address: format!("{:?}", address),
            symbol,
            name,
            decimals,
            total_supply: total_supply.to_string(),
            pair_address: format!("{:?}", pair_address),
            liquidity_eth,
            liquidity_usd,
            creation_time: chrono::Utc::now().timestamp(),
            creation_block: block,
        })
    }

    async fn get_eth_price(&self) -> Result<f64> {
        let client = reqwest::Client::new();
        let response = client
            .get("https://api.coingecko.com/api/v3/simple/price?ids=ethereum&vs_currencies=usd")
            .send()
            .await?
            .json::<serde_json::Value>()
            .await?;

        Ok(response["ethereum"]["usd"].as_f64().unwrap_or(2000.0))
    }
}
