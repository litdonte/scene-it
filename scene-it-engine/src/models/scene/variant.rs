use serde::{Deserialize, Serialize};

use crate::models::{
    Id,
    metadata::Metadata,
    scene_element::{SceneElement, SceneHeading},
    summary::Summary,
};

/// One version of how a scene is written.
///
/// A variant is pure content: a heading, the elements of the scene, and a
/// summary. It says nothing about where the scene sits in the story. That
/// belongs to the scene graph, and which version of a scene comes next is
/// the writer's choice, never something inferred from a variant's content.
#[derive(Debug, PartialEq, Eq, Clone, Serialize, Deserialize)]
pub struct SceneVariant {
    /// The variant's unique ID.
    id: Id<Self>,
    /// The scene heading for this version, if one has been written. Alternate
    /// versions of a beat may take place in different locations.
    heading: Option<SceneHeading>,
    /// The content of this version, in order.
    elements: Vec<SceneElement>,
    /// A short description of this version, for the writer's workbench.
    summary: Summary,
    /// Creation and modification tracking for this version.
    metadata: Metadata,
}

impl SceneVariant {
    /// Creates an empty variant with no heading, no elements, and a default
    /// summary.
    pub fn new() -> Self {
        Self {
            id: Id::new(),
            heading: None,
            elements: Vec::new(),
            summary: Summary::default(),
            metadata: Metadata::new(),
        }
    }

    /// Returns the variant's ID.
    pub fn id(&self) -> Id<Self> {
        self.id
    }

    /// Returns the heading, or `None` if one has not been written.
    pub fn heading(&self) -> Option<&SceneHeading> {
        self.heading.as_ref()
    }

    /// Returns the content of this version, in order.
    pub fn elements(&self) -> &[SceneElement] {
        &self.elements
    }

    /// Returns the summary of this version.
    pub fn summary(&self) -> &Summary {
        &self.summary
    }
}
