//! Asset-specific accounting. Disposable test tokens require an explicit local
//! test context; a database profile never activates them in normal binaries.
use super::*;
pub(super) use azums_providers::native::solana_asset::SolanaAsset;

pub(super) fn selected(asset: Option<SolanaAsset>) -> SolanaAsset {
    asset.unwrap_or_default()
}
pub(super) fn token(network: &str, asset: SolanaAsset) -> Result<String> {
    match (network, asset) {
        ("base_sepolia", SolanaAsset::Usdc) => Ok(azums_providers::balances::BASE_USDC.into()),
        ("solana_devnet", a) => Ok(a.mint()),
        _ => Err(bad("asset is unavailable on the selected network")),
    }
}
pub(super) async fn admit(state: &IdentityState, org: Uuid, asset: SolanaAsset) -> Result<()> {
    if !asset.local_only() {
        return Ok(());
    }
    #[cfg(test)]
    if crate::local_financial_system::active() {
        let available:bool=db::query_scalar("SELECT EXISTS(SELECT 1 FROM native_local_test_asset_profiles WHERE organization_id=$1 AND expires_at>clock_timestamp())").bind(org).fetch_one(&state.pool).await?;
        if available {
            return Ok(());
        }
    }
    let _ = (state, org);
    Err(denied("test assets require the isolated local test system"))
}
