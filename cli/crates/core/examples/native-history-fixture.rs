//! Apply the production local-history setup to disposable native test accounts.
use multi_codex_core::profiles::{CodexCliRecognizer, KeyringSecretStore, ProfileService};
use std::path::PathBuf;

fn main() -> Result<(), String> {
    let mut args = std::env::args_os().skip(1);
    let root = PathBuf::from(args.next().ok_or("Missing fixture directory")?);
    let data = root.join("managed");
    let service = ProfileService::new(
        data.clone(),
        root.join("regular"),
        root.join("extensions"),
        KeyringSecretStore,
        CodexCliRecognizer,
    )?;
    if let Some(engine) = args.next() {
        let helper = args.next().ok_or("Missing account helper")?;
        let accounts = service.list_profile_metadata()?;
        multi_codex_core::t3_import::import(
            &data,
            &root.join("t3"),
            &accounts,
            &PathBuf::from(engine),
            &PathBuf::from(helper),
            || service.enable_native_history().map(|_| ()),
        )?;
    } else {
        service.enable_native_history()?;
    }
    Ok(())
}
