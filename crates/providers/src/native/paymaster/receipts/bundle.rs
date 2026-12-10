//! Strict bounded canonical Solidity ABI for v0.7 handleOps. The original
//! operation and its exact customer signature must occur once in the bundle.
use super::*;

pub(super) struct BundleItem {
    pub hash: String,
    pub sender: String,
    pub paymaster: String,
    pub nonce: Vec<u8>,
}
fn slice(bytes: &[u8], start: usize, len: usize) -> Result<&[u8]> {
    bytes
        .get(start..start.checked_add(len).ok_or("bundle size overflow")?)
        .ok_or("bundle ABI out of bounds")
}
fn offset(bytes: &[u8], start: usize) -> Result<usize> {
    let n = usize::try_from(word(slice(bytes, start, 32)?)?)
        .map_err(|_| "bundle ABI offset overflow")?;
    if n > bytes.len() {
        return Err("bundle ABI value exceeds input bound");
    }
    Ok(n)
}
fn dynamic(bytes: &[u8], tuple: usize, slot: usize, expected: usize) -> Result<(Vec<u8>, usize)> {
    let relative = offset(bytes, tuple + 32 * slot)?;
    if relative != expected {
        return Err("noncanonical or overlapping bundle ABI tail");
    }
    let at = tuple
        .checked_add(relative)
        .ok_or("bundle offset overflow")?;
    let len = offset(bytes, at)?;
    if len > 65536 {
        return Err("bundle dynamic field exceeds bound");
    }
    let padded = len.checked_add(31).ok_or("bundle length overflow")? / 32 * 32;
    let data = slice(bytes, at + 32, padded)?;
    if data[len..].iter().any(|v| *v != 0) {
        return Err("noncanonical bundle ABI padding");
    }
    Ok((data[..len].to_vec(), relative + 32 + padded))
}
fn abi_address(bytes: &[u8]) -> Result<String> {
    if bytes.len() != 32 || bytes[..12].iter().any(|v| *v != 0) {
        return Err("noncanonical bundle ABI address");
    }
    Ok(format!("0x{}", hex(&bytes[12..])))
}
pub(super) fn decode(input: &str, original: &VerifiedUserOperation) -> Result<Vec<BundleItem>> {
    if !input.starts_with("0x") || input.len() > 262146 || !input.len().is_multiple_of(2) {
        return Err("bounded canonical bundle input required");
    }
    // native::unhex has a smaller ordinary-message limit. Bundle bytes have an
    // explicit independent finite bound and never enter transaction signing.
    let raw = HEXLOWER
        .decode(input[2..].to_ascii_lowercase().as_bytes())
        .map_err(|_| "bundle hexadecimal encoding invalid")?;
    let signature =
        b"handleOps((address,uint256,bytes,bytes,bytes32,uint256,bytes32,bytes,bytes)[],address)";
    if slice(&raw, 0, 4)? != &keccak(signature)[..4] {
        return Err("unsupported EntryPoint bundle handler");
    }
    let bytes = &raw[4..];
    if offset(bytes, 0)? != 64 {
        return Err("noncanonical bundle array offset");
    }
    evm_address(&abi_address(slice(bytes, 32, 32)?)?)?;
    let count = offset(bytes, 64)?;
    if count == 0 || count > 100 {
        return Err("bounded nonempty bundle inventory required");
    }
    let head = 96;
    let mut expected = count * 32;
    let mut result = Vec::new();
    let mut matched = 0;
    for n in 0..count {
        let relative = offset(bytes, head + n * 32)?;
        if relative != expected {
            return Err("noncanonical or overlapping bundle operation");
        }
        let tuple = head + relative;
        let sender_word = slice(bytes, tuple, 32)?;
        let sender = abi_address(sender_word)?;
        evm_address(&sender)?;
        let nonce = slice(bytes, tuple + 32, 32)?;
        let (init, tail) = dynamic(bytes, tuple, 2, 9 * 32)?;
        let (call, tail) = dynamic(bytes, tuple, 3, tail)?;
        let account_gas = slice(bytes, tuple + 4 * 32, 32)?;
        let pre_gas = slice(bytes, tuple + 5 * 32, 32)?;
        let gas_fees = slice(bytes, tuple + 6 * 32, 32)?;
        let (paymaster, tail) = dynamic(bytes, tuple, 7, tail)?;
        let (customer_signature, tail) = dynamic(bytes, tuple, 8, tail)?;
        let paymaster_address = if paymaster.is_empty() {
            format!("0x{}", "00".repeat(20))
        } else if paymaster.len() >= 52 {
            format!("0x{}", hex(&paymaster[..20]))
        } else {
            return Err("invalid packed bundle paymaster");
        };
        let hash = format!(
            "0x{}",
            hex(&keccak(
                &[
                    keccak(
                        &[
                            sender_word,
                            nonce,
                            &keccak(&init),
                            &keccak(&call),
                            account_gas,
                            pre_gas,
                            gas_fees,
                            &keccak(&paymaster)
                        ]
                        .concat()
                    )
                    .to_vec(),
                    address(ENTRY_POINT)?,
                    uint(CHAIN)
                ]
                .concat()
            ))
        );
        if hash == original.hash() {
            if customer_signature != original.signature {
                return Err("bundle original signature changed");
            }
            matched += 1;
        }
        result.push(BundleItem {
            hash,
            sender,
            paymaster: paymaster_address,
            nonce: nonce.to_vec(),
        });
        expected = relative.checked_add(tail).ok_or("bundle tail overflow")?;
    }
    if matched != 1 || head + expected != bytes.len() {
        return Err("one exact original operation and no trailing bundle data required");
    }
    Ok(result)
}
