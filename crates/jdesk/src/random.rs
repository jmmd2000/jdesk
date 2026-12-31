//! Random text that nobody can guess.

use crate::error::HelperError;

/// 32 random bytes, as 64 hexadecimal digits.
pub fn token() -> Result<String, HelperError> {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).map_err(HelperError::Random)?;
    Ok(hexadecimal(&bytes))
}

pub fn hexadecimal(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}
