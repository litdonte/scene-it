use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet, hash_map::Entry};

use crate::models::{Id, scene::Scene};

/// Errors that can occur while mutating or querying a [`SceneGraph`].
#[derive(Debug, Serialize, PartialEq)]
pub enum SceneGraphError {
    /// The referenced scene does not exist in the graph.
    UnknownScene(Id<Scene>),
    /// `scene` could not be moved because it is not a child of `src`.
    InvalidMove {
        scene: Id<Scene>,
        src: Id<Scene>,
        dest: Id<Scene>,
    },
    /// Adding an edge from `from` to `to` would create a cycle, because a path
    /// from `to` back to `from` already exists.
    ///
    /// Returned by [`SceneGraph::add_edge`] for the edge it was asked to add,
    /// and by [`SceneGraph::move_scene`] for the edge the move would have added
    /// (from the new parent to the moved scene).
    CycleDetected {
        from: Id<Scene>,
        to: Id<Scene>,
    },
    /// No edge connects `src` to `dest`, so `dest` cannot be chosen as the
    /// successor of `src`.
    UnknownEdge {
        src: Id<Scene>,
        dest: Id<Scene>,
    },
    NotARoot(Id<Scene>),
}

/// A directed connection from one scene to another.
#[derive(Debug, PartialEq, Serialize, Clone)]
pub struct Edge {
    pub src: Id<Scene>,
    pub dest: Id<Scene>,
}

/// What came off the graph along with a removed scene.
///
/// Returned by [`SceneGraph::remove_scene`] so a caller can drop the node and
/// everything attached to it in one operation, rather than querying for the
/// scene's connections before removing it.
#[derive(Debug, PartialEq, Serialize, Clone)]
pub struct SceneRemovalDetails {
    /// Every edge into or out of the removed scene, outgoing before incoming.
    pub edges: Vec<Edge>,
    /// Whether the removed scene was a root entry point.
    pub was_root: bool,
    /// Every successor choice cleared because its edge was removed. This
    /// includes the removed scene's own choice and any choice that pointed
    /// at the removed scene.
    pub successor_updates: Vec<SuccessorUpdateDetails>,
}

/// A change to a scene's chosen successor.
///
/// One shape covers every way a successor can change: set (`previous` is
/// `None`), replaced (both are `Some`), and cleared (`current` is `None`),
/// whether it was cleared directly or because the edge it followed was
/// removed.
#[derive(Debug, PartialEq, Serialize, Clone)]
pub struct SuccessorUpdateDetails {
    /// The scene whose successor changed.
    pub scene: Id<Scene>,
    /// The successor after the change, or `None` if it was cleared.
    pub current: Option<Id<Scene>>,
    /// The successor before the change, or `None` if there was none.
    pub previous: Option<Id<Scene>>,
}

/// An edge that was removed, and the successor choice that went with it.
///
/// Returned whenever an edge is removed, so the caller learns about a cleared
/// successor without having to ask the graph afterward.
#[derive(Debug, PartialEq, Serialize, Clone)]
pub struct EdgeRemovalDetails {
    /// The scene the removed edge started from.
    pub src: Id<Scene>,
    /// The scene the removed edge pointed to.
    pub dest: Id<Scene>,
    /// The cleared successor choice, if `src` had chosen `dest` as its
    /// successor.
    pub successor_update: Option<SuccessorUpdateDetails>,
}

/// An ordering and relationship model for scenes that expresses what can come next.
///
/// This structure stores only scene relationships, not scene content: the
/// edges between scenes, the root entry points, and each scene's chosen
/// successor. It supports branching paths, optional transitions, and
/// alternate story flows.
///
/// # Edges and successors
///
/// Edges record what *could* come next, and a scene may have several. A
/// successor records what *does* come next. Each scene has at most one, and
/// it must follow one of that scene's edges.
///
/// Because a successor depends on its edge, every edge removal goes through
/// [`SceneGraph::remove_edge_unchecked`], which clears any successor that
/// followed the removed edge. No other path removes an edge, so a successor
/// can never point across an edge that no longer exists.
///
/// # No cycles
///
/// The graph never contains a loop. [`SceneGraph::add_edge`] and
/// [`SceneGraph::move_scene`] are the only ways an edge enters the graph, and
/// both refuse an edge that would close one. Since every successor follows an
/// edge, successors can never form a loop either, so a walk that follows them
/// from any scene always ends.
///
/// # What mutations report
///
/// The graph reports facts, not events. Mutations return a `bool` or an
/// `Option` saying whether anything changed. When a mutation also changes
/// state the caller did not name, such as a successor cleared because its
/// edge went away, or the edges removed along with a scene, it returns
/// details describing exactly what changed, since the caller cannot predict
/// them from its own arguments.
///
/// [`Narrative`] owns the update vocabulary and is its only producer. Keeping
/// it there means the graph has no knowledge of its consumer, and the same
/// update type can describe changes the graph knows nothing about.
///
/// # No-ops versus errors
///
/// The two outcomes are distinct and both are represented:
///
/// - `Ok(false)` or `Ok(None)` means the request was valid and its effect
///   already held. Adding an existing scene, linking an already-linked pair,
///   removing an absent edge, choosing the successor a scene already has:
///   nothing to do, nothing to report.
/// - `Err(SceneGraphError)` means the request could not be honored. An
///   unrecognized id, an edge or move that would create a cycle, a scene that
///   is not a child of the parent it is being moved from, a successor chosen
///   across an edge that does not exist.
///
/// Nothing is created implicitly to make a request succeed. An id the graph
/// does not recognize is an error rather than a node to materialize, since
/// every id a caller holds originated here.
///
/// [`Narrative`] layers a stricter contract on top: several of these no-ops
/// become errors there, because a frontend asking to unlink an edge it can see
/// has a view that has diverged from the engine. That distinction belongs at
/// the boundary where requests arrive from outside. Inside the graph, no-ops
/// stay quiet. Internal paths call the unchecked helpers where absence is
/// expected: [`SceneGraph::remove_scene`] removes edges in loops, and a
/// self-loop legitimately visits the same pair twice.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SceneGraph {
    /// Adjacency list mapping each scene to every scene its edges point to.
    nodes: HashMap<Id<Scene>, HashSet<Id<Scene>>>,
    /// Scenes that are valid starting points for traversal.
    roots: HashSet<Id<Scene>>,
    /// Each scene to at most one chosen next scene.
    successors: HashMap<Id<Scene>, Id<Scene>>,
}

impl SceneGraph {
    /// Creates an empty `SceneGraph` with no scenes, edges, roots, or
    /// successors.
    pub fn new() -> Self {
        Self {
            nodes: HashMap::new(),
            roots: HashSet::new(),
            successors: HashMap::new(),
        }
    }

    /// Adds a scene to the `SceneGraph`, initialized with no outgoing edges.
    ///
    /// Returns `false` if the scene is already in the graph, since nothing
    /// changed.
    pub fn add_scene(&mut self, scene_id: Id<Scene>) -> bool {
        match self.nodes.entry(scene_id) {
            Entry::Vacant(entry) => {
                entry.insert(HashSet::new());
                true
            }
            Entry::Occupied(_) => false,
        }
    }

    /// Removes a scene from the `SceneGraph`.
    ///
    /// This operation:
    /// - Removes every edge into or out of the scene
    /// - Clears every successor choice that followed one of those edges,
    ///   including the scene's own choice and any choice pointing at it
    /// - Removes the scene from the set of root entry points, if present
    /// - Removes the scene itself
    ///
    /// Returns [`SceneRemovalDetails`] describing what came off with it, so a
    /// caller patching a rendered graph can drop the node, its connections,
    /// and the successor choices they carried together.
    ///
    /// Returns `None` if the scene is not in the graph. A scene that was
    /// present but isolated returns `Some` with empty lists.
    pub fn remove_scene(&mut self, scene_id: Id<Scene>) -> Option<SceneRemovalDetails> {
        let mut deleted_edges = Vec::new();
        let mut removal_details = SceneRemovalDetails {
            edges: vec![],
            was_root: false,
            successor_updates: vec![],
        };

        // Outgoing
        let outgoing_edges: Vec<_> = self
            .nodes
            .get(&scene_id)
            .map(|dests| dests.iter().cloned().collect())
            .unwrap_or_default();

        // Incoming
        let incoming_edges: Vec<_> = self
            .nodes
            .iter()
            .filter(|(_, dests)| dests.contains(&scene_id))
            .map(|(src, _)| *src)
            .collect();

        // Delete edges
        deleted_edges.extend(
            outgoing_edges
                .iter()
                .filter_map(|dest| self.remove_edge_unchecked(scene_id, *dest)),
        );

        deleted_edges.extend(
            incoming_edges
                .iter()
                .filter_map(|src| self.remove_edge_unchecked(*src, scene_id)),
        );

        removal_details.edges = deleted_edges
            .iter()
            .map(|e| Edge {
                src: e.src,
                dest: e.dest,
            })
            .collect();
        removal_details.successor_updates = deleted_edges
            .iter()
            .cloned()
            .filter_map(|e| e.successor_update)
            .collect();

        // Remove from roots, if exists
        if self.roots.remove(&scene_id) {
            removal_details.was_root = true;
        }

        // Remove the node itself
        if self.nodes.remove(&scene_id).is_some() {
            return Some(removal_details);
        }

        None
    }

    /// Moves a scene from one parent to another.
    ///
    /// # Parameters
    /// - `scene`: The scene to move.
    /// - `src`: The current parent.
    /// - `dest`: The new parent.
    ///
    /// Returns `Ok(Some(..))` when `src` had chosen `scene` as its successor.
    /// Removing that edge clears the choice, and the details describe it.
    /// Returns `Ok(None)` when no successor choice was affected.
    ///
    /// # Errors
    /// Returns `SceneGraphError::UnknownScene` if `scene`, `src`, or `dest`
    /// is not present in the graph.
    /// Returns `SceneGraphError::InvalidMove` if `scene` is not a child of `src`.
    /// Returns `SceneGraphError::CycleDetected` if the move would create a cycle.
    /// On any failure the graph is left unchanged, successor choices included.
    pub fn move_scene(
        &mut self,
        scene: Id<Scene>,
        src: Id<Scene>,
        dest: Id<Scene>,
    ) -> Result<Option<SuccessorUpdateDetails>, SceneGraphError> {
        // Verify each node exists in the graph
        for s in [scene, src, dest] {
            self.verify_scene_exists(s)?;
        }

        let Some(edge_removal_details) = self.remove_edge_unchecked(src, scene) else {
            return Err(SceneGraphError::InvalidMove { scene, src, dest });
        };

        // The move adds dest -> scene. If a path already leads from scene to
        // dest, that new edge would close a loop. A path the other way, from
        // dest to scene, is only a second route to the same scene, which is
        // allowed.
        if self.has_path(scene, dest) {
            // Getting the edges for the source should always return as Some
            if let Some(edges) = self.nodes.get_mut(&src) {
                edges.insert(scene);
            }

            if edge_removal_details.successor_update.is_some() {
                self.set_successor_unchecked(src, scene);
            }

            return Err(SceneGraphError::CycleDetected {
                from: dest,
                to: scene,
            });
        }

        if let Some(edges) = self.nodes.get_mut(&dest) {
            edges.insert(scene);
        }

        Ok(edge_removal_details.successor_update)
    }

    /// Marks a scene as a root (entry point) in the `SceneGraph`.
    ///
    /// Returns `Ok(false)` if the scene is already a root, since nothing
    /// changed.
    ///
    /// # Errors
    ///
    /// Returns `SceneGraphError::UnknownScene` if the scene is not in the
    /// graph. Roots are never created implicitly: an unrecognized id means the
    /// caller's view of the graph has diverged, which is worth surfacing.
    pub fn add_root(&mut self, scene_id: Id<Scene>) -> Result<bool, SceneGraphError> {
        self.verify_scene_exists(scene_id)?;

        Ok(self.roots.insert(scene_id))
    }

    /// Unmarks a scene as a root (entry point) in the `SceneGraph`.
    ///
    /// Returns `Ok(false)` if the scene was not registered as a root, since
    /// nothing changed.
    ///
    /// # Errors
    ///
    /// Returns `SceneGraphError::UnknownScene` if the scene is not in the
    /// graph.
    pub fn remove_root(&mut self, scene_id: Id<Scene>) -> Result<bool, SceneGraphError> {
        self.verify_scene_exists(scene_id)?;

        Ok(self.roots.remove(&scene_id))
    }

    /// Adds a directed edge from `src` to `dest`, representing a possible next
    /// scene.
    ///
    /// Returns `Ok(false)` if the edge already exists, since nothing changed.
    ///
    /// Example: Scene 3 -> Scene 4 or Scene 3 -> Scene 5
    ///
    /// # Errors
    ///
    /// Returns `SceneGraphError::UnknownScene` if either `src` or `dest` is
    /// not in the graph. Neither is created implicitly.
    ///
    /// Returns `SceneGraphError::CycleDetected` if a path from `dest` back to
    /// `src` already exists, since the new edge would close a loop. This
    /// includes an edge from a scene to itself. A second path to a scene that
    /// is already reachable is not a loop and is allowed. The graph is left
    /// unchanged on any error.
    pub fn add_edge(&mut self, src: Id<Scene>, dest: Id<Scene>) -> Result<bool, SceneGraphError> {
        self.verify_scene_exists(src)?;
        self.verify_scene_exists(dest)?;

        if self.has_path(dest, src) {
            return Err(SceneGraphError::CycleDetected {
                from: src,
                to: dest,
            });
        }

        Ok(self.nodes.get_mut(&src).is_some_and(|e| e.insert(dest)))
    }

    /// Removes a directed edge from one scene to another.
    ///
    /// This operation removes a single possible transition (`src -> dest`)
    /// without deleting either scene from the graph. Other outgoing or
    /// incoming edges remain unchanged.
    ///
    /// This is useful for removing optional paths or revising story flow
    /// while keeping both scenes available elsewhere in the graph.
    ///
    /// Returns [`EdgeRemovalDetails`] describing the removed edge and any
    /// successor choice cleared with it. Returns `Ok(None)` if both scenes
    /// exist but no edge connects them, since nothing changed.
    ///
    /// # Errors
    ///
    /// Returns `SceneGraphError::UnknownScene` if either `src` or `dest` is
    /// not in the graph.
    pub fn remove_edge(
        &mut self,
        src: Id<Scene>,
        dest: Id<Scene>,
    ) -> Result<Option<EdgeRemovalDetails>, SceneGraphError> {
        self.verify_scene_exists(src)?;
        self.verify_scene_exists(dest)?;

        Ok(self.remove_edge_unchecked(src, dest))
    }

    /// Removes the edge from `src` to `dest` without validating that either
    /// scene exists in the graph.
    ///
    /// Every edge removal in the graph goes through this function. If `src`
    /// had chosen `dest` as its successor, the choice is cleared here, which
    /// is what keeps a successor from outliving its edge.
    ///
    /// Called from [`SceneGraph::remove_scene`], where the ids come from the
    /// graph's own adjacency data and absence is expected: a self-loop visits
    /// the same pair twice, and the second call legitimately finds nothing.
    fn remove_edge_unchecked(
        &mut self,
        src: Id<Scene>,
        dest: Id<Scene>,
    ) -> Option<EdgeRemovalDetails> {
        if self.nodes.get_mut(&src).is_some_and(|e| e.remove(&dest)) {
            // Check if the edge exists in the successors map
            if let Some(destination) = self.successor_of(src)
                && dest == destination
            {
                return Some(EdgeRemovalDetails {
                    src,
                    dest,
                    successor_update: self.clear_successor_unchecked(src),
                });
            }

            return Some(EdgeRemovalDetails {
                src,
                dest,
                successor_update: None,
            });
        }

        None
    }

    /// Chooses `dest` as the scene that comes next after `src`.
    ///
    /// Replaces any existing choice for `src`. Returns `Ok(None)` if `dest`
    /// was already the successor of `src`, since nothing changed.
    ///
    /// # Errors
    ///
    /// Returns `SceneGraphError::UnknownScene` if either `src` or `dest` is
    /// not in the graph.
    ///
    /// Returns `SceneGraphError::UnknownEdge` if no edge connects `src` to
    /// `dest`. A successor can only be chosen from the scenes that could
    /// come next.
    pub fn set_successor(
        &mut self,
        src: Id<Scene>,
        dest: Id<Scene>,
    ) -> Result<Option<SuccessorUpdateDetails>, SceneGraphError> {
        self.verify_scene_exists(src)?;
        self.verify_scene_exists(dest)?;

        if let Some(edges) = self.nodes.get(&src)
            && !edges.contains(&dest)
        {
            return Err(SceneGraphError::UnknownEdge { src, dest });
        }

        Ok(self.set_successor_unchecked(src, dest))
    }

    /// Records `dest` as the successor of `src` without validating that the
    /// scenes or the edge between them exist.
    ///
    /// Called from the rollback in [`SceneGraph::move_scene`], where the edge
    /// has just been restored.
    fn set_successor_unchecked(
        &mut self,
        src: Id<Scene>,
        dest: Id<Scene>,
    ) -> Option<SuccessorUpdateDetails> {
        let previous = self.successors.insert(src, dest);
        if previous != Some(dest) {
            return Some(SuccessorUpdateDetails {
                scene: src,
                current: Some(dest),
                previous,
            });
        }

        None
    }

    /// Clears the chosen successor of `src`, making it the end of the draft.
    ///
    /// Returns `Ok(None)` if `src` had no successor, since nothing changed.
    ///
    /// # Errors
    ///
    /// Returns `SceneGraphError::UnknownScene` if `src` is not in the graph.
    pub fn clear_successor(
        &mut self,
        src: Id<Scene>,
    ) -> Result<Option<SuccessorUpdateDetails>, SceneGraphError> {
        self.verify_scene_exists(src)?;

        Ok(self.clear_successor_unchecked(src))
    }

    /// Clears the chosen successor of `src` without validating that it exists.
    ///
    /// Called from [`SceneGraph::remove_edge_unchecked`] when the removed edge
    /// is the one the successor followed.
    fn clear_successor_unchecked(&mut self, src: Id<Scene>) -> Option<SuccessorUpdateDetails> {
        if let Some(previous) = self.successors.remove(&src) {
            return Some(SuccessorUpdateDetails {
                scene: src,
                current: None,
                previous: Some(previous),
            });
        }

        None
    }

    /// Returns the scene chosen to come next after `scene`, or `None` if no
    /// successor has been chosen or `scene` is not in the graph.
    pub fn successor_of(&self, scene: Id<Scene>) -> Option<Id<Scene>> {
        self.successors.get(&scene).cloned()
    }

    /// Returns an iterator over every scene that could come next after
    /// `scene_id`, meaning every scene its edges point to.
    ///
    /// For the one scene chosen to come next, see [`SceneGraph::successor_of`].
    pub fn next_scenes(&self, scene_id: Id<Scene>) -> impl Iterator<Item = Id<Scene>> {
        self.nodes
            .get(&scene_id)
            .into_iter()
            .flat_map(|set| set.iter().cloned())
    }

    /// Returns all scenes in the graph that cannot be reached from any root.
    ///
    /// These are orphaned scenes with no path from an entry point, useful for
    /// detecting disconnected content.
    pub fn unreachable_scenes(&self) -> HashSet<Id<Scene>> {
        let mut visited = HashSet::new();
        let mut stack: Vec<_> = self.roots.iter().collect();

        while let Some(scene) = stack.pop() {
            if visited.insert(scene)
                && let Some(edges) = self.nodes.get(scene)
            {
                stack.extend(edges.iter())
            }
        }

        self.nodes
            .keys()
            .filter(|id| !visited.contains(id))
            .cloned()
            .collect()
    }

    /// Returns an iterator over all scenes reachable from `root`, in
    /// depth-first traversal order (including `root` itself).
    pub fn reachable_from(&self, root: Id<Scene>) -> impl Iterator<Item = Id<Scene>> {
        let mut visited = HashSet::new();
        let mut order = Vec::new();
        let mut stack = vec![root];

        while let Some(current) = stack.pop() {
            if visited.insert(current) {
                order.push(current);
                if let Some(children) = self.nodes.get(&current) {
                    stack.extend(children);
                }
            }
        }

        order.into_iter()
    }

    pub fn draft_order(&self, mut root: Id<Scene>) -> Result<Vec<Id<Scene>>, SceneGraphError> {
        self.verify_scene_exists(root)?;

        if !self.roots.contains(&root) {
            return Err(SceneGraphError::NotARoot(root));
        }

        let mut draft_order = vec![root];

        while let Some(successor) = self.successor_of(root) {
            draft_order.push(successor);
            root = successor;
        }

        Ok(draft_order)
    }

    /// Returns `true` if a path of one or more edges leads from `from` to `to`,
    /// or if `from` and `to` are the same scene.
    ///
    /// Walks forward from `from`, following outgoing edges, and stops as soon
    /// as it reaches `to`.
    ///
    /// Used to prevent cycles. Before an edge from X to Y is added, the
    /// question is `has_path(Y, X)`: if Y can already reach X, the new edge
    /// would close a loop. Because a scene always "reaches" itself, the same
    /// check also refuses an edge from a scene to itself.
    ///
    /// # Notes
    /// - Visited scenes are tracked, so the walk ends even if the graph were
    ///   ever to contain a loop.
    /// - This method does not mutate the graph.
    fn has_path(&self, from: Id<Scene>, to: Id<Scene>) -> bool {
        let mut visited = HashSet::new();
        let mut stack = vec![from];

        while let Some(node) = stack.pop() {
            if node == to {
                return true;
            }

            if visited.insert(node)
                && let Some(edges) = self.nodes.get(&node)
            {
                stack.extend(edges);
            }
        }

        false
    }

    /// Returns `SceneGraphError::UnknownScene` if `scene` is not in the graph.
    ///
    /// Shared by every public method that validates its arguments, so `?`
    /// keeps each check to one line.
    fn verify_scene_exists(&self, scene: Id<Scene>) -> Result<(), SceneGraphError> {
        if !self.nodes.contains_key(&scene) {
            return Err(SceneGraphError::UnknownScene(scene));
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use crate::models::{
        Id, Scene,
        scene_graph::{
            Edge, EdgeRemovalDetails, SceneGraph, SceneGraphError, SceneRemovalDetails,
            SuccessorUpdateDetails, tests,
        },
    };

    fn generate_test_components() -> (SceneGraph, Vec<Id<Scene>>) {
        let scene_ids: Vec<Id<Scene>> = (0..3).map(|_| Id::new()).collect();
        let mut scene_graph = SceneGraph::default();
        for id in &scene_ids {
            scene_graph.add_scene(*id);
        }

        scene_graph.add_root(scene_ids[0]).unwrap();

        scene_graph.add_edge(scene_ids[0], scene_ids[1]).unwrap();
        scene_graph.add_edge(scene_ids[1], scene_ids[2]).unwrap();

        (scene_graph, scene_ids)
    }

    #[test]
    fn test_adding_a_scene_works() {
        // ARRANGE
        let (mut graph, _) = generate_test_components();
        let scene_to_add = Id::new();
        // ACT
        let response = graph.add_scene(scene_to_add);
        // ASSERT
        assert!(response)
    }

    #[test]
    fn test_adding_a_scene_that_already_exists_is_a_no_op() {
        // ARRANGE
        let (mut graph, scene_ids) = generate_test_components();
        // ACT
        let response = graph.add_scene(scene_ids[0]);
        // ASSERT
        assert!(!response)
    }

    #[test]
    fn test_removing_a_scene_works() {
        // ARRANGE
        let (mut graph, scene_ids) = generate_test_components();
        let scene_to_remove = scene_ids[1];
        // ACT
        let response = graph.remove_scene(scene_to_remove);
        // ASSERT
        assert!(response.is_some());
        assert_eq!(
            response.unwrap(),
            SceneRemovalDetails {
                edges: vec![
                    Edge {
                        src: scene_ids[1],
                        dest: scene_ids[2]
                    },
                    Edge {
                        src: scene_ids[0],
                        dest: scene_ids[1]
                    }
                ],
                was_root: false,
                successor_updates: Vec::new()
            }
        );
        assert!(!graph.nodes.contains_key(&scene_to_remove))
    }

    #[test]
    fn test_removing_a_scene_that_does_not_exist_is_a_no_op() {
        // ARRANGE
        let (mut graph, _) = generate_test_components();
        let random_id = Id::new();
        // ACT
        let response = graph.remove_scene(random_id);
        // ASSERT
        assert!(response.is_none())
    }

    #[test]
    fn test_cycle_detected_for_invalid_scene_move() {
        // ARRANGE
        let (mut graph, scene_ids) = generate_test_components();
        // ACT
        let response = graph.move_scene(scene_ids[1], scene_ids[0], scene_ids[2]);
        // ASSERT
        assert_eq!(
            response,
            Err(SceneGraphError::CycleDetected {
                from: scene_ids[2],
                to: scene_ids[1]
            })
        );
    }

    #[test]
    fn test_rollback_works_when_cycle_detected() {
        // ARRANGE
        let (mut graph, scene_ids) = generate_test_components();
        // ACT
        let response = graph.move_scene(scene_ids[1], scene_ids[0], scene_ids[2]);
        // ASSERT
        assert_eq!(
            response,
            Err(SceneGraphError::CycleDetected {
                from: scene_ids[2],
                to: scene_ids[1]
            })
        );
        assert!(
            graph
                .next_scenes(scene_ids[0])
                .collect::<Vec<_>>()
                .contains(&scene_ids[1])
        )
    }

    #[test]
    fn test_cycle_not_detected_for_valid_scene_move() {
        // ARRANGE
        let (mut graph, scene_ids) = generate_test_components();
        // ACT
        let response = graph.move_scene(scene_ids[2], scene_ids[1], scene_ids[0]);
        // ASSERT
        assert!(response.is_ok())
    }

    #[test]
    fn test_move_when_scene_is_not_child_of_src_throws_invalid_move_error() {
        // ARRANGE
        let (mut graph, scene_ids) = generate_test_components();
        // ACT
        let response = graph.move_scene(scene_ids[2], scene_ids[0], scene_ids[1]);
        //ASSERT
        assert_eq!(
            response,
            Err(SceneGraphError::InvalidMove {
                scene: scene_ids[2],
                src: scene_ids[0],
                dest: scene_ids[1]
            })
        )
    }

    #[test]
    fn test_move_with_invalid_scenes_throws_unknown_scene_error() {
        // ARRANGE
        let (mut graph, scene_ids) = generate_test_components();
        let random_scene = Id::new();
        // ACT
        let invalid_scene_move = graph.move_scene(random_scene, scene_ids[0], scene_ids[1]);
        let invalid_src_move = graph.move_scene(scene_ids[0], random_scene, scene_ids[1]);
        let invalid_dest_move = graph.move_scene(scene_ids[0], scene_ids[1], random_scene);
        // ASSERT
        assert_eq!(
            invalid_scene_move,
            Err(SceneGraphError::UnknownScene(random_scene))
        );
        assert_eq!(
            invalid_src_move,
            Err(SceneGraphError::UnknownScene(random_scene))
        );
        assert_eq!(
            invalid_dest_move,
            Err(SceneGraphError::UnknownScene(random_scene))
        );
    }

    #[test]
    fn test_marking_a_valid_scene_as_root_works() {
        // ARRANGE
        let (mut graph, scene_ids) = generate_test_components();
        // ACT
        let response = graph.add_root(scene_ids[2]);
        // ASSERT
        assert!(response.is_ok());
        assert!(response.unwrap());
    }

    #[test]
    fn test_marking_a_scene_already_marked_as_root_is_a_no_op() {
        // ARRANGE
        let (mut graph, scene_ids) = generate_test_components();
        // ACT
        let response = graph.add_root(scene_ids[0]);
        // ASSERT
        assert!(response.is_ok());
        assert!(!response.unwrap());
    }

    #[test]
    fn test_marking_an_invalid_scene_as_root_throws_unknown_scene_error() {
        // ARRANGE
        let (mut graph, _) = generate_test_components();
        let random_id = Id::new();
        // ACT
        let response = graph.add_root(random_id);
        // ASSERT
        assert_eq!(response, Err(SceneGraphError::UnknownScene(random_id)))
    }

    #[test]
    fn test_unmarking_a_valid_scene_as_root_works() {
        // ARRANGE
        let (mut graph, scene_ids) = generate_test_components();
        // ACT
        let response = graph.remove_root(scene_ids[0]);
        // ASSERT
        assert!(response.is_ok());
        assert!(response.unwrap());
    }

    #[test]
    fn test_unmarking_a_valid_scene_not_marked_as_root_is_a_no_op() {
        // ARRANGE
        let (mut graph, scene_ids) = generate_test_components();
        // ACT
        let response = graph.remove_root(scene_ids[2]);
        // ASSERT
        assert!(response.is_ok());
        assert!(!response.unwrap());
    }

    #[test]
    fn test_unmarking_an_invalid_scene_as_root_throws_unknown_scene_error() {
        // ARRANGE
        let (mut graph, _) = generate_test_components();
        let random_id = Id::new();
        // ACT
        let response = graph.remove_root(random_id);
        // ASSERT
        assert_eq!(response, Err(SceneGraphError::UnknownScene(random_id)))
    }

    #[test]
    fn test_adding_an_edge_works() {
        // ARRANGE
        let (mut graph, scene_ids) = generate_test_components();
        // ACT
        let response = graph.add_edge(scene_ids[0], scene_ids[2]);
        //ASSERT
        assert!(response.is_ok());
        assert!(response.unwrap());
    }

    #[test]
    fn test_adding_edge_that_already_exists_is_a_no_op() {
        // ARRANGE
        let (mut graph, scene_ids) = generate_test_components();
        // ACT
        let response = graph.add_edge(scene_ids[0], scene_ids[1]);
        //ASSERT
        assert!(response.is_ok());
        assert!(!response.unwrap());
    }

    #[test]
    fn test_adding_edge_with_invalid_nodes_throws_unknown_scene_error() {
        // ARRANGE
        let (mut graph, scene_ids) = generate_test_components();
        let random_id = Id::new();
        // ACT
        let invalid_src_response = graph.add_edge(random_id, scene_ids[0]);
        let invalid_dest_response = graph.add_edge(scene_ids[1], random_id);
        // ASSERT
        assert_eq!(
            invalid_src_response,
            Err(SceneGraphError::UnknownScene(random_id))
        );
        assert_eq!(
            invalid_dest_response,
            Err(SceneGraphError::UnknownScene(random_id))
        )
    }

    #[test]
    fn test_add_an_edge_that_creates_a_cycle_returns_an_error() {
        // Arrange
        let (mut graph, scene_ids) = generate_test_components();
        // Act
        let res = graph.add_edge(scene_ids[2], scene_ids[0]);
        // Assert
        assert_eq!(
            res,
            Err(SceneGraphError::CycleDetected {
                from: scene_ids[2],
                to: scene_ids[0]
            })
        );
        assert!(
            // Assert the edge was never created
            graph
                .nodes
                .get(&scene_ids[2])
                .unwrap()
                .get(&scene_ids[0])
                .is_none()
        )
    }

    #[test]
    fn test_add_an_edge_to_itself_returns_an_error() {
        // Arrange
        let (mut graph, scene_ids) = generate_test_components();
        // Act
        let res = graph.add_edge(scene_ids[0], scene_ids[0]);
        // Assert
        assert_eq!(
            res,
            Err(SceneGraphError::CycleDetected {
                from: scene_ids[0],
                to: scene_ids[0]
            })
        );
    }

    #[test]
    fn test_adding_a_nonlooping_secondary_edge_works() {
        // Arrange
        let (mut graph, scene_ids) = generate_test_components();
        // Act
        let res = graph.add_edge(scene_ids[0], scene_ids[2]);
        // Assert
        assert_eq!(res, Ok(true));
        assert!(
            // Assert the edge was created
            graph
                .nodes
                .get(&scene_ids[0])
                .unwrap()
                .get(&scene_ids[2])
                .is_some()
        )
    }

    #[test]
    fn test_removing_an_edge_works() {
        // ARRANGE
        let (mut graph, scene_ids) = generate_test_components();
        // ACT
        let response = graph.remove_edge(scene_ids[0], scene_ids[1]);
        //ASSERT
        assert!(response.is_ok_and(|erd| erd
            == Some(EdgeRemovalDetails {
                src: scene_ids[0],
                dest: scene_ids[1],
                successor_update: None
            })));
    }

    #[test]
    fn test_removing_edge_that_does_not_exist_is_a_no_op() {
        // ARRANGE
        let (mut graph, scene_ids) = generate_test_components();
        // ACT
        let response = graph.remove_edge(scene_ids[0], scene_ids[2]);
        //ASSERT
        assert!(response.is_ok_and(|erd| erd == None));
    }

    #[test]
    fn test_removing_edge_with_invalid_nodes_throws_unknown_scene_error() {
        // ARRANGE
        let (mut graph, scene_ids) = generate_test_components();
        let random_id = Id::new();
        // ACT
        let invalid_src_response = graph.remove_edge(random_id, scene_ids[0]);
        let invalid_dest_response = graph.remove_edge(scene_ids[1], random_id);
        // ASSERT
        assert_eq!(
            invalid_src_response,
            Err(SceneGraphError::UnknownScene(random_id))
        );
        assert_eq!(
            invalid_dest_response,
            Err(SceneGraphError::UnknownScene(random_id))
        )
    }

    #[test]
    fn test_adding_valid_scene_as_successor() {
        // Arrange
        let (mut graph, scene_ids) = generate_test_components();
        // Act
        let result = graph
            .set_successor(scene_ids[0], scene_ids[1])
            .expect("Scene 1 to set Scene 2 as a its successor");
        // Assert
        assert!(result.is_some_and(|sud| sud
            == SuccessorUpdateDetails {
                scene: scene_ids[0],
                current: Some(scene_ids[1]),
                previous: None
            }));
        assert_eq!(graph.successor_of(scene_ids[0]).unwrap(), scene_ids[1]);
    }

    #[test]
    fn test_adding_pre_existing_successor_as_successor() {
        // Arrange
        let (mut graph, scene_ids) = generate_test_components();
        // Act
        let first_attempt = graph
            .set_successor(scene_ids[0], scene_ids[1])
            .expect("Scene 1 to set Scene 2 as a its successor");
        let second_attempt = graph
            .set_successor(scene_ids[0], scene_ids[1])
            .expect("Scene 1 to set Scene 2 as a its successor");
        // Assert
        assert!(first_attempt.is_some());
        assert!(second_attempt.is_none());
        assert_eq!(graph.successor_of(scene_ids[0]).unwrap(), scene_ids[1]);
    }

    #[test]
    fn test_adding_new_successor_as_successor_overwrites_existing() {
        // Arrange
        let (mut graph, scene_ids) = generate_test_components();
        // Act
        graph.add_edge(scene_ids[0], scene_ids[2]).unwrap();
        let first_attempt = graph
            .set_successor(scene_ids[0], scene_ids[1])
            .expect("Scene 1 to set Scene 2 as a its successor");
        // Assert
        assert!(first_attempt.is_some());
        assert_eq!(graph.successor_of(scene_ids[0]).unwrap(), scene_ids[1]);

        let second_attempt = graph
            .set_successor(scene_ids[0], scene_ids[2])
            .expect("Scene 1 to set Scene 2 as a its successor");
        assert!(second_attempt.is_some());
        assert_eq!(graph.successor_of(scene_ids[0]).unwrap(), scene_ids[2]);
    }

    #[test]
    fn test_choosing_a_successor_from_a_non_existent_edge_returns_error() {
        // Arrange
        let (mut graph, scene_ids) = generate_test_components();
        // Act
        let result = graph.set_successor(scene_ids[0], scene_ids[2]);
        // Assert
        assert!(result.is_err_and(|e| e
            == SceneGraphError::UnknownEdge {
                src: scene_ids[0],
                dest: scene_ids[2]
            }));

        assert!(graph.successor_of(scene_ids[0]).is_none());
    }

    #[test]
    fn test_unknown_scene_as_successor_returns_error() {
        // Arrange
        let (mut graph, scene_ids) = generate_test_components();
        let random_scene = Scene::new();
        // Act
        let rand_src = graph.set_successor(random_scene.id(), scene_ids[0]);
        let rand_dest = graph.set_successor(scene_ids[1], random_scene.id());
        // Assert
        assert!(rand_src.is_err_and(|e| e == SceneGraphError::UnknownScene(random_scene.id())));
        assert!(rand_dest.is_err_and(|e| e == SceneGraphError::UnknownScene(random_scene.id())));
    }

    #[test]
    fn test_clearing_a_successor_works() {
        // Arrange
        let (mut graph, scene_ids) = generate_test_components();
        let _ = graph
            .set_successor(scene_ids[0], scene_ids[1])
            .expect("successfully add scene 1 as a successor to scene 2");
        // Act
        let first_attempt = graph.clear_successor(scene_ids[0]);
        let second_attempt = graph.clear_successor(scene_ids[0]);
        // Assert
        assert!(first_attempt.is_ok_and(|sud| sud.is_some()));
        assert!(second_attempt.is_ok_and(|sud| sud.is_none()));
    }

    #[test]
    fn test_removing_edge_clears_successor() {
        // Arrange
        let (mut graph, scene_ids) = generate_test_components();
        let _ = graph.set_successor(scene_ids[0], scene_ids[1]);
        // Act
        let removal = graph.remove_edge(scene_ids[0], scene_ids[1]);
        // Assert
        assert!(removal.is_ok_and(|erd| erd
            == Some(EdgeRemovalDetails {
                src: scene_ids[0],
                dest: scene_ids[1],
                successor_update: Some(SuccessorUpdateDetails {
                    scene: scene_ids[0],
                    current: None,
                    previous: Some(scene_ids[1])
                })
            })))
    }

    #[test]
    fn test_removing_scene_clears_it_as_a_successor() {
        // Arrange
        let (mut graph, scene_ids) = generate_test_components();
        let _ = graph.set_successor(scene_ids[0], scene_ids[1]);
        // Act
        let remove_result = graph.remove_scene(scene_ids[1]);
        // Assert
        assert!(graph.successor_of(scene_ids[0]).is_none());
        assert!(remove_result.is_some_and(|srd| srd.successor_updates
            == vec![SuccessorUpdateDetails {
                scene: scene_ids[0],
                current: None,
                previous: Some(scene_ids[1])
            }]))
    }

    #[test]
    fn test_removing_scene_removes_it_as_successor_key() {
        // Arrange
        let (mut graph, scene_ids) = generate_test_components();
        let _ = graph.set_successor(scene_ids[1], scene_ids[2]);
        // Act
        graph.remove_scene(scene_ids[1]);
        // Assert
        assert!(graph.successor_of(scene_ids[1]).is_none())
    }

    #[test]
    fn test_moving_scene_clears_parents_successor_choice() {
        // Arrange
        let (mut graph, scene_ids) = generate_test_components();
        let _ = graph.set_successor(scene_ids[1], scene_ids[2]);
        // Act
        let move_result = graph.move_scene(scene_ids[2], scene_ids[1], scene_ids[0]);
        // Assert
        assert!(move_result.is_ok());
        assert!(graph.successor_of(scene_ids[1]).is_none());
    }

    #[test]
    fn test_a_rejected_move_changes_nothing() {
        // Arrange
        let (mut graph, scene_ids) = generate_test_components();
        let _ = graph.set_successor(scene_ids[0], scene_ids[1]);
        // Act
        let move_result = graph.move_scene(scene_ids[1], scene_ids[0], scene_ids[2]);
        // Assert
        assert!(move_result.is_err());
        assert!(
            graph
                .next_scenes(scene_ids[0])
                .collect::<Vec<_>>()
                .contains(&scene_ids[1])
        );
        assert!(
            graph
                .successor_of(scene_ids[0])
                .is_some_and(|id| id == scene_ids[1])
        );
    }

    #[test]
    fn test_draft_order_follows_successor() {
        // Arrange
        let (mut graph, scene_ids) = generate_test_components();
        // Act
        graph.set_successor_unchecked(scene_ids[0], scene_ids[1]);
        graph.set_successor_unchecked(scene_ids[1], scene_ids[2]);
        // Assert
        assert_eq!(
            graph.draft_order(scene_ids[0]),
            Ok(vec![scene_ids[0], scene_ids[1], scene_ids[2]])
        )
    }

    #[test]
    fn test_a_root_with_no_successor_only_returns_the_root() {
        // Arrange
        let (graph, scene_ids) = generate_test_components();
        // Assert
        assert_eq!(graph.draft_order(scene_ids[0]), Ok(vec![scene_ids[0]]))
    }

    #[test]
    fn test_draft_order_stops_where_successors_stop() {
        // Arrange
        let (mut graph, scene_ids) = generate_test_components();
        // Act
        graph.set_successor_unchecked(scene_ids[0], scene_ids[1]);
        // Assert
        assert_eq!(
            graph.draft_order(scene_ids[0]),
            Ok(vec![scene_ids[0], scene_ids[1]])
        )
    }

    #[test]
    fn test_unchosen_branches_are_skipped_when_building_draft_order() {
        // Arrange
        let (mut graph, scene_ids) = generate_test_components();
        graph
            .add_edge(scene_ids[0], scene_ids[2])
            .expect("failed to add edge from A -> C");
        // Act
        graph.set_successor_unchecked(scene_ids[0], scene_ids[2]);
        // Assert
        assert_eq!(
            graph.draft_order(scene_ids[0]),
            Ok(vec![scene_ids[0], scene_ids[2]])
        )
    }

    #[test]
    fn test_building_a_draft_with_a_scene_not_set_as_root_returns_error() {
        // Arrange
        let (graph, scene_ids) = generate_test_components();
        // Assert
        assert_eq!(
            graph.draft_order(scene_ids[1]),
            Err(SceneGraphError::NotARoot(scene_ids[1]))
        )
    }

    #[test]
    fn test_building_a_draft_with_an_invalid_root_returns_an_error() {
        // Arrange
        let (graph, _) = generate_test_components();
        let new_scene = Scene::new();
        // Assert
        assert_eq!(
            graph.draft_order(new_scene.id()),
            Err(SceneGraphError::UnknownScene(new_scene.id()))
        )
    }
}
