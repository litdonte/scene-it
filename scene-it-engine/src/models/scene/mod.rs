use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::models::{HasMetadata, Id, metadata::Metadata, summary::Summary};

mod draft;
mod variant;

pub use draft::DraftedScene;
pub use variant::SceneVariant;

/// A beat in the story, holding one or more versions of how it is written.
///
/// Each version is a [`SceneVariant`]. Keeping them together lets a writer try
/// a scene different ways without losing any of them. Exactly one variant is
/// active at a time, and that is the one a draft uses.
///
/// A scene holds content only. Where it sits in the story, what could come
/// after it, and what does come after it all live in the scene graph.
#[derive(Debug, PartialEq, Eq, Clone, Serialize, Deserialize)]
pub struct Scene {
    /// The scene's unique ID.
    id: Id<Self>,
    /// The variant used when this scene appears in a draft.
    active_variant: Id<SceneVariant>,
    /// Every version of this scene, keyed by ID.
    variants: HashMap<Id<SceneVariant>, SceneVariant>,
    /// Creation and modification tracking for the scene.
    metadata: Metadata,
}

impl Scene {
    /// Creates a scene with one empty variant, which is also the active one.
    pub fn new() -> Self {
        let variant = SceneVariant::new();

        Self {
            id: Id::new(),
            active_variant: variant.id(),
            variants: HashMap::from([(variant.id(), variant)]),
            metadata: Metadata::new(),
        }
    }

    /// Returns the scene's ID.
    pub fn id(&self) -> Id<Self> {
        self.id
    }

    /// Returns the summary of the active variant.
    ///
    /// Falls back to a placeholder summary if the active variant is missing,
    /// which can only happen if the scene's own data is inconsistent.
    pub fn summary(&self) -> Summary {
        self.variants
            .get(&self.active_variant)
            .map(|var| var.summary().clone())
            .unwrap_or_else(|| {
                Summary::new("Summary not available.").expect("Fallback summary is valid")
            })
    }

    /// Returns every variant of this scene, keyed by ID.
    pub fn variants(&self) -> &HashMap<Id<SceneVariant>, SceneVariant> {
        &self.variants
    }

    /// Returns an iterator over the IDs of every variant of this scene.
    pub fn variant_ids(&self) -> impl Iterator<Item = &Id<SceneVariant>> {
        self.variants.keys()
    }

    /// Returns `true` if `variant_id` is one of this scene's variants.
    pub fn has_variant(&self, variant_id: &Id<SceneVariant>) -> bool {
        self.variants.contains_key(variant_id)
    }

    /// Returns the ID of the active variant, the one a draft uses.
    pub fn active_variant(&self) -> Id<SceneVariant> {
        self.active_variant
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
