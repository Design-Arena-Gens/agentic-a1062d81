use anyhow::Result;
use ethers::prelude::*;
use ethers::providers::{Provider, Http};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use crate::config::Config;
use crate::scanner::Token;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Analysis {
    pub score: f64,
    pub liquidity_score: f64,
    pub holder_score: f64,
    pub contract_score: f64,
    pub social_score: f64,
    pub volume_score: f64,
    pub prediction: String,
    pub risk_level: String,
}

pub struct Analyzer {
    config: Config,
    provider: Arc<Provider<Http>>,
}

impl Analyzer {
    pub fn new(config: Config) -> Self {
        let provider = Provider::<Http>::try_from(&config.rpc_url)
            .expect("Failed to create provider");

        Analyzer {
            config,
            provider: Arc::new(provider),
        }
    }

    pub async fn analyze(&self, token: &Token) -> Result<Analysis> {
        let liquidity_score = self.analyze_liquidity(token).await?;
        let holder_score = self.analyze_holders(token).await?;
        let contract_score = self.analyze_contract(token).await?;
        let social_score = self.analyze_social(token).await?;
        let volume_score = self.analyze_volume(token).await?;

        let score = (liquidity_score * 0.25)
            + (holder_score * 0.25)
            + (contract_score * 0.20)
            + (social_score * 0.15)
            + (volume_score * 0.15);

        let prediction = if score >= 80.0 {
            "STRONG BUY - High gem potential"
        } else if score >= 70.0 {
            "BUY - Good opportunity"
        } else if score >= 50.0 {
            "HOLD - Monitor closely"
        } else {
            "AVOID - High risk"
        }.to_string();

        let risk_level = if score >= 75.0 {
            "LOW"
        } else if score >= 60.0 {
            "MEDIUM"
        } else {
            "HIGH"
        }.to_string();

        Ok(Analysis {
            score,
            liquidity_score,
            holder_score,
            contract_score,
            social_score,
            volume_score,
            prediction,
            risk_level,
        })
    }

    async fn analyze_liquidity(&self, token: &Token) -> Result<f64> {
        let optimal_liquidity = 50000.0;
        let diff = (token.liquidity_usd - optimal_liquidity).abs();
        let score = 100.0 - (diff / optimal_liquidity * 100.0).min(100.0);

        Ok(score.max(0.0))
    }

    async fn analyze_holders(&self, token: &Token) -> Result<f64> {
        let token_address: Address = token.address.parse()?;

        let transfer_topic = ethers::core::utils::keccak256(b"Transfer(address,address,uint256)");

        let filter = Filter::new()
            .address(token_address)
            .topic0(H256::from_slice(&transfer_topic))
            .from_block(token.creation_block)
            .to_block("latest");

        let logs = self.provider.get_logs(&filter).await.unwrap_or_default();

        let mut holders = std::collections::HashMap::new();

        for log in logs {
            if log.topics.len() < 3 {
                continue;
            }

            let to = Address::from(log.topics[2]);
            let value = U256::from_big_endian(&log.data);

            *holders.entry(to).or_insert(0u128) += value.as_u128();
        }

        let holder_count = holders.len();
        let total_supply: u128 = token.total_supply.parse().unwrap_or(0);

        let mut concentrations: Vec<f64> = holders.values()
            .map(|&balance| (balance as f64 / total_supply as f64) * 100.0)
            .collect();

        concentrations.sort_by(|a, b| b.partial_cmp(a).unwrap());

        let top_10_concentration: f64 = concentrations.iter().take(10).sum();

        let count_score = if holder_count > 500 {
            100.0
        } else if holder_count > 200 {
            80.0
        } else if holder_count > 100 {
            60.0
        } else if holder_count > 50 {
            40.0
        } else {
            20.0
        };

        let concentration_score = if top_10_concentration < 20.0 {
            100.0
        } else if top_10_concentration < 40.0 {
            70.0
        } else if top_10_concentration < 60.0 {
            40.0
        } else {
            10.0
        };

        Ok((count_score + concentration_score) / 2.0)
    }

    async fn analyze_contract(&self, token: &Token) -> Result<f64> {
        let token_address: Address = token.address.parse()?;
        let code = self.provider.get_code(token_address, None).await?;

        if code.is_empty() {
            return Ok(0.0);
        }

        let code_str = hex::encode(&code);

        let mut score = 50.0;

        if code_str.contains("selfdestruct") || code_str.contains("ff") {
            score -= 30.0;
        }

        if code_str.len() > 10000 {
            score += 10.0;
        }

        if !code_str.contains("18160ddd") {
            score -= 20.0;
        }

        score += 20.0;

        Ok(score.max(0.0).min(100.0))
    }

    async fn analyze_social(&self, token: &Token) -> Result<f64> {
        let mut score = 50.0;

        if token.name.len() > 5 && !token.name.contains("test") {
            score += 20.0;
        }

        if token.symbol.len() >= 3 && token.symbol.len() <= 6 {
            score += 15.0;
        }

        score += 15.0;

        Ok(score.min(100.0))
    }

    async fn analyze_volume(&self, token: &Token) -> Result<f64> {
        let pair_address: Address = token.pair_address.parse()?;

        let swap_topic = ethers::core::utils::keccak256(b"Swap(address,uint256,uint256,uint256,uint256,address)");

        let current_block = self.provider.get_block_number().await?.as_u64();
        let from_block = current_block.saturating_sub(100);

        let filter = Filter::new()
            .address(pair_address)
            .topic0(H256::from_slice(&swap_topic))
            .from_block(from_block)
            .to_block(current_block);

        let logs = self.provider.get_logs(&filter).await.unwrap_or_default();

        let swap_count = logs.len();

        let score = if swap_count > 50 {
            100.0
        } else if swap_count > 20 {
            80.0
        } else if swap_count > 10 {
            60.0
        } else if swap_count > 5 {
            40.0
        } else {
            20.0
        };

        Ok(score)
    }
}
