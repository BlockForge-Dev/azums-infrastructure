//! Small, explicitly simulated ledger for exercising real Solana wire codecs.
//! It creates no blockchain asset and has no external network transport.
use super::*;
use azums_providers::native::{self, solana_asset::SolanaAsset};
use data_encoding::BASE64;
type SimResult<T> = std::result::Result<T, &'static str>;
pub(in crate::local_financial_system) struct Token {
    pub(in crate::local_financial_system) owner: String,
    pub(in crate::local_financial_system) mint: String,
    pub(in crate::local_financial_system) amount: u64,
    pub(in crate::local_financial_system) frozen: bool,
}
struct Transaction {
    bytes: Vec<u8>,
    keys: Vec<String>,
    mint: String,
    amount: u64,
    slot: u64,
    time: u64,
    fee: u64,
    failed: bool,
    finalized: bool,
    pre: Vec<u64>,
    post: Vec<u64>,
    before: Vec<Value>,
    after: Vec<Value>,
    offset: usize,
}
pub(in crate::local_financial_system) struct Chain {
    pub(in crate::local_financial_system) tokens: BTreeMap<String, Token>,
    pub(in crate::local_financial_system) native: BTreeMap<String, u64>,
    transactions: BTreeMap<String, Transaction>,
    hashes: BTreeMap<String, u64>,
    slot: u64,
    height: u64,
    pub(in crate::local_financial_system) lose_next_ack: bool,
    pub(in crate::local_financial_system) fail_next: bool,
    pub(in crate::local_financial_system) finalize_next: bool,
    pub(in crate::local_financial_system) sends: usize,
    pub(in crate::local_financial_system) effects: usize,
    pub(in crate::local_financial_system) duplicate_sends: usize,
}
impl Default for Chain {
    fn default() -> Self {
        Self {
            tokens: BTreeMap::new(),
            native: BTreeMap::new(),
            transactions: BTreeMap::new(),
            hashes: BTreeMap::new(),
            slot: 100,
            height: 100,
            lose_next_ack: false,
            fail_next: false,
            finalize_next: true,
            sends: 0,
            effects: 0,
            duplicate_sends: 0,
        }
    }
}
impl Chain {
    pub(in crate::local_financial_system) fn account(
        &mut self,
        owner: &str,
        asset: SolanaAsset,
    ) -> String {
        let address = native::base58(&need(native::unhex(&crypto::hash(&format!(
            "isolated-token:{owner}:{}",
            asset.symbol()
        )))));
        self.tokens.entry(address.clone()).or_insert(Token {
            owner: owner.into(),
            mint: asset.mint(),
            amount: 0,
            frozen: false,
        });
        address
    }
    fn account_value(&self, address: &str) -> Value {
        self.tokens.get(address).map_or_else(||self.native.get(address).map_or(Value::Null,|lamports|json!({"owner":"11111111111111111111111111111111","executable":false,"lamports":lamports,"data":["","base64"]})),|t|json!({"owner":azums_solana::TOKEN_PROGRAM,"executable":false,"lamports":2039280,"data":{"program":"spl-token","parsed":{"type":"account","info":{"owner":t.owner,"mint":t.mint,"state":if t.frozen {"frozen"}else{"initialized"},"isNative":false,"tokenAmount":{"amount":t.amount.to_string(),"decimals":6}}}}}))
    }
    fn parsed(&self, t: &Transaction, id: &str) -> Value {
        let i = t.offset;
        json!({"slot":t.slot,"blockTime":t.time,"version":"legacy","transaction":{"signatures":[id],"message":{"accountKeys":t.keys,"instructions":[{"programId":azums_solana::TOKEN_PROGRAM,"parsed":{"type":"transferChecked","info":{"source":t.keys[1+i],"destination":t.keys[2+i],"authority":t.keys[i],"mint":t.mint,"tokenAmount":{"amount":t.amount.to_string(),"decimals":6}}}}]}},"meta":self.meta(t)})
    }
    fn meta(&self, t: &Transaction) -> Value {
        json!({"err":if t.failed {json!({"InstructionError":[0,{"Custom":1}]})}else{Value::Null},"fee":t.fee,"preBalances":t.pre,"postBalances":t.post,"preTokenBalances":t.before,"postTokenBalances":t.after,"loadedAddresses":{"writable":[],"readonly":[]},"innerInstructions":[]})
    }
    pub(in crate::local_financial_system) fn rpc(
        &mut self,
        network: &str,
        method: &str,
        p: &Value,
    ) -> SimResult<Value> {
        if network == "base_sepolia" {
            return match method {
                "eth_chainId" => Ok(json!("0x14a34")),
                "eth_getBalance" => Ok(json!("0xde0b6b3a7640000")),
                _ => Err("isolated Base method not configured"),
            };
        }
        if network != "solana_devnet" {
            return Err("unknown isolated network");
        }
        let address = p[0].as_str().unwrap_or("");
        match method {
            "getGenesisHash" => Ok(json!("EtWTRABZaYq6iMfeYKouRu166VU2xqa1wcaWoxPkrZBG")),
            "getSlot" => Ok(json!(self.slot)),
            "getBlockHeight" => Ok(json!(self.height)),
            "getHealth" => Ok(json!("ok")),
            "getVersion" => Ok(json!({"solana-core":"isolated-ledger-not-a-validator"})),
            "getLatestBlockhash" => {
                let hash = native::base58(&need(native::unhex(&crypto::hash(&format!(
                    "isolated-block:{}",
                    self.slot
                )))));
                self.hashes.insert(hash.clone(), self.height + 150);
                Ok(
                    json!({"context":{"slot":self.slot},"value":{"blockhash":hash,"lastValidBlockHeight":self.height+150}}),
                )
            }
            "getBalance" => Ok(
                json!({"context":{"slot":self.slot},"value":self.native.get(address).copied().unwrap_or(0)}),
            ),
            "getAccountInfo" => {
                Ok(json!({"context":{"slot":self.slot},"value":self.account_value(address)}))
            }
            "getTokenAccountsByOwner" => {
                let mint = p[1]["mint"].as_str().ok_or("exact token mint required")?;
                let values: Vec<_> = self
                    .tokens
                    .iter()
                    .filter(|(_, t)| t.owner == address && t.mint == mint)
                    .map(|(a, _)| json!({"pubkey":a,"account":self.account_value(a)}))
                    .collect();
                Ok(json!({"context":{"slot":self.slot},"value":values}))
            }
            "getFeeForMessage" => {
                let bytes = BASE64
                    .decode(address.as_bytes())
                    .map_err(|_| "invalid local message")?;
                let (fee, _, _) = self.message(&bytes)?;
                Ok(json!({"context":{"slot":self.slot},"value":fee}))
            }
            "sendTransaction" => self.submit(address),
            "getSignatureStatuses" => {
                let id = p[0][0].as_str().ok_or("original signature required")?;
                let value=self.transactions.get(id).map_or(Value::Null,|t|json!({"slot":t.slot,"confirmationStatus":if t.finalized {"finalized"}else{"confirmed"},"confirmations":if t.finalized {Value::Null}else{json!(1)},"err":self.meta(t)["err"]}));
                Ok(json!({"context":{"slot":self.slot},"value":[value]}))
            }
            "getTransaction" => {
                let Some(t) = self.transactions.get(address) else {
                    return Ok(Value::Null);
                };
                if p[1]["encoding"] == "jsonParsed" {
                    Ok(self.parsed(t, address))
                } else {
                    Ok(
                        json!({"slot":t.slot,"blockTime":t.time,"version":"legacy","transaction":[BASE64.encode(&t.bytes),"base64"],"meta":self.meta(t)}),
                    )
                }
            }
            "getSignaturesForAddress" => {
                let mut rows: Vec<_> = self
                    .transactions
                    .iter()
                    .filter(|(_, t)| t.keys.iter().any(|a| a == address))
                    .collect();
                rows.sort_by_key(|(_, t)| std::cmp::Reverse(t.slot));
                Ok(Value::Array(rows.into_iter().take(100).map(|(id,t)|json!({"signature":id,"slot":t.slot,"blockTime":t.time,"err":self.meta(t)["err"],"confirmationStatus":if t.finalized {"finalized"}else{"confirmed"}})).collect()))
            }
            _ => Err("isolated RPC method not implemented"),
        }
    }
    fn message(&self, bytes: &[u8]) -> SimResult<(u64, Vec<String>, usize)> {
        let signatures = *bytes.first().ok_or("message missing")?;
        let offset = match signatures {
            1 => 0,
            2 => 1,
            _ => return Err("isolated transfer signatures unsupported"),
        };
        let count = 5 + offset;
        if bytes.len() != 4 + 32 * count + 32 + 9 + 8 + 1
            || bytes[..4] != [signatures, if offset == 1 { 1 } else { 0 }, 2, count as u8]
        {
            return Err("exact legacy checked transfer required");
        }
        let keys = bytes[4..4 + 32 * count]
            .chunks_exact(32)
            .map(native::base58)
            .collect::<Vec<_>>();
        let at = 4 + 32 * count;
        let blockhash = native::base58(&bytes[at..at + 32]);
        if self
            .hashes
            .get(&blockhash)
            .is_none_or(|until| *until < self.height)
        {
            return Err("original isolated blockhash expired");
        }
        let expected = if offset == 1 {
            [1, 5, 4, 2, 4, 3, 1, 10, 12]
        } else {
            [1, 4, 4, 1, 3, 2, 0, 10, 12]
        };
        if bytes[at + 32..at + 41] != expected
            || bytes[bytes.len() - 1] != 6
            || keys[count - 1] != azums_solana::TOKEN_PROGRAM
        {
            return Err("unapproved isolated instruction");
        }
        Ok((u64::from(signatures) * 5000, keys, offset))
    }
    fn submit(&mut self, encoded: &str) -> SimResult<Value> {
        self.sends += 1;
        let bytes = BASE64
            .decode(encoded.as_bytes())
            .map_err(|_| "signed local transaction malformed")?;
        let signatures = usize::from(*bytes.first().ok_or("signature count absent")?);
        if !(1..=2).contains(&signatures) || bytes.len() < 1 + signatures * 64 {
            return Err("original signatures missing");
        }
        let id = native::base58(&bytes[1..65]);
        if let Some(original) = self.transactions.get(&id) {
            if original.bytes != bytes {
                return Err("original signature identity changed");
            }
            self.duplicate_sends += 1;
            return Ok(json!(id));
        }
        let message = &bytes[1 + signatures * 64..];
        let (fee, keys, offset) = self.message(message)?;
        for (i, key) in keys.iter().take(signatures).enumerate() {
            UnparsedPublicKey::new(&signature::ED25519, native::solana_public(key)?)
                .verify(message, &bytes[1 + i * 64..1 + (i + 1) * 64])
                .map_err(|_| "isolated customer signature rejected")?;
        }
        let n = message.len();
        let amount = u64::from_le_bytes(
            message[n - 9..n - 1]
                .try_into()
                .map_err(|_| "amount missing")?,
        );
        let source = self
            .tokens
            .get(&keys[1 + offset])
            .ok_or("source token missing")?;
        let destination = self
            .tokens
            .get(&keys[2 + offset])
            .ok_or("destination token missing")?;
        if source.owner != keys[offset]
            || source.mint != keys[3 + offset]
            || destination.mint != source.mint
            || source.frozen
            || destination.frozen
            || keys[1 + offset] == keys[2 + offset]
            || source.amount < amount
            || amount == 0
            || destination.amount.checked_add(amount).is_none()
            || self.native.get(&keys[0]).copied().unwrap_or(0) < fee
        {
            return Err("isolated funds or token authority insufficient");
        }
        let mint = source.mint.clone();
        let source_before = source.amount;
        let destination_before = destination.amount;
        let token_balance = |index: usize, owner: &str, raw: u64| json!({"accountIndex":index,"owner":owner,"mint":mint,"programId":azums_solana::TOKEN_PROGRAM,"uiTokenAmount":{"amount":raw.to_string(),"decimals":6}});
        let before = vec![
            token_balance(1 + offset, &source.owner, source_before),
            token_balance(2 + offset, &destination.owner, destination_before),
        ];
        let mut pre = keys
            .iter()
            .map(|a| {
                self.native
                    .get(a)
                    .copied()
                    .unwrap_or(if self.tokens.contains_key(a) {
                        2039280
                    } else {
                        1
                    })
            })
            .collect::<Vec<_>>();
        pre[0] = self.native.get(&keys[0]).copied().unwrap_or(0);
        let mut post = pre.clone();
        post[0] -= fee;
        let failed = std::mem::take(&mut self.fail_next);
        let after = if failed {
            before.clone()
        } else {
            vec![
                token_balance(1 + offset, &source.owner, source_before - amount),
                token_balance(2 + offset, &destination.owner, destination_before + amount),
            ]
        };
        self.native.insert(keys[0].clone(), post[0]);
        if !failed {
            self.tokens
                .get_mut(&keys[1 + offset])
                .ok_or("source lost")?
                .amount -= amount;
            self.tokens
                .get_mut(&keys[2 + offset])
                .ok_or("destination lost")?
                .amount += amount;
        }
        self.slot += 1;
        self.height += 1;
        self.effects += 1;
        let transaction = Transaction {
            bytes,
            keys,
            mint,
            amount,
            slot: self.slot,
            time: now(),
            fee,
            failed,
            finalized: self.finalize_next,
            pre,
            post,
            before,
            after,
            offset,
        };
        self.transactions.insert(id.clone(), transaction);
        if std::mem::take(&mut self.lose_next_ack) {
            return Err("drop_ack_after_commit");
        }
        Ok(json!(id))
    }
    pub(in crate::local_financial_system) fn finalize(&mut self, id: &str) {
        if let Some(t) = self.transactions.get_mut(id) {
            t.finalized = true;
        }
    }
}
