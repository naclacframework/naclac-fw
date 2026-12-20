//! The set of runtime features a litesvm instance runs with, as a JavaScript
//! class a test builds up and then installs with `setFeatureSet`. Feature ids
//! are base58 strings.

use {
    crate::convert::{bigint_to_u64, parse_address, to_napi_err},
    agave_feature_set::FeatureSet as SolanaFeatureSet,
    napi::bindgen_prelude::{BigInt, Result},
    napi_derive::napi,
};

#[derive(Clone, Default)]
#[napi]
pub struct FeatureSet {
    pub(crate) inner: SolanaFeatureSet,
}

#[napi]
impl FeatureSet {
    #[napi(constructor)]
    pub fn new() -> Self {
        Self::default()
    }

    #[napi(factory)]
    pub fn all_enabled() -> Self {
        Self {
            inner: SolanaFeatureSet::all_enabled(),
        }
    }

    #[napi]
    pub fn is_active(&self, feature_id: String) -> Result<bool> {
        Ok(self.inner.is_active(&parse_address(&feature_id)?))
    }

    #[napi]
    pub fn activated_slot(&self, feature_id: String) -> Result<Option<u64>> {
        Ok(self.inner.activated_slot(&parse_address(&feature_id)?))
    }

    #[napi]
    pub fn activate(&mut self, feature_id: String, slot: BigInt) -> Result<()> {
        let address = parse_address(&feature_id)?;
        let slot = bigint_to_u64(&slot, "slot")?;
        self.inner.activate(&address, slot);
        Ok(())
    }

    #[napi]
    pub fn deactivate(&mut self, feature_id: String) -> Result<()> {
        self.inner.deactivate(&parse_address(&feature_id)?);
        Ok(())
    }

    #[napi]
    pub fn get_active_features(&self) -> Vec<String> {
        let active = self.inner.active();
        let mut ids: Vec<String> = active.keys().map(ToString::to_string).collect();
        ids.sort();
        ids
    }

    #[napi]
    pub fn get_inactive_features(&self) -> Vec<String> {
        let inactive = self.inner.inactive();
        let mut ids: Vec<String> = inactive.iter().map(ToString::to_string).collect();
        ids.sort();
        ids
    }

    #[napi]
    pub fn get_active_features_count(&self) -> Result<u32> {
        let count = self.inner.active().len();
        u32::try_from(count).map_err(to_napi_err)
    }

    #[napi]
    pub fn get_inactive_features_count(&self) -> Result<u32> {
        let count = self.inner.inactive().len();
        u32::try_from(count).map_err(to_napi_err)
    }
}
