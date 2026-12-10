//! Token identity is separate from a financial permission or provider receipt.
use super::*;
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum SolanaAsset {
    #[default]
    #[serde(rename = "USDC")]
    Usdc,
    #[serde(rename = "TEST_USDT")]
    LocalUsdt,
}
impl SolanaAsset {
    pub fn symbol(self) -> &'static str {
        match self {
            Self::Usdc => "USDC",
            Self::LocalUsdt => "TEST_USDT",
        }
    }
    pub fn mint(self) -> String {
        match self {
            Self::Usdc => crate::balances::SOL_USDC.into(),
            Self::LocalUsdt => base58(&[0xa5; 32]),
        }
    }
    pub fn is_usdc(&self) -> bool {
        *self == Self::Usdc
    }
    pub fn local_only(self) -> bool {
        self == Self::LocalUsdt
    }
    pub fn validate(self) -> Result<()> {
        if self.local_only() && !cfg!(feature = "local-lab") {
            return Err("local test token is unavailable in the normal provider build");
        }
        Ok(())
    }
}
