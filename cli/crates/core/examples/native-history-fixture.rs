//! Apply the production local-history setup to disposable native test accounts.
use multi_codex_core::profiles::{CodexCliRecognizer, KeyringSecretStore, ProfileService};
use std::path::PathBuf;

fn main() -> Result<(), String> {
    let root = PathBuf::from(
        std::env::args_os()
            .nth(1)
            .ok_or("Missing fixture directory")?,
    );
    let data = root.join("managed");
    let service = ProfileService::new(
        data,
        root.join("regular"),
        root.join("extensions"),
        KeyringSecretStore,
        CodexCliRecognizer,
    )?;
    service.enable_native_history()?;
    Ok(())
}
