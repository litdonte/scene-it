use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::models::{
    HasMetadata, Id, metadata::Metadata, scene::variant::SceneVariant, summary::Summary,
};

mod draft;
mod variant;

#[derive(Debug, PartialEq, Eq, Clone, Serialize, Deserialize)]
pub struct Scene {
    id: Id<Self>,
    active_variant: Id<SceneVariant>,
    variants: HashMap<Id<SceneVariant>, SceneVariant>,
    metadata: Metadata,
}

impl Scene {
    pub fn new() -> Self {
        let variant = SceneVariant::new();

        Self {
            id: Id::new(),
            active_variant: variant.id(),
            variants: HashMap::from([(variant.id(), variant)]),
            metadata: Metadata::new(),
        }
    }

    pub fn id(&self) -> Id<Self> {
        self.id
    }

    pub fn summary(&self) -> Summary {
        self.variants
            .get(&self.active_variant)
            .map(|var| var.summary().clone())
            .unwrap_or_else(|| {
                Summary::new("Summary not available.").expect("Fallback summary is valid")
            })
    }

    pub fn variants(&self) -> &HashMap<Id<SceneVariant>, SceneVariant> {
        &self.variants
    }

    pub fn variant_ids(&self) -> impl Iterator<Item = &Id<SceneVariant>> {
        self.variants.keys().clone()
    }

    pub fn has_variant(&self, variant_id: &Id<SceneVariant>) -> bool {
        self.variants.contains_key(variant_id)
    }

    pub fn active_variant(&self) -> &Id<SceneVariant> {
        &self.active_variant
    }
}

impl HasMetadata for Scene {
    fn metadata(&self) -> &Metadata {
        &self.metadata
    }
    fn metadata_mut(&mut self) -> &mut Metadata {
        &mut self.metadata
    }
}

#[cfg(test)]
mod tests {}
