use std::path::Path;
use std::sync::Arc;

use edgbaston_server::{MappingConfig, ProviderRegistry};
use openehr_mapper::OptRegistry;
use stub_provider::Stub;

fn build_stub(val: &toml::Value, cfg: Option<&MappingConfig>) -> Result<Stub, String> {
    let mut stub: Stub = val
        .clone()
        .try_into()
        .map_err(|e| format!("invalid [stub] config: {e}"))?;

    if let Some(mc) = cfg {
        if mc.fhir_dir.is_some() || mc.fhir_overlay_dir.is_some() {
            let pack = fhir_mapper::load_fhir_pack(
                mc.fhir_dir.as_deref().map(Path::new),
                mc.fhir_overlay_dir.as_deref().map(Path::new),
            )
            .map_err(|e| format!("failed to load FHIR mappings: {e}"))?;
            stub = stub.with_mapping_pack(Arc::new(pack));
        }

        let mut registry = match (mc.openehr_opt_dir.as_deref(), mc.openehr_map_dir.as_deref()) {
            (Some(opt_dir), Some(map_dir)) => OptRegistry::from_dirs(opt_dir, map_dir)
                .map_err(|e| format!("failed to load openEHR mappings: {e}"))?,
            (Some(_), None) | (None, Some(_)) => {
                return Err(
                    "both openehr_opt_dir and openehr_map_dir must be set together".to_string(),
                );
            }
            (None, None) => OptRegistry::default_demo_registry().clone(),
        };

        if let Some(overlay_dir) = mc.openehr_overlay_dir.as_deref() {
            registry
                .apply_overlay_dir(overlay_dir)
                .map_err(|e| format!("failed to apply openEHR overlay: {e}"))?;
        }
        stub = stub.with_openehr_registry(Arc::new(registry));
    }

    Ok(stub)
}

#[async_std::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut registry = ProviderRegistry::new();
    registry.register_fhir("stub", |val, cfg| Ok(Box::new(build_stub(val, cfg)?)));
    registry.register_openehr("stub", |val, cfg| Ok(Box::new(build_stub(val, cfg)?)));
    edgbaston_server::run_from_settings("settings", registry).await?;
    Ok(())
}
