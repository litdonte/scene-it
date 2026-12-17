use serde::{Deserialize, Serialize};

use crate::models::{
    Id,
    metadata::Metadata,
    scene_element::{SceneElement, SceneHeading},
    summary::Summary,
};

#[derive(Debug, PartialEq, Eq, Clone, Serialize, Deserialize)]
pub struct SceneVariant {
    id: Id<Self>,
    heading: Option<SceneHeading>,
    elements: Vec<SceneElement>,
    summary: Summary,
    metadata: Metadata,
}

impl SceneVariant {
    pub fn new() -> Self {
        Self {
            id: Id::new(),
            heading: None,
            elements: Vec::new(),
            summary: Summary::default(),
            metadata: Metadata::new(),
        }
    }

    pub fn id(&self) -> Id<Self> {
        self.id
    }

    pub fn heading(&self) -> &Option<SceneHeading> {
        &self.heading
    }

    pub fn elements(&self) -> &Vec<SceneElement> {
        &self.elements
    }

    pub fn summary(&self) -> &Summary {
        &self.summary
    }
}
