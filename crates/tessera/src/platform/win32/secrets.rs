// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! Secrets of the user, such as the key of a service: Windows keeps them
//! in its Credential Manager, encrypted for the account, and lists them
//! there under "Generic Credentials".

use anyhow::{Context, Result};
use windows::Win32::Foundation::ERROR_NOT_FOUND;
use windows::Win32::Security::Credentials::{
    CRED_PERSIST_LOCAL_MACHINE, CRED_TYPE_GENERIC, CREDENTIALW, CredDeleteW, CredFree, CredReadW,
    CredWriteW,
};
use windows::core::{HSTRING, PWSTR};

/// A secret by the name it is kept under.
pub struct Secret(HSTRING);

impl Secret {
    /// The secret of Tessera called `name`.
    pub fn named(name: &str) -> Self {
        Self(format!("Tessera/{name}").into())
    }

    /// What is kept; nothing where nothing is, or where it is no text.
    pub fn read(&self) -> Option<String> {
        let mut found: *mut CREDENTIALW = std::ptr::null_mut();
        // SAFETY: the name outlives the call, which fills `found` with a
        // credential to be freed when it succeeds.
        unsafe { CredReadW(&self.0, CRED_TYPE_GENERIC, None, &mut found) }.ok()?;
        // SAFETY: the credential is whole until it is freed below; its blob
        // has the length it says, and may be null only where that is 0.
        let bytes = unsafe {
            let credential = &*found;
            let length = credential.CredentialBlobSize as usize;
            let bytes = match credential.CredentialBlob.is_null() {
                true => Vec::new(),
                false => std::slice::from_raw_parts(credential.CredentialBlob, length).to_vec(),
            };
            CredFree(found.cast());
            bytes
        };
        String::from_utf8(bytes)
            .ok()
            .filter(|text| !text.is_empty())
    }

    /// Keeps `text` in place of what was kept.
    pub fn keep(&self, text: &str) -> Result<()> {
        let (mut bytes, name) = (text.as_bytes().to_vec(), &self.0);
        let credential = CREDENTIALW {
            Type: CRED_TYPE_GENERIC,
            TargetName: PWSTR(name.as_ptr().cast_mut()),
            CredentialBlobSize: bytes.len().try_into()?,
            CredentialBlob: bytes.as_mut_ptr(),
            Persist: CRED_PERSIST_LOCAL_MACHINE,
            ..Default::default()
        };
        // SAFETY: the name, which is not written to, and the bytes outlive
        // the call.
        unsafe { CredWriteW(&credential, 0) }.context("Windows did not keep the secret")
    }

    pub fn forget(&self) -> Result<()> {
        // SAFETY: the name outlives the call.
        match unsafe { CredDeleteW(&self.0, CRED_TYPE_GENERIC, None) } {
            Err(error) if error.code() != ERROR_NOT_FOUND.to_hresult() => {
                Err(error).context("Windows did not forget the secret")
            }
            _ => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_secret_is_kept_until_it_is_forgotten() {
        let secret = Secret::named("test of secrets");
        secret.keep("ключ-1").unwrap();
        assert_eq!(secret.read().as_deref(), Some("ключ-1"));
        secret.forget().unwrap();
        assert_eq!(secret.read(), None);
        secret.forget().unwrap();
    }
}
