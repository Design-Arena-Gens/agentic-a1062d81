use anyhow::Result;
use ethers::prelude::*;
use ethers::providers::{Provider, Http};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use crate::config::Config;
use crate::scanner::Token;
use crate::analyzer::Analysis;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Position {
    pub id: String,
    pub token_address: String,
    pub symbol: String,
    pub entry_price: f64,
    pub current_price: f64,
    pub amount: f64,
    pub entry_time: i64,
    pub pnl_percent: f64,
    pub tx_hash: String,
}

pub struct Executor {
    config: Config,
    provider: Arc<Provider<Http>>,
    wallet: LocalWallet,
    router_contract: Address,
}

impl Executor {
    pub async fn new(config: Config) -> Result<Self> {
        let provider = Provider::<Http>::try_from(&config.rpc_url)?;

        let wallet: LocalWallet = config.private_key.parse()?;
        let chain_id = provider.get_chainid().await?.as_u64();
        let wallet = wallet.with_chain_id(chain_id);

        let router_contract: Address = config.dex_router_address.parse()?;

        Ok(Executor {
            config,
            provider: Arc::new(provider),
            wallet,
            router_contract,
        })
    }

    pub async fn execute_buy(&self, token: &Token, analysis: &Analysis) -> Result<Position> {
        let token_address: Address = token.address.parse()?;
        let weth_address: Address = self.config.weth_address.parse()?;

        let router_abi = r#"[{"constant":false,"inputs":[{"name":"amountOutMin","type":"uint256"},{"name":"path","type":"address[]"},{"name":"to","type":"address"},{"name":"deadline","type":"uint256"}],"name":"swapExactETHForTokens","outputs":[{"name":"amounts","type":"uint256[]"}],"payable":true,"stateMutability":"payable","type":"function"}]"#;

        let client = SignerMiddleware::new(
            self.provider.clone(),
            self.wallet.clone()
        );

        let contract = Contract::new(
            self.router_contract,
            serde_json::from_str::<ethers::abi::Abi>(router_abi)?,
            Arc::new(client)
        );

        let amount_in = ethers::utils::parse_ether(self.config.trade_amount_eth)?;
        let path = vec![weth_address, token_address];
        let to = self.wallet.address();
        let deadline = U256::from(chrono::Utc::now().timestamp() + 300);

        let amounts_out = self.get_amounts_out(amount_in, &path).await?;
        let amount_out_min = amounts_out[1] * U256::from(100 - self.config.max_slippage_percent as u64) / U256::from(100);

        let tx = contract
            .method::<_, Vec<U256>>("swapExactETHForTokens", (amount_out_min, path, to, deadline))?
            .value(amount_in)
            .gas_price(U256::from(self.config.gas_price_gwei) * U256::from(1_000_000_000u64))
            .gas(U256::from(500_000u64));

        let pending_tx = tx.send().await?;
        let receipt = pending_tx.await?.ok_or_else(|| anyhow::anyhow!("Transaction failed"))?;

        let entry_price = token.liquidity_eth / (token.liquidity_usd / 2000.0);

        Ok(Position {
            id: uuid::Uuid::new_v4().to_string(),
            token_address: token.address.clone(),
            symbol: token.symbol.clone(),
            entry_price,
            current_price: entry_price,
            amount: self.config.trade_amount_eth,
            entry_time: chrono::Utc::now().timestamp(),
            pnl_percent: 0.0,
            tx_hash: format!("{:?}", receipt.transaction_hash),
        })
    }

    pub async fn execute_sell(&self, position: &Position) -> Result<String> {
        let token_address: Address = position.token_address.parse()?;
        let weth_address: Address = self.config.weth_address.parse()?;

        let erc20_abi = r#"[{"constant":true,"inputs":[{"name":"owner","type":"address"}],"name":"balanceOf","outputs":[{"name":"","type":"uint256"}],"type":"function"},{"constant":false,"inputs":[{"name":"spender","type":"address"},{"name":"amount","type":"uint256"}],"name":"approve","outputs":[{"name":"","type":"bool"}],"type":"function"}]"#;

        let client = SignerMiddleware::new(
            self.provider.clone(),
            self.wallet.clone()
        );

        let token_contract = Contract::new(
            token_address,
            serde_json::from_str::<ethers::abi::Abi>(erc20_abi)?,
            Arc::new(client.clone())
        );

        let balance: U256 = token_contract.method("balanceOf", self.wallet.address())?.call().await?;

        let approve_tx = token_contract
            .method::<_, bool>("approve", (self.router_contract, balance))?
            .gas_price(U256::from(self.config.gas_price_gwei) * U256::from(1_000_000_000u64));

        approve_tx.send().await?.await?;

        let router_abi = r#"[{"constant":false,"inputs":[{"name":"amountIn","type":"uint256"},{"name":"amountOutMin","type":"uint256"},{"name":"path","type":"address[]"},{"name":"to","type":"address"},{"name":"deadline","type":"uint256"}],"name":"swapExactTokensForETH","outputs":[{"name":"amounts","type":"uint256[]"}],"stateMutability":"nonpayable","type":"function"}]"#;

        let router_contract = Contract::new(
            self.router_contract,
            serde_json::from_str::<ethers::abi::Abi>(router_abi)?,
            Arc::new(client)
        );

        let path = vec![token_address, weth_address];
        let to = self.wallet.address();
        let deadline = U256::from(chrono::Utc::now().timestamp() + 300);
        let amount_out_min = U256::from(0);

        let tx = router_contract
            .method::<_, Vec<U256>>("swapExactTokensForETH", (balance, amount_out_min, path, to, deadline))?
            .gas_price(U256::from(self.config.gas_price_gwei) * U256::from(1_000_000_000u64))
            .gas(U256::from(500_000u64));

        let pending_tx = tx.send().await?;
        let receipt = pending_tx.await?.ok_or_else(|| anyhow::anyhow!("Transaction failed"))?;

        Ok(format!("{:?}", receipt.transaction_hash))
    }

    pub async fn get_current_price(&self, token_address: &str) -> Result<f64> {
        let token_addr: Address = token_address.parse()?;
        let weth_address: Address = self.config.weth_address.parse()?;

        let factory_abi = r#"[{"constant":true,"inputs":[{"name":"tokenA","type":"address"},{"name":"tokenB","type":"address"}],"name":"getPair","outputs":[{"name":"pair","type":"address"}],"type":"function"}]"#;

        let factory_address: Address = self.config.factory_address.parse()?;
        let factory_contract = Contract::new(
            factory_address,
            serde_json::from_str::<ethers::abi::Abi>(factory_abi)?,
            self.provider.clone()
        );

        let pair_address: Address = factory_contract.method("getPair", (token_addr, weth_address))?.call().await?;

        let pair_abi = r#"[{"constant":true,"inputs":[],"name":"getReserves","outputs":[{"name":"reserve0","type":"uint112"},{"name":"reserve1","type":"uint112"},{"name":"blockTimestampLast","type":"uint32"}],"type":"function"}]"#;

        let pair_contract = Contract::new(
            pair_address,
            serde_json::from_str::<ethers::abi::Abi>(pair_abi)?,
            self.provider.clone()
        );

        let reserves: (u128, u128, u32) = pair_contract.method("getReserves", ())?.call().await?;

        let price = (reserves.0 as f64) / (reserves.1 as f64);

        Ok(price)
    }

    async fn get_amounts_out(&self, amount_in: U256, path: &[Address]) -> Result<Vec<U256>> {
        let router_abi = r#"[{"constant":true,"inputs":[{"name":"amountIn","type":"uint256"},{"name":"path","type":"address[]"}],"name":"getAmountsOut","outputs":[{"name":"amounts","type":"uint256[]"}],"type":"function"}]"#;

        let contract = Contract::new(
            self.router_contract,
            serde_json::from_str::<ethers::abi::Abi>(router_abi)?,
            self.provider.clone()
        );

        let amounts: Vec<U256> = contract.method("getAmountsOut", (amount_in, path.to_vec()))?.call().await?;

        Ok(amounts)
    }
}

mod uuid {
    use std::fmt;

    pub struct Uuid([u8; 16]);

    impl Uuid {
        pub fn new_v4() -> Self {
            let mut bytes = [0u8; 16];
            for b in &mut bytes {
                *b = (std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_nanos() % 256) as u8;
            }
            Uuid(bytes)
        }

        pub fn to_string(&self) -> String {
            format!("{}", self)
        }
    }

    impl fmt::Display for Uuid {
        fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
            write!(f, "{}", hex::encode(self.0))
        }
    }
}
