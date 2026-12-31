//! Random text that nobody can guess.

use crate::error::HelperError;

/// 32 random bytes, as 64 hexadecimal digits.
pub fn token() -> Result<String, HelperError> {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).map_err(HelperError::Random)?;
    Ok(hexadecimal(&bytes))
}

/// A random UUID, for the ID of a new row.
pub fn uuid() -> Result<String, HelperError> {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).map_err(HelperError::Random)?;
    // The bits that say it is version 4, which is a random one.
    bytes[6] = (bytes[6] & 0x0f) | 0x40;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    let digits = hexadecimal(&bytes);
    Ok(format!(
        "{}-{}-{}-{}-{}",
        &digits[..8],
        &digits[8..12],
        &digits[12..16],
        &digits[16..20],
        &digits[20..]
    ))
}

pub fn hexadecimal(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}
