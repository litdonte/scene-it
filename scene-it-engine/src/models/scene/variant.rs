use serde::{Deserialize, Serialize};

use crate::models::{
    HasMetadata, Id,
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

    /// Creates a new variant with the same content as this one.
    ///
    /// The heading, elements, and summary are copied. The ID and metadata are
    /// new, since the copy is a separate variant whose history starts now.
    ///
    /// This differs from `clone`, which keeps the ID and metadata and so
    /// produces the same variant twice.
    pub fn duplicate(&self) -> Self {
        Self {
            id: Id::new(),
            heading: self.heading.clone(),
            elements: self.elements.clone(),
            summary: self.summary.clone(),
            metadata: Metadata::new(),
        }
    }
}

impl HasMetadata for SceneVariant {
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
        HasMetadata,
        scene::SceneVariant,
        scene_element::{
            CameraLocation, SceneAction, SceneElement, SceneHeading, SceneLocation, SceneTimeOfDay,
        },
        summary::Summary,
    };

    #[test]
    fn test_duplicating_a_variant_works() {
        // Arrange
        let mut original_variant = SceneVariant::new();
        original_variant.heading = Some(SceneHeading::new(
            CameraLocation::Interior,
            SceneLocation::new("Classroom").unwrap(),
            SceneTimeOfDay::Morning,
        ));
        original_variant.touch();
        original_variant.elements.push(SceneElement::Action(
            SceneAction::new("Some mock action for a test scene").unwrap(),
        ));
        original_variant.touch();
        original_variant.summary =
            Summary::new("A test scene in a classroom in the morning").unwrap();
        original_variant.touch();
        // Act
        let duplicate_variant = original_variant.duplicate();
        // Assert
        assert_eq!(original_variant.heading(), duplicate_variant.heading());
        assert_eq!(original_variant.elements(), duplicate_variant.elements());
        assert_eq!(original_variant.summary(), duplicate_variant.summary());
        assert_ne!(original_variant.id(), duplicate_variant.id());
        assert_eq!(duplicate_variant.metadata().version, 1);
    }
}
