use std::collections::{HashMap, hash_map::Entry};

use serde::{Deserialize, Serialize};

use crate::models::{HasMetadata, Id, metadata::Metadata, summary::Summary};

mod draft;
mod variant;

pub use draft::DraftedScene;
pub use variant::SceneVariant;

/// Errors that can occur while changing a [`Scene`]'s variants.
///
/// Each error carries the IDs the narrative reports, so the narrative can map
/// it without adding context of its own.
#[derive(Debug, Serialize, PartialEq)]
pub enum SceneError {
    /// `variant` is already the scene's active variant.
    VariantAlreadyActive {
        scene: Id<Scene>,
        variant: Id<SceneVariant>,
    },
    /// The scene has no variant with this ID.
    UnknownVariant {
        scene: Id<Scene>,
        variant: Id<SceneVariant>,
    },
    /// The scene already has a variant with this ID.
    ///
    /// The existing variant is left as it was, never overwritten.
    VariantAlreadyExists(Id<SceneVariant>),
}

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

    /// Adds `variant` to this scene, leaving the active variant unchanged.
    ///
    /// Does not touch the scene's metadata. The narrative decides what a
    /// change means and touches metadata itself.
    ///
    /// # Errors
    ///
    /// Returns [`SceneError::VariantAlreadyExists`] if this scene already has
    /// a variant with the same ID. Nothing changes in that case, so an
    /// existing variant is never overwritten.
    pub fn add_variant(&mut self, variant: SceneVariant) -> Result<(), SceneError> {
        match self.variants.entry(variant.id()) {
            Entry::Vacant(entry) => {
                entry.insert(variant);
                Ok(())
            }
            Entry::Occupied(entry) => Err(SceneError::VariantAlreadyExists(*entry.key())),
        }
    }

    /// Makes `variant` the active variant, the one a draft uses.
    ///
    /// Does not return the previous active variant. A caller that needs it
    /// reads [`Scene::active_variant`] before calling.
    ///
    /// Does not touch the scene's metadata. The narrative decides what a
    /// change means and touches metadata itself.
    ///
    /// # Errors
    ///
    /// Returns [`SceneError::UnknownVariant`] if this scene has no variant
    /// with that ID.
    ///
    /// Returns [`SceneError::VariantAlreadyActive`] if `variant` is already
    /// the active variant.
    ///
    /// Nothing changes on either error.
    pub fn set_active_variant(&mut self, variant: Id<SceneVariant>) -> Result<(), SceneError> {
        if !self.variants.contains_key(&variant) {
            return Err(SceneError::UnknownVariant {
                scene: self.id,
                variant,
            });
        }

        if self.active_variant == variant {
            return Err(SceneError::VariantAlreadyActive {
                scene: self.id,
                variant,
            });
        }

        self.active_variant = variant;

        Ok(())
    }

    /// Copies `variant` into a new variant of this scene and returns the
    /// copy's ID.
    ///
    /// What the copy keeps and what starts fresh is decided by
    /// [`SceneVariant::duplicate`]. The original and the active variant are
    /// both unchanged.
    ///
    /// Does not touch the scene's metadata. The narrative decides what a
    /// change means and touches metadata itself.
    ///
    /// # Errors
    ///
    /// Returns [`SceneError::UnknownVariant`] if this scene has no variant
    /// with that ID.
    ///
    /// Returns [`SceneError::VariantAlreadyExists`] if the copy's generated
    /// ID is already in use, which should never happen in practice.
    ///
    /// Nothing changes on either error.
    pub fn duplicate_variant(
        &mut self,
        variant: Id<SceneVariant>,
    ) -> Result<Id<SceneVariant>, SceneError> {
        let Some(original) = self.variants.get(&variant) else {
            return Err(SceneError::UnknownVariant {
                scene: self.id(),
                variant,
            });
        };

        let duplicate = original.duplicate();
        let duplicate_id = duplicate.id();

        self.add_variant(duplicate)?;

        Ok(duplicate_id)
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
mod tests {
    use crate::models::{
        Scene,
        scene::{SceneError, SceneVariant},
    };

    #[test]
    fn test_adding_a_variant_to_a_scene_works() {
        // Arrange
        let mut test_scene = Scene::new();
        let variant = SceneVariant::new();
        let variant_id = variant.id();
        let original_active_variant = test_scene.active_variant();
        // Act & Assert
        assert!(test_scene.add_variant(variant).is_ok());
        assert!(test_scene.has_variant(&variant_id));
        assert_eq!(test_scene.active_variant(), original_active_variant);
        assert_eq!(test_scene.variants().len(), 2);
    }

    #[test]
    fn test_a_duplicate_variant_id_is_refused() {
        // Arrange
        let mut test_scene = Scene::new();
        let duplicate_variant = test_scene
            .variants()
            .get(&test_scene.active_variant())
            .cloned()
            .unwrap();
        let duplicate_id = duplicate_variant.id();
        // Act & Assert
        assert_eq!(
            test_scene.add_variant(duplicate_variant),
            Err(SceneError::VariantAlreadyExists(duplicate_id))
        );
        assert_eq!(test_scene.variants().len(), 1);
    }

    #[test]
    fn test_swapping_a_variant_to_the_active_variant_works() {
        // Arrange
        let mut scene = Scene::new();
        let new_active = SceneVariant::new();
        let new_active_id = new_active.id();
        // Act & Assert
        assert!(scene.add_variant(new_active).is_ok());
        assert_eq!(scene.set_active_variant(new_active_id), Ok(()));
        assert_eq!(scene.active_variant(), new_active_id);
    }

    #[test]
    fn test_assigning_an_unknown_variant_as_active_variant_returns_an_error() {
        // Arrange
        let mut scene = Scene::new();
        let new_variant = SceneVariant::new();
        let original_active = scene.active_variant();
        // Act & Assert
        assert_eq!(
            scene.set_active_variant(new_variant.id()),
            Err(SceneError::UnknownVariant {
                scene: scene.id(),
                variant: new_variant.id()
            })
        );
        assert_eq!(scene.active_variant(), original_active);
    }

    #[test]
    fn test_reassigning_current_active_variant_as_active_variant_returns_an_error() {
        // Arrange
        let mut scene = Scene::new();
        let current_active = scene.active_variant();
        // Act & Assert
        assert_eq!(
            scene.set_active_variant(current_active),
            Err(SceneError::VariantAlreadyActive {
                scene: scene.id(),
                variant: current_active
            })
        );
    }

    #[test]
    fn test_duplicating_an_unknown_variant_returns_an_error() {
        // Arrange
        let mut scene = Scene::new();
        let new_variant = SceneVariant::new();
        // Act & Assert
        assert_eq!(
            scene.duplicate_variant(new_variant.id()),
            Err(SceneError::UnknownVariant {
                scene: scene.id(),
                variant: new_variant.id()
            })
        );
    }
}
