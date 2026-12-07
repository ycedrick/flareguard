use keyring::Entry;
use thiserror::Error;

const SERVICE_NAME: &str = "dev.flareguard.app";

#[derive(Debug, Error)]
pub enum KeychainError {
    #[error("Keychain error: {0}")]
    Backend(#[from] keyring::Error),
}

pub fn save_token(token_id: &str, secret: &str) -> Result<(), KeychainError> {
    let entry = Entry::new(SERVICE_NAME, token_id)?;
    entry.set_password(secret)?;
    Ok(())
}

pub fn get_token(token_id: &str) -> Result<String, KeychainError> {
    let entry = Entry::new(SERVICE_NAME, token_id)?;
    let secret = entry.get_password()?;
    Ok(secret)
}

pub fn delete_token(token_id: &str) -> Result<(), KeychainError> {
    let entry = Entry::new(SERVICE_NAME, token_id)?;
    match entry.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(e) => Err(KeychainError::Backend(e)),
    }
}
