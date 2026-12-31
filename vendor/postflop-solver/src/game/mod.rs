mod base;
mod evaluation;
mod interpreter;
mod node;

#[cfg(feature = "bincode")]
mod serialization;

#[cfg(test)]
mod tests;

use crate::action_tree::*;
use crate::card::*;
use crate::mutex_like::*;
use std::collections::BTreeMap;

#[cfg(feature = "bincode")]
use bincode::{Decode, Encode};

#[derive(Default, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
#[cfg_attr(feature = "bincode", derive(Decode, Encode))]
enum State {
    ConfigError = 0,
    #[default]
    Uninitialized = 1,
    TreeBuilt = 2,
    MemoryAllocated = 3,
    Solved = 4,
}

/// [labo-poker] Non-chip payoffs (ICM, bounties...) at terminal nodes.
///
/// Every value is `[win, tie, lose]` for one player, expressed in chip-like units and *not*
/// offset by the starting pot. They depend on the amount each player has invested since the root.
#[derive(Debug, Clone, Default)]
pub struct PayoffTable {
    /// `grid[k][player]`: payoffs when `k / (grid.len() - 1)` of the effective stack is invested,
    /// the last entry being the limit just before the all-in (nobody is eliminated).
    pub grid: Vec<[[f64; 3]; 2]>,
    /// Payoffs when the whole effective stack is invested (someone may be eliminated).
    pub allin: [[f64; 3]; 2],
}

impl PayoffTable {
    /// Returns `[win, tie, lose]` of `player` when both players have invested `amount`.
    pub fn payoffs(&self, player: usize, amount: i32, effective_stack: i32) -> [f64; 3] {
        if amount >= effective_stack {
            return self.allin[player];
        }
        let last = self.grid.len() - 1;
        let x = amount as f64 / effective_stack as f64 * last as f64;
        let k = (x as usize).min(last.saturating_sub(1));
        let f = x - k as f64;
        let (a, b) = (&self.grid[k][player], &self.grid[(k + 1).min(last)][player]);
        [0, 1, 2].map(|i| a[i] + f * (b[i] - a[i]))
    }
}

/// [labo-poker] Estimates what each hand is worth once the flop betting is over, so that the turn and
/// the river need not be expanded.
pub trait LeafEvaluator: Send + Sync {
    /// Writes, for each hand of `player`, the compatible opponent reach and the expected share of
    /// the pot. `leaf` identifies the node, `amount` is what each player has invested since the
    /// root, `last` is the player who acted last (checked back or called).
    #[allow(clippy::too_many_arguments)]
    fn shares(&self, leaf: usize, amount: i32, last: usize, player: usize, cfreach: &[f32], mass: &mut [f32], share: &mut [f32]);
}

/// A struct representing a postflop game.
#[derive(Default)]
pub struct PostFlopGame {
    // [labo-poker] when set, chance nodes after the flop betting are leaves
    pub(crate) leaves: Option<std::sync::Arc<dyn LeafEvaluator>>,
    limited: bool,

    // [labo-poker] optional non-chip payoffs
    payoff_table: Option<PayoffTable>,

    // state
    state: State,

    // postflop game configurations
    card_config: CardConfig,
    tree_config: TreeConfig,
    added_lines: Vec<Vec<Action>>,
    removed_lines: Vec<Vec<Action>>,
    action_root: Box<MutexLike<ActionTreeNode>>,

    // computed from configurations
    num_combinations: f64,
    initial_weights: [Vec<f32>; 2],
    private_cards: [Vec<(Card, Card)>; 2],
    same_hand_index: [Vec<u16>; 2],

    // indices in `private_cards` that do not conflict with the specified board cards
    valid_indices_flop: [Vec<u16>; 2],
    valid_indices_turn: Vec<[Vec<u16>; 2]>,
    valid_indices_river: Vec<[Vec<u16>; 2]>,

    // hand strength information: indices are stored in ascending strength order
    hand_strength: Vec<[Vec<StrengthItem>; 2]>,

    // isomorphism information
    // - `isomorphism_ref_*`: indices to which the eliminated events should refer
    // - `isomorphism_card_*`: list of cards eliminated by the isomorphism
    // - `isomorphism_swap_*`: list of hand index pairs that should be swapped when applying the
    //                         isomorphism with the specified suit
    isomorphism_ref_turn: Vec<u8>,
    isomorphism_card_turn: Vec<Card>,
    isomorphism_swap_turn: [SwapList; 4],
    isomorphism_ref_river: Vec<Vec<u8>>,
    isomorphism_card_river: [Vec<Card>; 4],
    isomorphism_swap_river: [[SwapList; 4]; 4],

    // bunching effect
    bunching_num_dead_cards: usize,
    bunching_num_combinations: f64,
    bunching_arena: Vec<f32>,
    bunching_strength: Vec<[Vec<u16>; 2]>,
    bunching_num_flop: [Vec<usize>; 2],
    bunching_num_turn: [Vec<Vec<usize>>; 2],
    bunching_num_river: [Vec<Vec<usize>>; 2],
    bunching_coef_flop: [Vec<usize>; 2],
    bunching_coef_turn: [Vec<Vec<usize>>; 2],

    // store options
    storage_mode: BoardState,
    target_storage_mode: BoardState,
    num_nodes: [u64; 3],
    is_compression_enabled: bool,
    num_storage: u64,
    num_storage_ip: u64,
    num_storage_chance: u64,
    misc_memory_usage: u64,

    // global storage
    // `storage*` are used as a global storage and are referenced by `PostFlopNode::storage*`.
    // Methods like `PostFlopNode::strategy` define how the storage is used.
    node_arena: Vec<MutexLike<PostFlopNode>>,
    storage1: Vec<u8>,
    storage2: Vec<u8>,
    storage_ip: Vec<u8>,
    storage_chance: Vec<u8>,
    locking_strategy: BTreeMap<usize, Vec<f32>>,

    // result interpreter
    action_history: Vec<usize>,
    node_history: Vec<usize>,
    is_normalized_weight_cached: bool,
    turn: Card,
    river: Card,
    turn_swapped_suit: Option<(u8, u8)>,
    turn_swap: Option<u8>,
    river_swap: Option<(u8, u8)>,
    total_bet_amount: [i32; 2],
    weights: [Vec<f32>; 2],
    normalized_weights: [Vec<f32>; 2],
    cfvalues_cache: [Vec<f32>; 2],
}

/// A struct representing a node in a postflop game tree.
///
/// The nodes must be stored as `Vec<MutexLike<PostFlopNode>>`.
#[derive(Debug, Clone, Copy)]
#[repr(C)]
pub struct PostFlopNode {
    prev_action: Action,
    player: u8,
    turn: Card,
    river: Card,
    is_locked: bool,
    amount: i32,
    children_offset: u32,
    num_children: u16,
    num_elements_ip: u16,
    num_elements: u32,
    scale1: f32,
    scale2: f32,
    scale3: f32,
    storage1: *mut u8, // strategy
    storage2: *mut u8, // regrets or cfvalues
    storage3: *mut u8, // IP cfvalues
}

unsafe impl Send for PostFlopNode {}
unsafe impl Sync for PostFlopNode {}
