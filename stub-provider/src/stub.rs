use std::sync::Arc;

use mapping_engine::MappingPack;
use openehr_mapper::OptRegistry;
use serde::Deserialize;

#[derive(Clone, Debug, Default, Deserialize)]
pub struct Stub {
    pub organization_name: Option<String>,
    #[serde(skip)]
    pub mapping_pack: Option<Arc<MappingPack>>,
    #[serde(skip)]
    pub openehr_registry: Option<Arc<OptRegistry>>,
}

impl Stub {
    pub fn with_mapping_pack(mut self, pack: Arc<MappingPack>) -> Self {
        self.mapping_pack = Some(pack);
        self
    }

    pub fn with_openehr_registry(mut self, registry: Arc<OptRegistry>) -> Self {
        self.openehr_registry = Some(registry);
        self
    }

    pub(crate) fn fhir_pack(&self) -> &MappingPack {
        self.mapping_pack
            .as_deref()
            .unwrap_or_else(|| fhir_mapper::default_fhir_pack())
    }

    pub(crate) fn openehr_registry(&self) -> &OptRegistry {
        self.openehr_registry
            .as_deref()
            .unwrap_or_else(|| OptRegistry::default_demo_registry())
    }
}
