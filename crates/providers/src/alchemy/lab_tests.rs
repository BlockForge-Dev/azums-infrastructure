use super::*;
use crate::native::{base58, solana_asset::SolanaAsset, usdc::SolanaUsdcTransfer};
use ring::signature::{Ed25519KeyPair, KeyPair};
#[tokio::test]
async fn local_funds_are_rejected_before_a_real_rpc_can_be_contacted() {
    let key = Ed25519KeyPair::from_seed_unchecked(&[7; 32])
        .unwrap_or_else(|_| panic!("isolated customer key"));
    let plan:SolanaUsdcTransfer=serde_json::from_value(json!({"asset":"TEST_USDT","source":{"address":base58(&[10;32]),"owner":base58(key.public_key().as_ref()),"amount":5000001,"slot":100},"destination":{"address":base58(&[11;32]),"owner":base58(&[8;32]),"amount":0,"slot":100},"amount_raw":"1000001","recent_blockhash":base58(&[9;32]),"last_valid_block_height":500})).unwrap_or_else(|_|panic!("isolated token plan"));
    let message = plan
        .message()
        .unwrap_or_else(|_| panic!("isolated message"));
    let signed = plan
        .verify_signature(key.sign(&message).as_ref())
        .unwrap_or_else(|_| panic!("isolated signature"));
    let real = Alchemy {
        http: client().unwrap_or_else(|_| panic!("TLS client")),
        key: String::new(),
        lab: None,
    };
    assert_eq!(
        real.submit_verified(Network::SolanaDevnet, &signed)
            .await
            .err(),
        Some("local test funds cannot be submitted to a real provider")
    );
    assert_eq!(
        real.observe_solana_usdc(&plan, &signed).await.err(),
        Some("local proof cannot be observed through a real provider")
    );
    assert_eq!(
        real.prepare_solana_token(
            SolanaAsset::LocalUsdt,
            "invalid",
            "invalid",
            "invalid",
            "invalid",
            "1"
        )
        .await
        .err(),
        Some("local test token requires explicit isolated provider transport")
    );
}
