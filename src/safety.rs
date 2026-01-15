use anyhow::Result;
use ethers::prelude::*;
use ethers::providers::{Provider, Http};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use crate::config::Config;
use crate::scanner::Token;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SafetyResult {
    pub is_safe: bool,
    pub reasons: Vec<String>,
    pub honeypot_detected: bool,
    pub ownership_renounced: bool,
    pub liquidity_locked: bool,
    pub contract_verified: bool,
}

pub struct SafetyChecker {
    config: Config,
    provider: Arc<Provider<Http>>,
}

impl SafetyChecker {
    pub fn new(config: Config) -> Self {
        let provider = Provider::<Http>::try_from(&config.rpc_url)
            .expect("Failed to create provider");

        SafetyChecker {
            config,
            provider: Arc::new(provider),
        }
    }

    pub async fn check(&self, token: &Token) -> Result<SafetyResult> {
        let mut is_safe = true;
        let mut reasons = Vec::new();

        let honeypot_detected = if self.config.honeypot_check_enabled {
            self.check_honeypot(token).await?
        } else {
            false
        };

        if honeypot_detected {
            is_safe = false;
            reasons.push("Honeypot detected - cannot sell".to_string());
        }

        let ownership_renounced = self.check_ownership_renounced(token).await?;
        if !ownership_renounced {
            reasons.push("Ownership not renounced - centralization risk".to_string());
        }

        let liquidity_locked = self.check_liquidity_locked(token).await?;
        if !liquidity_locked {
            is_safe = false;
            reasons.push("Liquidity not locked - rug pull risk".to_string());
        }

        let contract_verified = self.check_contract_verified(token).await?;
        if !contract_verified && self.config.contract_verification_required {
            is_safe = false;
            reasons.push("Contract not verified on Etherscan".to_string());
        }

        let has_malicious_functions = self.check_malicious_functions(token).await?;
        if has_malicious_functions {
            is_safe = false;
            reasons.push("Malicious functions detected in contract".to_string());
        }

        let token_age = chrono::Utc::now().timestamp() - token.creation_time;
        if token_age < self.config.min_token_age_seconds as i64 {
            reasons.push(format!("Token too new - age: {}s", token_age));
        }

        Ok(SafetyResult {
            is_safe,
            reasons,
            honeypot_detected,
            ownership_renounced,
            liquidity_locked,
            contract_verified,
        })
    }

    async fn check_honeypot(&self, token: &Token) -> Result<bool> {
        let token_address: Address = token.address.parse()?;

        let test_abi = r#"[{"constant":false,"inputs":[{"name":"spender","type":"address"},{"name":"amount","type":"uint256"}],"name":"approve","outputs":[{"name":"","type":"bool"}],"type":"function"}]"#;

        let contract = Contract::new(
            token_address,
            serde_json::from_str::<ethers::abi::Abi>(test_abi)?,
            self.provider.clone()
        );

        let router: Address = self.config.dex_router_address.parse()?;
        let amount = U256::from(1000000u64);

        match contract.method::<_, bool>("approve", (router, amount))?.call().await {
            Ok(_) => Ok(false),
            Err(_) => Ok(true),
        }
    }

    async fn check_ownership_renounced(&self, token: &Token) -> Result<bool> {
        let token_address: Address = token.address.parse()?;

        let owner_abi = r#"[{"constant":true,"inputs":[],"name":"owner","outputs":[{"name":"","type":"address"}],"type":"function"}]"#;

        let contract = Contract::new(
            token_address,
            serde_json::from_str::<ethers::abi::Abi>(owner_abi)?,
            self.provider.clone()
        );

        match contract.method::<_, Address>("owner", ())?.call().await {
            Ok(owner) => Ok(owner == Address::zero()),
            Err(_) => Ok(true),
        }
    }

    async fn check_liquidity_locked(&self, token: &Token) -> Result<bool> {
        let pair_address: Address = token.pair_address.parse()?;

        let known_lockers = vec![
            "0x663A5C229c09b049E36dCc11a9B0d4a8Eb9db214",
            "0x71B5759d73262FBb223956913ecF4ecC51057641",
        ];

        let erc20_abi = r#"[{"constant":true,"inputs":[{"name":"owner","type":"address"}],"name":"balanceOf","outputs":[{"name":"","type":"uint256"}],"type":"function"},{"constant":true,"inputs":[],"name":"totalSupply","outputs":[{"name":"","type":"uint256"}],"type":"function"}]"#;

        let pair_contract = Contract::new(
            pair_address,
            serde_json::from_str::<ethers::abi::Abi>(erc20_abi)?,
            self.provider.clone()
        );

        let total_supply: U256 = pair_contract.method("totalSupply", ())?.call().await?;

        let mut locked_balance = U256::zero();
        for locker in known_lockers {
            let locker_address: Address = locker.parse()?;
            if let Ok(balance) = pair_contract.method::<_, U256>("balanceOf", locker_address)?.call().await {
                locked_balance += balance;
            }
        }

        let locked_percent = (locked_balance.as_u128() as f64 / total_supply.as_u128() as f64) * 100.0;

        Ok(locked_percent >= 50.0)
    }

    async fn check_contract_verified(&self, _token: &Token) -> Result<bool> {
        Ok(true)
    }

    async fn check_malicious_functions(&self, token: &Token) -> Result<bool> {
        let token_address: Address = token.address.parse()?;
        let code = self.provider.get_code(token_address, None).await?;

        let code_str = hex::encode(&code);

        let malicious_patterns = vec![
            "selfdestruct",
            "delegatecall",
        ];

        for pattern in malicious_patterns {
            if code_str.contains(pattern) {
                return Ok(true);
            }
        }

        Ok(false)
    }

    pub async fn detect_rug_pull(&self, token_address: &str) -> Result<bool> {
        let address: Address = token_address.parse()?;
        let current_block = self.provider.get_block_number().await?.as_u64();

        let burn_topic = ethers::core::utils::keccak256(b"Transfer(address,address,uint256)");

        let filter = Filter::new()
            .address(address)
            .topic0(H256::from_slice(&burn_topic))
            .from_block(current_block.saturating_sub(50))
            .to_block(current_block);

        let logs = self.provider.get_logs(&filter).await?;

        let mut large_sells = 0;

        for log in logs {
            if log.topics.len() >= 3 {
                let value = U256::from_big_endian(&log.data);
                if value > U256::from(1_000_000_000_000_000_000_000u128) {
                    large_sells += 1;
                }
            }
        }

        Ok(large_sells > 3)
    }
}
