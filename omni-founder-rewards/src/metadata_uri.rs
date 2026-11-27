//! Bounded content-address validation; metadata bytes still require independently approved upload evidence.
const BASE58: &[u8] = b"123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz";
const BASE64URL: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

fn cid_v0(value: &str) -> bool {
    if value.len() != 46 || !value.starts_with("Qm") {
        return false;
    }
    let mut decoded = [0u8; 34];
    for byte in value.bytes() {
        let Some(digit) = BASE58.iter().position(|b| *b == byte) else {
            return false;
        };
        let mut carry = digit as u32;
        for output in decoded.iter_mut().rev() {
            carry += u32::from(*output) * 58;
            *output = carry as u8;
            carry >>= 8;
        }
        if carry != 0 {
            return false;
        }
    }
    decoded[..2] == [0x12, 0x20]
}

fn varint(bytes: &[u8], cursor: &mut usize) -> Option<u64> {
    let mut value = 0u64;
    for index in 0..10 {
        let byte = *bytes.get(*cursor)?;
        *cursor += 1;
        if index == 9 && byte > 1 {
            return None;
        }
        value |= u64::from(byte & 0x7f) << (index * 7);
        if byte & 0x80 == 0 {
            return if index > 0 && byte == 0 {
                None
            } else {
                Some(value)
            };
        }
    }
    None
}

fn cid_v1(value: &str) -> bool {
    let Some(encoded) = value.strip_prefix('b') else {
        return false;
    };
    if encoded.is_empty() {
        return false;
    }
    let mut decoded = Vec::new();
    let mut accumulator = 0u16;
    let mut bits = 0u8;
    for byte in encoded.bytes() {
        let digit = match byte {
            b'a'..=b'z' => byte - b'a',
            b'2'..=b'7' => byte - b'2' + 26,
            _ => return false,
        };
        accumulator = (accumulator << 5) | u16::from(digit);
        bits += 5;
        if bits >= 8 {
            bits -= 8;
            decoded.push((accumulator >> bits) as u8);
            accumulator &= (1 << bits) - 1;
        }
    }
    if accumulator != 0 || encoded.len() != (decoded.len() * 8).div_ceil(5) {
        return false;
    }
    let mut cursor = 0;
    if varint(&decoded, &mut cursor) != Some(1) {
        return false;
    }
    if !matches!(varint(&decoded,&mut cursor),Some(codec) if codec>0) {
        return false;
    }
    let Some(hash_code) = varint(&decoded, &mut cursor) else {
        return false;
    };
    let Some(length) = varint(&decoded, &mut cursor) else {
        return false;
    };
    if length == 0 || length > 64 || decoded.len().saturating_sub(cursor) != length as usize {
        return false;
    }
    // SHA2-256/512 codes have fixed digest lengths; other nonzero multihash codes stay extensible.
    match hash_code {
        0x12 => length == 32,
        0x13 => length == 64,
        0 => false,
        _ => true,
    }
}

fn arweave(value: &str) -> bool {
    value.len() == 43
        && value.bytes().all(|b| BASE64URL.contains(&b))
        && BASE64URL
            .iter()
            .position(|b| Some(*b) == value.bytes().last())
            .is_some_and(|last| last & 3 == 0)
}

/// Production metadata references must be immutable content addresses, never gateways or IPNS names.
pub fn immutable_uri(uri: &str) -> bool {
    if uri.contains(['?', '#', '\\', '%']) {
        return false;
    }
    let (kind, remainder) = if let Some(value) = uri.strip_prefix("ipfs://") {
        (0, value)
    } else if let Some(value) = uri.strip_prefix("ar://") {
        (1, value)
    } else {
        return false;
    };
    let (address, path) = remainder
        .split_once('/')
        .map_or((remainder, None), |(a, p)| (a, Some(p)));
    if !if kind == 0 {
        cid_v0(address) || cid_v1(address)
    } else {
        arweave(address)
    } {
        return false;
    }
    path.is_none_or(|path| {
        path.split('/').all(|segment| {
            !segment.is_empty()
                && segment != "."
                && segment != ".."
                && segment
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"-._~".contains(&b))
        })
    })
}
