//! Raw simulated node events, kept separate from the wire-execution ledger.
use super::*;
use azums_providers::{Network, collections::ReceivingAccount};
#[derive(Default)]
pub(super) struct Streams {
    pub(super) sol: BTreeMap<String, Value>,
    pub(super) base: BTreeMap<String, Value>,
    pub(super) base_head: u64,
    pub(super) hold_finality: bool,
}
impl Streams {
    pub(super) fn add(&mut self, a: &ReceivingAccount, count: usize, seed: u8) {
        for i in 0..count {
            let position = a.position + 1 + i as u64;
            let id = if a.network == Network::BaseSepolia {
                format!("0x{}", crypto::hash(&format!("stream:{seed}:{i}")))
            } else {
                let mut bytes = [seed; 64];
                bytes[..8].copy_from_slice(&(i as u64).to_le_bytes());
                azums_providers::native::base58(&bytes)
            };
            if a.network == Network::BaseSepolia {
                let hash = format!("0x{}", crypto::hash(&format!("stream-block:{position}")));
                let log = json!({"address":a.token_identifier,"topics":["0xddf252ad1be2c89b69c2b068fc378daa952ba7f163c4a11628f55a4df523b3ef",format!("0x{}{}","00".repeat(12),"11".repeat(20)),format!("0x{}{}","00".repeat(12),a.address.trim_start_matches("0x"))],"data":format!("0x{:064x}",1000+i),"transactionHash":id,"blockHash":hash,"blockNumber":format!("0x{position:x}"),"logIndex":"0x0","transactionIndex":"0x0","removed":false});
                let receipt = json!({"transactionHash":id,"transactionIndex":"0x0","blockHash":hash,"blockNumber":format!("0x{position:x}"),"status":"0x1","logs":[log]});
                let block = json!({"number":format!("0x{position:x}"),"hash":hash,"timestamp":format!("0x{:x}",now()),"transactions":[id]});
                self.base
                    .insert(id, json!({"receipt":receipt,"block":block}));
                self.base_head = self.base_head.max(position);
            } else {
                let sender = azums_providers::native::base58(&[0x77; 32]);
                let balance = |n: u64| json!({"accountIndex":0,"owner":a.owner,"mint":a.token_identifier,"uiTokenAmount":{"amount":n.to_string(),"decimals":6}});
                let tx = json!({"slot":position,"blockTime":now(),"transaction":{"signatures":[id],"message":{"accountKeys":[{"pubkey":a.address}],"instructions":[{"programId":azums_solana::TOKEN_PROGRAM,"parsed":{"type":"transferChecked","info":{"source":sender,"destination":a.address,"mint":a.token_identifier,"tokenAmount":{"amount":(1000+i).to_string(),"decimals":6}}}}]}},"meta":{"err":null,"preTokenBalances":[balance(10)],"postTokenBalances":[balance(1010+i as u64)],"innerInstructions":[]}});
                self.sol.insert(id, tx);
            }
        }
    }
    pub(super) fn rpc(&self, network: &str, method: &str, p: &Value) -> Option<Value> {
        let id = p[0].as_str().unwrap_or("");
        if network == "base_sepolia" {
            return match method {
                "eth_getBlockByNumber" => {
                    if id == "finalized" {
                        Some(json!({"number":format!("0x{:x}",self.base_head.max(100))}))
                    } else {
                        self.base
                            .values()
                            .find(|v| v["block"]["number"] == id)
                            .map(|v| v["block"].clone())
                    }
                }
                "eth_getLogs" => Some(json!(
                    self.base
                        .values()
                        .flat_map(|v| v["receipt"]["logs"].as_array().into_iter().flatten())
                        .filter(|v| {
                            let q = |v: &Value| {
                                u64::from_str_radix(
                                    v.as_str().unwrap_or("0x0").trim_start_matches("0x"),
                                    16,
                                )
                                .unwrap_or(0)
                            };
                            q(&v["blockNumber"]) >= q(&p[0]["fromBlock"])
                                && q(&v["blockNumber"]) <= q(&p[0]["toBlock"])
                                && v["topics"][2] == p[0]["topics"][2]
                        })
                        .collect::<Vec<_>>()
                )),
                "eth_getTransactionReceipt" => Some(
                    self.base
                        .get(id)
                        .map(|v| v["receipt"].clone())
                        .unwrap_or(Value::Null),
                ),
                _ => None,
            };
        }
        match method {
            "getTransaction"=>self.sol.get(id).cloned(),
            "getSignatureStatuses"=>p[0][0].as_str().and_then(|s|self.sol.get(s)).map(|v|json!({"context":{"slot":v["slot"]},"value":[{"slot":v["slot"],"confirmationStatus":if self.hold_finality{"confirmed"}else{"finalized"},"err":null}]})),
            "getSignaturesForAddress" if self.sol.values().any(|v|v["transaction"]["message"]["accountKeys"][0]["pubkey"]==id)=>{
                let mut rows:Vec<_>=self.sol.iter().filter(|(_,v)|v["transaction"]["message"]["accountKeys"][0]["pubkey"]==id).collect();rows.sort_by_key(|(_,v)|std::cmp::Reverse(v["slot"].as_u64().unwrap_or(0)));
                let before=p[1]["before"].as_str();let until=p[1]["until"].as_str();let skip=before.and_then(|s|rows.iter().position(|(id,_)|id.as_str()==s)).map(|n|n+1).unwrap_or(0);
                Some(json!(rows.into_iter().skip(skip).take_while(|(id,_)|Some(id.as_str())!=until).take(p[1]["limit"].as_u64().unwrap_or(25) as usize).map(|(id,v)|json!({"signature":id,"slot":v["slot"],"blockTime":v["blockTime"],"err":null,"confirmationStatus":"finalized"})).collect::<Vec<_>>()))
            }
            _=>None,
        }
    }
}
