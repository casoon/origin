use crate::LicenseService;
use origin_app::{ApplicationModule, ModuleRegistry};
use origin_domain::Result;
use std::sync::Arc;

/// Provides the [`LicenseService`] to the other modules.
#[derive(Debug)]
pub struct LicenseModule {
    service: Arc<LicenseService>,
}

impl LicenseModule {
    pub fn new(service: Arc<LicenseService>) -> Self {
        Self { service }
    }
}

impl ApplicationModule for LicenseModule {
    fn id(&self) -> &'static str {
        "license"
    }

    fn register(&self, registry: &mut ModuleRegistry) -> Result<()> {
        registry.provide(self.service.clone());
        Ok(())
    }
}
