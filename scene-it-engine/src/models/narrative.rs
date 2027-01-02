use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::models::{
    HasMetadata, Id, Scene,
    scene::{DraftedScene, SceneError, SceneVariant},
    scene_graph::{SceneGraph, SceneGraphError, SceneRemovalDetails, SuccessorUpdateDetails},
};

/// Errors that can occur while mutating or querying a [`Narrative`].
#[derive(Debug, Serialize, PartialEq)]
pub enum NarrativeError {
    /// A lower-level [`SceneGraphError`] occurred while updating the scene graph.
    ///
    /// Only graph errors with no narrative equivalent arrive here: an invalid
    /// move, or a link or move that would create a cycle. Unknown scenes,
    /// missing edges, and non-root draft starts are mapped to
    /// [`NarrativeError::UnknownScene`], [`NarrativeError::UnknownEdge`], and
    /// [`NarrativeError::NotARoot`], so a consumer handles each in one place
    /// whichever layer detected it.
    Graph(SceneGraphError),
    /// The referenced scene does not exist in the narrative.
    UnknownScene(Id<Scene>),
    /// No edge connects `src` to `dest`.
    ///
    /// Returned when unlinking an edge that is not there, and when choosing
    /// `dest` as the successor of `src` without an edge between them. The
    /// graph treats removing an absent edge as a no-op; here it means the
    /// caller asked to remove an edge it believed existed, so its view has
    /// diverged from the engine.
    UnknownEdge { src: Id<Scene>, dest: Id<Scene> },
    /// An edge already connects the two scenes.
    ScenesAlreadyLinked { src: Id<Scene>, dest: Id<Scene> },
    /// A scene with this ID has already been added to the narrative.
    SceneAlreadyExists(Id<Scene>),
    /// A newly created variant's ID is already used by another variant of the
    /// scene.
    ///
    /// Mapped from [`SceneError::VariantAlreadyExists`]. Can occur when adding
    /// or duplicating a variant.
    ///
    /// The engine creates variant IDs itself, so a caller cannot cause this.
    /// It means a freshly generated ID collided with an existing one, which
    /// should never happen in practice. Nothing was changed and the
    /// narrative's state is still trustworthy, so unlike
    /// [`NarrativeError::InconsistentState`], a consumer can simply retry. A
    /// retry generates a new ID.
    VariantAlreadyExists(Id<SceneVariant>),
    /// The scene is already registered as a root entry point.
    RootAlreadyExists(Id<Scene>),
    /// The scene is not currently registered as a root entry point.
    RootAlreadyRemoved(Id<Scene>),
    /// A draft was requested from a scene that is not a root entry point.
    ///
    /// A draft is always the full story from an entry point, so it can only
    /// start at a root.
    NotARoot(Id<Scene>),
    /// The scene bank and the scene graph disagree about this scene.
    ///
    /// Unlike the other variants, this does not mean the request was invalid.
    /// It means the narrative's own state is no longer trustworthy, so a
    /// consumer should reload rather than retry.
    InconsistentState(Id<Scene>),
    /// `successor` is already the chosen successor of `scene`.
    ///
    /// The graph treats this as a no-op. Here it means the caller asked for a
    /// change it believed was needed, so its view has diverged from the engine.
    SuccessorAlreadySet {
        scene: Id<Scene>,
        successor: Id<Scene>,
    },
    /// The scene has no chosen successor to clear.
    NoSuccessor(Id<Scene>),
    /// The scene has no variant with this ID.
    ///
    /// Mapped from [`SceneError::UnknownVariant`].
    UnknownVariant {
        scene: Id<Scene>,
        variant: Id<SceneVariant>,
    },
    /// `variant` is already the scene's active variant.
    ///
    /// Mapped from [`SceneError::VariantAlreadyActive`]. Like
    /// [`NarrativeError::SuccessorAlreadySet`], it means the caller asked for
    /// a change it believed was needed, so its view has diverged from the
    /// engine.
    VariantAlreadyActive {
        scene: Id<Scene>,
        variant: Id<SceneVariant>,
    },
}

impl From<SceneGraphError> for NarrativeError {
    fn from(value: SceneGraphError) -> Self {
        match value {
            SceneGraphError::UnknownEdge { src, dest } => NarrativeError::UnknownEdge { src, dest },
            SceneGraphError::NotARoot(id) => NarrativeError::NotARoot(id),
            SceneGraphError::UnknownScene(id) => NarrativeError::UnknownScene(id),
            SceneGraphError::InvalidMove { .. } | SceneGraphError::CycleDetected { .. } => {
                NarrativeError::Graph(value)
            }
        }
    }
}

impl From<SceneError> for NarrativeError {
    fn from(value: SceneError) -> Self {
        match value {
            SceneError::UnknownVariant { scene, variant } => {
                NarrativeError::UnknownVariant { scene, variant }
            }
            SceneError::VariantAlreadyActive { scene, variant } => {
                NarrativeError::VariantAlreadyActive { scene, variant }
            }
            SceneError::VariantAlreadyExists(variant) => {
                NarrativeError::VariantAlreadyExists(variant)
            }
        }
    }
}

/// A structural change to a [`Narrative`], emitted as the result of a mutating operation.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub enum NarrativeUpdate {
    /// A scene was added to the narrative, with no edges and no root status.
    SceneAdded(Id<Scene>),
    /// A scene was removed, along with the edges, root status, and successor
    /// choices listed in the details.
    SceneRemoved {
        scene: Id<Scene>,
        details: SceneRemovalDetails,
    },
    /// A scene moved from being a child of `src` to being a child of `dest`.
    ///
    /// `successor_update` is set when `src` had chosen `scene` as its
    /// successor. That choice is cleared, since its edge no longer exists.
    SceneMoved {
        scene: Id<Scene>,
        src: Id<Scene>,
        dest: Id<Scene>,
        successor_update: Option<SuccessorUpdateDetails>,
    },
    /// A directed link from `src` to `dest` was created.
    ScenesLinked { src: Id<Scene>, dest: Id<Scene> },
    /// A directed link from `src` to `dest` was removed.
    ///
    /// `successor_update` is set when `src` had chosen `dest` as its
    /// successor. That choice is cleared along with the link.
    ScenesUnlinked {
        src: Id<Scene>,
        dest: Id<Scene>,
        successor_update: Option<SuccessorUpdateDetails>,
    },
    /// A scene was marked as a root entry point.
    SceneSetAsRoot(Id<Scene>),
    /// A scene was unmarked as a root entry point.
    SceneRemovedAsRoot(Id<Scene>),
    /// A scene's chosen successor was set, replaced, or cleared.
    ///
    /// The details carry both the previous and current successor, so a
    /// consumer can drop the old choice and show the new one.
    SuccessorChanged(SuccessorUpdateDetails),
    /// An empty variant was added to `scene`.
    ///
    /// The scene's active variant is unchanged, so drafts are unaffected
    /// until the writer chooses the new variant.
    VariantAdded {
        scene: Id<Scene>,
        variant: Id<SceneVariant>,
    },
    /// A different variant became `scene`'s active variant.
    ///
    /// Carries both the previous and current variant, so a consumer can
    /// unmark the old one and mark the new one. Drafts that include `scene`
    /// now use `current`.
    ActiveVariantChanged {
        scene: Id<Scene>,
        current: Id<SceneVariant>,
        previous: Id<SceneVariant>,
    },
    /// One of `scene`'s variants was copied into a new variant.
    ///
    /// `variant` is the ID of the copy, not of the variant it was copied
    /// from. The scene's active variant is unchanged, so drafts are
    /// unaffected until the writer chooses the copy.
    VariantDuplicated {
        scene: Id<Scene>,
        variant: Id<SceneVariant>,
    },
}

/// The set of scenes and their relationships that make up a story.
///
/// A `Narrative` combines scene data (the `scenes` bank) with a [`SceneGraph`]
/// that tracks ordering, branching, entry points, and each scene's chosen
/// successor, keeping the two in sync as scenes are added, removed, linked,
/// and reordered. It also manages each scene's variants and builds drafts:
/// the story from a root to its end, using each scene's active variant.
///
/// The graph stores only scene IDs and cannot reach scene data, so every
/// mutation here coordinates both: the graph reports whether anything changed,
/// and the narrative translates that into an update and the metadata touches
/// it implies. The narrative is the only producer of [`NarrativeUpdate`].
///
/// A request whose effect already holds is an error here rather than a quiet
/// no-op. Every ID a caller holds originated from this engine, so an ID that
/// does not resolve, or an edge that is not there, means the caller's view
/// has diverged, which is worth surfacing.
#[derive(Debug, Serialize, Deserialize, Default)]
pub struct Narrative {
    graph: SceneGraph,
    scenes: HashMap<Id<Scene>, Scene>,
}

impl Narrative {
    /// Adds a new scene to the narrative.
    ///
    /// Registers the scene in the scene bank and as a node in the
    /// [`SceneGraph`], with no edges and no root status.
    ///
    /// A new scene has no prior metadata to touch, so nothing is touched here.
    ///
    /// # Errors
    ///
    /// Returns [`NarrativeError::SceneAlreadyExists`] if a scene with this ID
    /// is already in the narrative.
    ///
    /// Returns [`NarrativeError::InconsistentState`] if the graph already knows
    /// a scene the bank does not have.
    pub fn add_scene(&mut self, scene: Scene) -> Result<NarrativeUpdate, NarrativeError> {
        if self.scenes.contains_key(&scene.id()) {
            return Err(NarrativeError::SceneAlreadyExists(scene.id()));
        }

        let scene_id = scene.id();

        if !self.graph.add_scene(scene_id) {
            return Err(NarrativeError::InconsistentState(scene_id));
        }

        self.scenes.insert(scene_id, scene);

        Ok(NarrativeUpdate::SceneAdded(scene_id))
    }

    /// Removes a scene from the narrative and its scene graph.
    ///
    /// Coordinates a deletion across both layers:
    ///
    /// - The scene is removed from the scene bank
    /// - The scene, every edge into or out of it, its root status, and every
    ///   successor choice that followed one of those edges are removed from
    ///   the [`SceneGraph`]
    ///
    /// The returned [`SceneRemovalDetails`] carries what came off with it, so a
    /// consumer can drop the node, its connections, and the successor choices
    /// they carried in one operation.
    ///
    /// # Errors
    ///
    /// Returns [`NarrativeError::UnknownScene`] if the scene is not in the
    /// narrative. Nothing is mutated in that case.
    ///
    /// Returns [`NarrativeError::InconsistentState`] if the scene is in the
    /// bank but not in the graph.
    ///
    /// # Side Effects
    ///
    /// Touches metadata for every scene that lost an edge.
    pub fn remove_scene(&mut self, scene: Id<Scene>) -> Result<NarrativeUpdate, NarrativeError> {
        if !self.scenes.contains_key(&scene) {
            return Err(NarrativeError::UnknownScene(scene));
        }

        let Some(details) = self.graph.remove_scene(scene) else {
            return Err(NarrativeError::InconsistentState(scene));
        };

        let touched: Vec<_> = details
            .edges
            .iter()
            .flat_map(|edge| [edge.src, edge.dest])
            .filter(|id| *id != scene)
            .collect();

        for id in touched {
            self.touch(id);
        }

        self.scenes.remove(&scene);

        Ok(NarrativeUpdate::SceneRemoved { scene, details })
    }

    /// Marks a scene as a root entry point in the scene graph.
    ///
    /// Root scenes are valid starting points for traversal.
    ///
    /// # Errors
    ///
    /// Returns [`NarrativeError::UnknownScene`] if the scene is not in the
    /// graph.
    ///
    /// Returns [`NarrativeError::RootAlreadyExists`] if the scene is already
    /// registered as a root.
    ///
    /// # Side Effects
    ///
    /// Touches the scene's metadata.
    pub fn set_scene_as_root(
        &mut self,
        scene: Id<Scene>,
    ) -> Result<NarrativeUpdate, NarrativeError> {
        if !self.graph.add_root(scene)? {
            return Err(NarrativeError::RootAlreadyExists(scene));
        }

        self.touch(scene);
        Ok(NarrativeUpdate::SceneSetAsRoot(scene))
    }

    /// Unmarks a scene as a root entry point in the scene graph.
    ///
    /// # Errors
    ///
    /// Returns [`NarrativeError::UnknownScene`] if the scene is not in the
    /// narrative.
    ///
    /// Returns [`NarrativeError::RootAlreadyRemoved`] if the scene is not
    /// currently registered as a root.
    ///
    /// # Side Effects
    ///
    /// Touches the scene's metadata.
    pub fn remove_scene_as_root(
        &mut self,
        scene: Id<Scene>,
    ) -> Result<NarrativeUpdate, NarrativeError> {
        if !self.scenes.contains_key(&scene) {
            return Err(NarrativeError::UnknownScene(scene));
        }

        if !self.graph.remove_root(scene)? {
            return Err(NarrativeError::RootAlreadyRemoved(scene));
        }

        self.touch(scene);

        Ok(NarrativeUpdate::SceneRemovedAsRoot(scene))
    }

    /// Creates a directed link from `src` to `dest`.
    ///
    /// `dest` becomes a possible next scene after `src`. Both scenes must
    /// already exist in the narrative.
    ///
    /// # Errors
    ///
    /// Returns [`NarrativeError::UnknownScene`] if either scene is not in the
    /// graph.
    ///
    /// Returns [`NarrativeError::ScenesAlreadyLinked`] if the edge already
    /// exists.
    ///
    /// Returns [`NarrativeError::Graph`] with [`SceneGraphError::CycleDetected`]
    /// if the link would create a loop, meaning `dest` can already reach
    /// `src`. This includes linking a scene to itself.
    ///
    /// # Side Effects
    ///
    /// Touches metadata for both scenes. Nothing is touched if the link is
    /// refused.
    pub fn link_scenes(
        &mut self,
        src: Id<Scene>,
        dest: Id<Scene>,
    ) -> Result<NarrativeUpdate, NarrativeError> {
        if !self.graph.add_edge(src, dest)? {
            return Err(NarrativeError::ScenesAlreadyLinked { src, dest });
        }

        self.touch(src);
        self.touch(dest);

        Ok(NarrativeUpdate::ScenesLinked { src, dest })
    }

    /// Removes the directed link from `src` to `dest`.
    ///
    /// Disconnects `dest` as a possible next scene after `src`, leaving both
    /// scenes and their other connections in place. If `src` had chosen `dest`
    /// as its successor, that choice is cleared too, and the returned update
    /// reports it.
    ///
    /// # Errors
    ///
    /// Returns [`NarrativeError::UnknownScene`] if either scene is not in the
    /// graph.
    ///
    /// Returns [`NarrativeError::UnknownEdge`] if both exist but no edge
    /// connects them.
    ///
    /// # Side Effects
    ///
    /// Touches metadata for both scenes.
    ///
    /// # Use Cases
    ///
    /// - Removing an optional or branching story path
    /// - Reworking story flow without deleting scenes
    /// - Allowing users to manually prune narrative branches
    pub fn unlink_scenes(
        &mut self,
        src: Id<Scene>,
        dest: Id<Scene>,
    ) -> Result<NarrativeUpdate, NarrativeError> {
        let Some(result) = self.graph.remove_edge(src, dest)? else {
            return Err(NarrativeError::UnknownEdge { src, dest });
        };

        self.touch(src);
        self.touch(dest);

        Ok(NarrativeUpdate::ScenesUnlinked {
            src,
            dest,
            successor_update: result.successor_update,
        })
    }

    /// Moves a scene from one parent to another.
    ///
    /// Changes structure only; no scene content is modified. If `src` had
    /// chosen `scene` as its successor, that choice is cleared, since the edge
    /// it followed is gone, and the returned update reports it.
    ///
    /// # Errors
    ///
    /// Returns [`NarrativeError::UnknownScene`] if any of the three scenes is
    /// not in the graph.
    ///
    /// Returns [`NarrativeError::Graph`] wrapping the underlying
    /// [`SceneGraphError`] if `scene` is not a child of `src`, or if the move
    /// would create a cycle.
    ///
    /// The graph is left unchanged on any error, successor choices included.
    ///
    /// # Side Effects
    ///
    /// Touches metadata for the moved scene and both parents.
    pub fn move_scene(
        &mut self,
        scene: Id<Scene>,
        src: Id<Scene>,
        dest: Id<Scene>,
    ) -> Result<NarrativeUpdate, NarrativeError> {
        let updates = self.graph.move_scene(scene, src, dest)?;
        self.touch(scene);
        self.touch(src);
        self.touch(dest);
        Ok(NarrativeUpdate::SceneMoved {
            scene,
            src,
            dest,
            successor_update: updates,
        })
    }

    /// Chooses `dest` as the scene that comes next after `src`.
    ///
    /// Replaces any existing choice for `src`. The returned update carries the
    /// previous successor, if there was one, so a consumer can drop it.
    ///
    /// # Errors
    ///
    /// Returns [`NarrativeError::UnknownScene`] if either scene is not in the
    /// graph.
    ///
    /// Returns [`NarrativeError::UnknownEdge`] if no edge connects `src` to
    /// `dest`. A successor can only be chosen from the scenes that could come
    /// next.
    ///
    /// Returns [`NarrativeError::SuccessorAlreadySet`] if `dest` is already
    /// the successor of `src`.
    ///
    /// # Side Effects
    ///
    /// Touches metadata for `src` only. Choosing a successor changes the
    /// structure of the scene that made the choice, not the scene it chose.
    pub fn set_successor(
        &mut self,
        src: Id<Scene>,
        dest: Id<Scene>,
    ) -> Result<NarrativeUpdate, NarrativeError> {
        if let Some(update) = self.graph.set_successor(src, dest)? {
            self.touch(src);
            return Ok(NarrativeUpdate::SuccessorChanged(update));
        }
        Err(NarrativeError::SuccessorAlreadySet {
            scene: src,
            successor: dest,
        })
    }

    /// Clears the chosen successor of `src`, making it the end of the draft.
    ///
    /// The edge to the former successor stays in place; only the choice is
    /// removed.
    ///
    /// # Errors
    ///
    /// Returns [`NarrativeError::UnknownScene`] if `src` is not in the graph.
    ///
    /// Returns [`NarrativeError::NoSuccessor`] if `src` has no successor to
    /// clear.
    ///
    /// # Side Effects
    ///
    /// Touches metadata for `src` only.
    pub fn clear_successor(&mut self, src: Id<Scene>) -> Result<NarrativeUpdate, NarrativeError> {
        if let Some(update) = self.graph.clear_successor(src)? {
            self.touch(src);
            return Ok(NarrativeUpdate::SuccessorChanged(update));
        }

        Err(NarrativeError::NoSuccessor(src))
    }

    /// Builds the draft that starts at `root`.
    ///
    /// Follows each scene's chosen successor from `root` until a scene has
    /// none, and returns one [`DraftedScene`] per scene in that order, built
    /// from the scene's active variant. Edges that are not chosen successors
    /// are ignored.
    ///
    /// The walk always ends, since the scene graph cannot contain a loop.
    ///
    /// The draft is a snapshot. Each [`DraftedScene`] owns copies of what it
    /// needs, so the draft can be exported, sent to a consumer, or kept while
    /// the narrative goes on changing.
    ///
    /// # Errors
    ///
    /// Returns [`NarrativeError::UnknownScene`] if `root` is not in the graph.
    ///
    /// Returns [`NarrativeError::NotARoot`] if `root` is not a root entry
    /// point.
    ///
    /// Returns [`NarrativeError::InconsistentState`] if a scene in the draft
    /// is in the graph but missing from the bank, or if its active variant is
    /// missing from the scene.
    ///
    /// # Side Effects
    ///
    /// None. Building a draft touches no metadata and returns no update.
    pub fn draft(&self, root: Id<Scene>) -> Result<Vec<DraftedScene>, NarrativeError> {
        let order = self.graph.draft_order(root)?;

        order
            .into_iter()
            .map(|scene_id| {
                let scene = self
                    .scenes
                    .get(&scene_id)
                    .ok_or(NarrativeError::InconsistentState(scene_id))?;
                let active_variant_id = scene.active_variant();
                let active_variant = scene
                    .variants()
                    .get(&active_variant_id)
                    .ok_or(NarrativeError::InconsistentState(scene_id))?;

                Ok(DraftedScene::new(
                    scene_id,
                    active_variant_id,
                    active_variant.heading(),
                    active_variant.elements(),
                ))
            })
            .collect()
    }

    /// Adds a new, empty variant to a scene.
    ///
    /// The variant has no heading and no elements, and the narrative creates
    /// its ID. The scene's active variant does not change, so existing drafts
    /// read the same as before. The returned update carries the new variant's
    /// ID, which is how a caller learns it.
    ///
    /// Only the scene bank changes. The scene graph tracks scenes, not
    /// variants, so it is not involved.
    ///
    /// # Errors
    ///
    /// Returns [`NarrativeError::UnknownScene`] if the scene is not in the
    /// narrative.
    ///
    /// Returns [`NarrativeError::VariantAlreadyExists`] if the generated
    /// ID collides with an existing variant. Nothing is changed, and retrying
    /// is safe.
    ///
    /// # Side Effects
    ///
    /// Touches the scene's metadata. Nothing is touched if the request fails.
    pub fn add_variant(&mut self, scene_id: Id<Scene>) -> Result<NarrativeUpdate, NarrativeError> {
        let Some(scene) = self.scenes.get_mut(&scene_id) else {
            return Err(NarrativeError::UnknownScene(scene_id));
        };

        let variant = SceneVariant::new();
        let variant_id = variant.id();

        scene.add_variant(variant)?;

        scene.touch();

        Ok(NarrativeUpdate::VariantAdded {
            scene: scene_id,
            variant: variant_id,
        })
    }

    /// Makes `variant_id` the active variant of a scene.
    ///
    /// The scene's drafts use the new variant from now on. The previous
    /// variant stays in the scene, so the writer can switch back. The
    /// returned update carries both, so a consumer can show the change
    /// without asking for the scene again.
    ///
    /// Only the scene bank changes. The scene graph is not involved.
    ///
    /// # Errors
    ///
    /// Returns [`NarrativeError::UnknownScene`] if the scene is not in the
    /// narrative.
    ///
    /// Returns [`NarrativeError::UnknownVariant`] if the scene has no variant
    /// with that ID.
    ///
    /// Returns [`NarrativeError::VariantAlreadyActive`] if `variant_id` is
    /// already the active variant.
    ///
    /// # Side Effects
    ///
    /// Touches the scene's metadata. Nothing is touched if the request fails.
    pub fn set_active_variant(
        &mut self,
        scene_id: Id<Scene>,
        variant_id: Id<SceneVariant>,
    ) -> Result<NarrativeUpdate, NarrativeError> {
        let Some(scene) = self.scenes.get_mut(&scene_id) else {
            return Err(NarrativeError::UnknownScene(scene_id));
        };

        let previous_active_variant = scene.active_variant();
        scene.set_active_variant(variant_id)?;

        scene.touch();

        Ok(NarrativeUpdate::ActiveVariantChanged {
            scene: scene_id,
            current: variant_id,
            previous: previous_active_variant,
        })
    }

    /// Copies one of a scene's variants into a new variant.
    ///
    /// The copy starts with the same heading, elements, and summary as
    /// `variant_id`, but has its own ID and fresh metadata. The original is
    /// unchanged, so the writer can edit the copy without risking it. The
    /// returned update carries the copy's ID, which is how a caller learns it.
    ///
    /// The scene's active variant does not change, so existing drafts read
    /// the same as before, even when the active variant is the one copied.
    ///
    /// Only the scene bank changes. The scene graph is not involved.
    ///
    /// # Errors
    ///
    /// Returns [`NarrativeError::UnknownScene`] if the scene is not in the
    /// narrative.
    ///
    /// Returns [`NarrativeError::UnknownVariant`] if the scene has no variant
    /// with that ID.
    ///
    /// Returns [`NarrativeError::VariantAlreadyExists`] if the copy's
    /// generated ID collides with an existing variant. Nothing is changed,
    /// and retrying is safe.
    ///
    /// # Side Effects
    ///
    /// Touches the scene's metadata. Nothing is touched if the request fails.
    pub fn duplicate_variant(
        &mut self,
        scene_id: Id<Scene>,
        variant_id: Id<SceneVariant>,
    ) -> Result<NarrativeUpdate, NarrativeError> {
        let Some(scene) = self.scenes.get_mut(&scene_id) else {
            return Err(NarrativeError::UnknownScene(scene_id));
        };

        let duplicate_id = scene.duplicate_variant(variant_id)?;

        scene.touch();

        Ok(NarrativeUpdate::VariantDuplicated {
            scene: scene_id,
            variant: duplicate_id,
        })
    }

    /// Marks a scene as modified.
    ///
    /// Silently does nothing if the scene is not in the bank. Callers that
    /// need a missing scene reported check for it before mutating.
    fn touch(&mut self, scene: Id<Scene>) {
        if let Some(s) = self.scenes.get_mut(&scene) {
            s.touch();
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::models::{
        HasMetadata, Id, Scene,
        narrative::{Narrative, NarrativeError, NarrativeUpdate},
        scene::SceneVariant,
        scene_graph::SuccessorUpdateDetails,
    };

    fn version_of(narrative: &Narrative, scene: Id<Scene>) -> u32 {
        let scene = narrative.scenes.get(&scene).unwrap();
        scene.metadata().version
    }

    fn add_second_variant(narrative: &mut Narrative, scene: Id<Scene>) -> Id<SceneVariant> {
        match narrative
            .add_variant(scene)
            .expect("failed to add a second variant")
        {
            NarrativeUpdate::VariantAdded { variant, .. } => variant,
            other => panic!("expected VariantAdded, got {other:?}"),
        }
    }

    fn generate_narrative() -> (Narrative, Vec<Id<Scene>>) {
        let mut narrative = Narrative::default();
        let mut scene_ids = Vec::with_capacity(3);

        // Add scenes to narrative
        for _ in 0..3 {
            let scene = Scene::new();
            scene_ids.push(scene.id());
            narrative
                .add_scene(scene)
                .expect("failed to add scene to narrative");
        }

        // Link scenes (A -> B -> C)
        for i in 0..2 {
            narrative
                .link_scenes(scene_ids[i], scene_ids[i + 1])
                .expect("failed to link scenes in narrative generator");
        }

        (narrative, scene_ids)
    }

    fn generate_narrative_with_draft_path() -> (Narrative, Vec<Id<Scene>>) {
        let (mut narrative, scene_ids) = generate_narrative();

        narrative
            .set_scene_as_root(scene_ids[0])
            .expect("failed to set scene A as root");
        narrative
            .set_successor(scene_ids[0], scene_ids[1])
            .expect("failed to set scene B as successor to scene A");
        narrative
            .set_successor(scene_ids[1], scene_ids[2])
            .expect("failed to set scene C as successor to scene B");

        (narrative, scene_ids)
    }

    #[test]
    fn test_choosing_a_successor_returns_a_successor_changed_update() {
        // Arrange
        let (mut narrative, scene_ids) = generate_narrative();
        // Act
        let res = narrative.set_successor(scene_ids[0], scene_ids[1]);
        // Assert
        assert_eq!(
            res,
            Ok(NarrativeUpdate::SuccessorChanged(SuccessorUpdateDetails {
                scene: scene_ids[0],
                current: Some(scene_ids[1]),
                previous: None
            }))
        )
    }

    #[test]
    fn test_replacing_a_successor_with_a_valid_scene_returns_a_successor_update() {
        // Arrange
        let (mut narrative, scene_ids) = generate_narrative();
        narrative
            .link_scenes(scene_ids[0], scene_ids[2])
            .expect("failed to link scene A -> scene C");
        narrative
            .set_successor(scene_ids[0], scene_ids[1])
            .expect("failed to set scene B as a successor to scene A");
        // Act
        let res = narrative.set_successor(scene_ids[0], scene_ids[2]);
        // Assert
        assert_eq!(
            res,
            Ok(NarrativeUpdate::SuccessorChanged(SuccessorUpdateDetails {
                scene: scene_ids[0],
                current: Some(scene_ids[2]),
                previous: Some(scene_ids[1])
            }))
        )
    }

    #[test]
    fn test_choosing_a_preexisting_successor_returns_an_error() {
        // Arrange
        let (mut narrative, scene_ids) = generate_narrative();
        narrative
            .set_successor(scene_ids[0], scene_ids[1])
            .expect("failed to set scene B as a successor to scene A");
        // Act
        let res = narrative.set_successor(scene_ids[0], scene_ids[1]);
        // Assert
        assert_eq!(
            res,
            Err(NarrativeError::SuccessorAlreadySet {
                scene: scene_ids[0],
                successor: scene_ids[1]
            })
        )
    }

    #[test]
    fn test_choosing_a_successor_across_a_missing_edge_returns_an_error() {
        // Arrange
        let (mut narrative, scene_ids) = generate_narrative();
        // Act
        let res = narrative.set_successor(scene_ids[0], scene_ids[2]);
        // Assert
        assert_eq!(
            res,
            Err(NarrativeError::UnknownEdge {
                src: scene_ids[0],
                dest: scene_ids[2]
            })
        )
    }

    #[test]
    fn test_using_an_unknown_scene_returns_an_error() {
        // Arrange
        let (mut narrative, scene_ids) = generate_narrative();
        let scene = Scene::new();
        // Act
        let res1 = narrative.set_successor(scene_ids[0], scene.id());
        let res2 = narrative.set_successor(scene.id(), scene_ids[0]);
        // Assert
        assert_eq!(res1, Err(NarrativeError::UnknownScene(scene.id())));
        assert_eq!(res2, Err(NarrativeError::UnknownScene(scene.id())));
    }

    #[test]
    fn test_clearing_a_successor_returns_a_successor_update() {
        // Arrange
        let (mut narrative, scene_ids) = generate_narrative();
        narrative
            .set_successor(scene_ids[0], scene_ids[1])
            .expect("failed to set scene B as successor to scene A");
        // Act
        let res = narrative.clear_successor(scene_ids[0]);
        // Assert
        assert_eq!(
            res,
            Ok(NarrativeUpdate::SuccessorChanged(SuccessorUpdateDetails {
                scene: scene_ids[0],
                current: None,
                previous: Some(scene_ids[1])
            }))
        );
    }

    #[test]
    fn test_clearing_a_successor_that_is_not_set_returns_an_error() {
        // Arrange
        let (mut narrative, scene_ids) = generate_narrative();
        // Act
        let res = narrative.clear_successor(scene_ids[0]);
        // Assert
        assert_eq!(res, Err(NarrativeError::NoSuccessor(scene_ids[0])));
    }

    #[test]
    fn test_only_the_source_scene_metadata_is_updated_when_successor_is_set() {
        // Arrange
        let (mut narrative, scene_ids) = generate_narrative();
        let scene_a_pre_update_version = version_of(&narrative, scene_ids[0]);
        let scene_b_pre_update_version = version_of(&narrative, scene_ids[1]);
        // Act
        narrative
            .set_successor(scene_ids[0], scene_ids[1])
            .expect("failed to set scene B as successor to scene A");
        let scene_a_post_update_version = version_of(&narrative, scene_ids[0]);
        let scene_b_post_update_version = version_of(&narrative, scene_ids[1]);
        // Assert
        assert_eq!(scene_a_post_update_version, scene_a_pre_update_version + 1);
        assert_eq!(scene_b_pre_update_version, scene_b_post_update_version);
    }

    #[test]
    fn test_a_failed_request_does_not_update_metadata() {
        // Arrange
        let (mut narrative, scene_ids) = generate_narrative();
        narrative
            .set_successor(scene_ids[0], scene_ids[1])
            .expect("failed to set scene B as successor to scene A");
        let scene_a_pre_update_version = version_of(&narrative, scene_ids[0]);
        let scene_b_pre_update_version = version_of(&narrative, scene_ids[1]);
        // Act
        let res = narrative.set_successor(scene_ids[0], scene_ids[1]);
        let scene_a_post_update_version = version_of(&narrative, scene_ids[0]);
        let scene_b_post_update_version = version_of(&narrative, scene_ids[1]);
        // Assert
        assert_eq!(
            res,
            Err(NarrativeError::SuccessorAlreadySet {
                scene: scene_ids[0],
                successor: scene_ids[1]
            })
        );
        assert_eq!(scene_a_pre_update_version, scene_a_post_update_version);
        assert_eq!(scene_b_pre_update_version, scene_b_post_update_version);
    }

    #[test]
    fn test_linking_a_scene_that_creates_a_cycle_returns_an_error() {
        // Arrange
        let (mut narrative, scene_ids) = generate_narrative();
        // Act
        let res = narrative.link_scenes(scene_ids[1], scene_ids[0]);
        // Assert
        assert_eq!(
            res,
            Err(NarrativeError::Graph(
                crate::models::scene_graph::SceneGraphError::CycleDetected {
                    from: scene_ids[1],
                    to: scene_ids[0]
                }
            ))
        );
    }

    #[test]
    fn test_draft_follows_successors_and_uses_active_variants() {
        // Arrange
        let (narrative, scene_ids) = generate_narrative_with_draft_path();
        // Act
        let draft = narrative
            .draft(scene_ids[0])
            .expect("failed to build draft from scene A");
        // Assert
        let drafted_ids: Vec<_> = draft.iter().map(|entry| entry.scene_id()).collect();
        assert_eq!(drafted_ids, scene_ids);

        for entry in &draft {
            let scene = narrative.scenes.get(&entry.scene_id()).unwrap();
            assert_eq!(entry.variant_id(), scene.active_variant());
        }
    }

    #[test]
    fn test_building_a_draft_does_not_update_metadata() {
        // Arrange
        let (narrative, scene_ids) = generate_narrative_with_draft_path();
        let versions_before: Vec<_> = scene_ids
            .iter()
            .map(|id| version_of(&narrative, *id))
            .collect();
        // Act
        narrative
            .draft(scene_ids[0])
            .expect("failed to build draft from scene A");
        let versions_after: Vec<_> = scene_ids
            .iter()
            .map(|id| version_of(&narrative, *id))
            .collect();
        // Assert
        assert_eq!(versions_before, versions_after);
    }

    #[test]
    fn test_drafting_with_a_scene_missing_from_the_bank_returns_an_error() {
        // Arrange
        let (mut narrative, scene_ids) = generate_narrative_with_draft_path();
        narrative.scenes.remove(&scene_ids[1]);
        // Act
        let res = narrative.draft(scene_ids[0]);
        // Assert
        assert_eq!(res, Err(NarrativeError::InconsistentState(scene_ids[1])));
    }

    #[test]
    fn test_drafting_from_a_scene_that_is_not_a_root_returns_an_error() {
        // Arrange
        let (narrative, scene_ids) = generate_narrative_with_draft_path();
        // Act
        let res = narrative.draft(scene_ids[1]);
        // Assert
        assert_eq!(res, Err(NarrativeError::NotARoot(scene_ids[1])));
    }

    #[test]
    fn test_adding_a_scene_variant_works() {
        // Arrange
        let (mut narrative, scene_ids) = generate_narrative();
        let original_active = narrative
            .scenes
            .get(&scene_ids[0])
            .unwrap()
            .active_variant();
        // Act
        let update = narrative.add_variant(scene_ids[0]).unwrap();
        // Assert
        let new_variant_id = match update {
            NarrativeUpdate::VariantAdded { scene, variant } => {
                assert_eq!(scene, scene_ids[0]);
                variant
            }
            other => panic!("expected VariantAdded, got {other:?}"),
        };

        let scene = narrative.scenes.get(&scene_ids[0]).unwrap();
        assert_eq!(scene.variants().len(), 2);
        assert!(scene.has_variant(&new_variant_id));
        assert_ne!(new_variant_id, original_active);
        assert_eq!(scene.active_variant(), original_active);

        let new_variant = &scene.variants()[&new_variant_id];
        assert!(new_variant.heading().is_none());
        assert!(new_variant.elements().is_empty());
    }

    #[test]
    fn test_metadata_is_updated_when_new_variant_is_added() {
        // Arrange
        let (mut narrative, scene_ids) = generate_narrative();
        let original_version = version_of(&narrative, scene_ids[0]);
        // Act
        narrative.add_variant(scene_ids[0]).unwrap();
        // Assert
        let scene = narrative.scenes.get(&scene_ids[0]).unwrap();
        assert_eq!(original_version + 1, scene.metadata().version);
    }

    #[test]
    fn test_adding_a_variant_to_an_unknown_scene_returns_an_error() {
        // Arrange
        let (mut narrative, _) = generate_narrative();
        let new_scene = Scene::new();
        // Act
        let res = narrative.add_variant(new_scene.id());
        // Assert
        assert_eq!(res, Err(NarrativeError::UnknownScene(new_scene.id())));
    }

    #[test]
    fn test_adding_a_variant_does_not_affect_draft_output() {
        // Arrange
        let (mut narrative, scene_ids) = generate_narrative_with_draft_path();
        let original_draft = narrative.draft(scene_ids[0]).unwrap();
        // Act
        narrative.add_variant(scene_ids[0]).unwrap();
        narrative.add_variant(scene_ids[2]).unwrap();
        // Assert
        assert_eq!(original_draft, narrative.draft(scene_ids[0]).unwrap());
    }

    #[test]
    fn test_setting_the_active_variant_returns_an_active_variant_changed_update() {
        // Arrange
        let (mut narrative, scene_ids) = generate_narrative();
        let original_active = narrative
            .scenes
            .get(&scene_ids[0])
            .unwrap()
            .active_variant();
        let new_variant = add_second_variant(&mut narrative, scene_ids[0]);
        // Act
        let res = narrative.set_active_variant(scene_ids[0], new_variant);
        // Assert
        assert_eq!(
            res,
            Ok(NarrativeUpdate::ActiveVariantChanged {
                scene: scene_ids[0],
                previous: original_active,
                current: new_variant
            })
        );
        assert_eq!(
            narrative
                .scenes
                .get(&scene_ids[0])
                .unwrap()
                .active_variant(),
            new_variant
        );
    }

    #[test]
    fn test_metadata_is_updated_when_the_active_variant_changes() {
        // Arrange
        let (mut narrative, scene_ids) = generate_narrative();
        let new_variant = add_second_variant(&mut narrative, scene_ids[0]);
        let version_before = version_of(&narrative, scene_ids[0]);
        // Act
        narrative
            .set_active_variant(scene_ids[0], new_variant)
            .expect("failed to set the new variant as active");
        // Assert
        assert_eq!(version_of(&narrative, scene_ids[0]), version_before + 1);
    }

    #[test]
    fn test_a_failed_active_variant_change_does_not_update_metadata() {
        // Arrange
        let (mut narrative, scene_ids) = generate_narrative();
        let original_active = narrative
            .scenes
            .get(&scene_ids[0])
            .unwrap()
            .active_variant();
        let unknown_variant = SceneVariant::new().id();
        let version_before = version_of(&narrative, scene_ids[0]);
        // Act
        let unknown_res = narrative.set_active_variant(scene_ids[0], unknown_variant);
        let already_active_res = narrative.set_active_variant(scene_ids[0], original_active);
        // Assert
        assert!(unknown_res.is_err());
        assert!(already_active_res.is_err());
        assert_eq!(version_of(&narrative, scene_ids[0]), version_before);
    }

    #[test]
    fn test_setting_the_active_variant_of_an_unknown_scene_returns_an_error() {
        // Arrange
        let (mut narrative, _) = generate_narrative();
        let new_scene = Scene::new();
        // Act
        let res = narrative.set_active_variant(new_scene.id(), new_scene.active_variant());
        // Assert
        assert_eq!(res, Err(NarrativeError::UnknownScene(new_scene.id())));
    }

    #[test]
    fn test_setting_an_unknown_variant_as_active_returns_an_error() {
        // Arrange
        let (mut narrative, scene_ids) = generate_narrative();
        let unknown_variant = SceneVariant::new().id();
        // Act
        let res = narrative.set_active_variant(scene_ids[0], unknown_variant);
        // Assert
        assert_eq!(
            res,
            Err(NarrativeError::UnknownVariant {
                scene: scene_ids[0],
                variant: unknown_variant
            })
        );
    }

    #[test]
    fn test_setting_the_already_active_variant_returns_an_error() {
        // Arrange
        let (mut narrative, scene_ids) = generate_narrative();
        let original_active = narrative
            .scenes
            .get(&scene_ids[0])
            .unwrap()
            .active_variant();
        // Act
        let res = narrative.set_active_variant(scene_ids[0], original_active);
        // Assert
        assert_eq!(
            res,
            Err(NarrativeError::VariantAlreadyActive {
                scene: scene_ids[0],
                variant: original_active
            })
        );
    }

    #[test]
    fn test_changing_the_active_variant_changes_only_that_scene_in_the_draft() {
        // Arrange
        let (mut narrative, scene_ids) = generate_narrative_with_draft_path();
        let new_variant = add_second_variant(&mut narrative, scene_ids[1]);
        let original_draft = narrative.draft(scene_ids[0]).unwrap();
        // Act
        narrative
            .set_active_variant(scene_ids[1], new_variant)
            .expect("failed to set scene B's new variant as active");
        let new_draft = narrative.draft(scene_ids[0]).unwrap();
        // Assert
        assert_eq!(new_draft.len(), 3);
        assert_eq!(new_draft[0], original_draft[0]);
        assert_eq!(new_draft[1].variant_id(), new_variant);
        assert_eq!(new_draft[2], original_draft[2]);
    }

    #[test]
    fn test_duplicating_a_variant_returns_a_variant_duplicated_update() {
        // Arrange
        let (mut narrative, scene_ids) = generate_narrative();
        let source = narrative
            .scenes
            .get(&scene_ids[0])
            .unwrap()
            .active_variant();
        // Act
        let update = narrative
            .duplicate_variant(scene_ids[0], source)
            .expect("failed to duplicate the variant");
        // Assert
        let copy = match update {
            NarrativeUpdate::VariantDuplicated { scene, variant } => {
                assert_eq!(scene, scene_ids[0]);
                variant
            }
            other => panic!("expected VariantDuplicated, got {other:?}"),
        };

        let scene = narrative.scenes.get(&scene_ids[0]).unwrap();
        assert_eq!(scene.variants().len(), 2);
        assert!(scene.has_variant(&copy));
        assert_ne!(copy, source);
    }

    #[test]
    fn test_duplicating_a_variant_leaves_the_active_and_source_variants_unchanged() {
        // Arrange
        let (mut narrative, scene_ids) = generate_narrative();
        let scene = narrative.scenes.get(&scene_ids[0]).unwrap();
        let source = scene.active_variant();
        let source_before = scene.variants()[&source].clone();
        // Act
        narrative
            .duplicate_variant(scene_ids[0], source)
            .expect("failed to duplicate the variant");
        // Assert
        let scene = narrative.scenes.get(&scene_ids[0]).unwrap();
        assert_eq!(scene.active_variant(), source);
        assert_eq!(scene.variants()[&source], source_before);
    }

    #[test]
    fn test_metadata_is_updated_when_a_variant_is_duplicated() {
        // Arrange
        let (mut narrative, scene_ids) = generate_narrative();
        let source = narrative
            .scenes
            .get(&scene_ids[0])
            .unwrap()
            .active_variant();
        let version_before = version_of(&narrative, scene_ids[0]);
        // Act
        narrative
            .duplicate_variant(scene_ids[0], source)
            .expect("failed to duplicate the variant");
        // Assert
        assert_eq!(version_of(&narrative, scene_ids[0]), version_before + 1);
    }

    #[test]
    fn test_duplicating_an_unknown_variant_returns_an_error() {
        // Arrange
        let (mut narrative, scene_ids) = generate_narrative();
        let unknown_variant = SceneVariant::new().id();
        let version_before = version_of(&narrative, scene_ids[0]);
        // Act
        let res = narrative.duplicate_variant(scene_ids[0], unknown_variant);
        // Assert
        assert_eq!(
            res,
            Err(NarrativeError::UnknownVariant {
                scene: scene_ids[0],
                variant: unknown_variant
            })
        );
        assert_eq!(version_of(&narrative, scene_ids[0]), version_before);
    }

    #[test]
    fn test_duplicating_a_variant_of_an_unknown_scene_returns_an_error() {
        // Arrange
        let (mut narrative, _) = generate_narrative();
        let new_scene = Scene::new();
        // Act
        let res = narrative.duplicate_variant(new_scene.id(), new_scene.active_variant());
        // Assert
        assert_eq!(res, Err(NarrativeError::UnknownScene(new_scene.id())));
    }

    #[test]
    fn test_duplicating_a_variant_does_not_affect_draft_output() {
        // Arrange
        let (mut narrative, scene_ids) = generate_narrative_with_draft_path();
        let source = narrative
            .scenes
            .get(&scene_ids[1])
            .unwrap()
            .active_variant();
        let original_draft = narrative.draft(scene_ids[0]).unwrap();
        // Act
        narrative
            .duplicate_variant(scene_ids[1], source)
            .expect("failed to duplicate scene B's variant");
        // Assert
        assert_eq!(narrative.draft(scene_ids[0]).unwrap(), original_draft);
    }
}
