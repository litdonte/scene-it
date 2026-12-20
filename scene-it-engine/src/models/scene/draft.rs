use serde::Serialize;

use super::SceneVariant;
use crate::models::{
    Id, Scene,
    scene_element::{SceneElement, SceneHeading},
};

/// One scene as it appears in a draft: the scene's active variant, copied out
/// at the moment the draft was built.
///
/// A drafted scene owns its data rather than borrowing it from the narrative.
/// That makes a draft a snapshot: it can be exported, sent to a consumer, or
/// kept while the writer goes on editing, and later edits do not change it.
///
/// It carries only what a script needs. A variant's summary and metadata
/// belong to the writer's workbench, not the script, so they are left out.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DraftedScene {
    /// The scene this entry was drafted from.
    scene: Id<Scene>,
    /// The variant that was active when the draft was built.
    variant: Id<SceneVariant>,
    /// The variant's heading, if it has one.
    heading: Option<SceneHeading>,
    /// The variant's content, in order.
    elements: Vec<SceneElement>,
}

impl DraftedScene {
    /// Creates a drafted scene, copying the heading and elements it is given.
    ///
    /// Takes borrowed values because a drafted scene is always built from a
    /// live variant, and it is the drafted scene's job to keep its own copy.
    pub fn new(
        scene: Id<Scene>,
        variant: Id<SceneVariant>,
        heading: Option<&SceneHeading>,
        elements: &[SceneElement],
    ) -> Self {
        Self {
            scene,
            variant,
            heading: heading.cloned(),
            elements: elements.to_vec(),
        }
    }

    /// Returns the ID of the scene this entry was drafted from.
    pub fn scene_id(&self) -> Id<Scene> {
        self.scene
    }

    /// Returns the ID of the variant that was active when the draft was built.
    pub fn variant_id(&self) -> Id<SceneVariant> {
        self.variant
    }

    /// Returns the heading, or `None` if the variant had none.
    pub fn heading(&self) -> Option<&SceneHeading> {
        self.heading.as_ref()
    }

    /// Returns the content of the scene, in order.
    pub fn elements(&self) -> &[SceneElement] {
        &self.elements
    }
}
