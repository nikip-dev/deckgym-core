#![allow(clippy::useless_conversion)]

use pyo3::prelude::*;
use pyo3::types::PyModule;
use pyo3::wrap_pyfunction;
use rand::rngs::StdRng;
use rand::SeedableRng;
use std::collections::hash_map::DefaultHasher;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};

use crate::{
    actions::{apply_action, Action},
    deck::Deck,
    game::Game,
    models::{Ability, Attack, Card, EnergyType, PlayedCard, StatusCondition, TrainerType},
    players::{create_players, fill_code_array, get_player, parse_player_code},
    state::{GameOutcome, State},
};

/// Python wrapper for EnergyType
#[pyclass]
#[derive(Clone, Copy)]
pub struct PyEnergyType {
    energy_type: EnergyType,
}

#[pymethods]
impl PyEnergyType {
    fn __repr__(&self) -> String {
        format!("{:?}", self.energy_type)
    }

    fn __str__(&self) -> String {
        format!("{}", self.energy_type)
    }

    #[getter]
    fn name(&self) -> String {
        format!("{:?}", self.energy_type)
    }
}

impl From<EnergyType> for PyEnergyType {
    fn from(energy_type: EnergyType) -> Self {
        PyEnergyType { energy_type }
    }
}

/// Python wrapper for Attack
#[pyclass]
#[derive(Clone)]
pub struct PyAttack {
    attack: Attack,
}

#[pymethods]
impl PyAttack {
    #[getter]
    fn title(&self) -> String {
        self.attack.title.clone()
    }

    #[getter]
    fn fixed_damage(&self) -> u32 {
        self.attack.fixed_damage
    }

    #[getter]
    fn effect(&self) -> Option<String> {
        self.attack.effect.clone()
    }

    #[getter]
    fn energy_required(&self) -> Vec<PyEnergyType> {
        self.attack
            .energy_required
            .iter()
            .map(|&e| e.into())
            .collect()
    }

    fn __repr__(&self) -> String {
        format!(
            "Attack(title='{}', damage={}, effect={:?})",
            self.attack.title, self.attack.fixed_damage, self.attack.effect
        )
    }
}

impl From<Attack> for PyAttack {
    fn from(attack: Attack) -> Self {
        PyAttack { attack }
    }
}

/// Python wrapper for Ability
#[pyclass]
#[derive(Clone)]
pub struct PyAbility {
    #[pyo3(get)]
    pub title: String,
    #[pyo3(get)]
    pub effect: String,
}

#[pymethods]
impl PyAbility {
    fn __repr__(&self) -> String {
        format!("Ability(title='{}', effect='{}')", self.title, self.effect)
    }
}

impl From<Ability> for PyAbility {
    fn from(ability: Ability) -> Self {
        PyAbility {
            title: ability.title,
            effect: ability.effect,
        }
    }
}

/// Python wrapper for Card
#[pyclass]
#[derive(Clone)]
pub struct PyCard {
    card: Card,
}

#[pymethods]
impl PyCard {
    #[getter]
    fn id(&self) -> String {
        self.card.get_id()
    }

    #[getter]
    fn name(&self) -> String {
        self.card.get_name()
    }

    #[getter]
    fn is_pokemon(&self) -> bool {
        matches!(self.card, Card::Pokemon(_))
    }

    #[getter]
    fn is_trainer(&self) -> bool {
        matches!(self.card, Card::Trainer(_))
    }

    #[getter]
    fn is_basic(&self) -> bool {
        self.card.is_basic()
    }

    #[getter]
    fn is_ex(&self) -> bool {
        self.card.is_ex()
    }

    #[getter]
    fn energy_type(&self) -> Option<PyEnergyType> {
        self.card.get_type().map(|t| t.into())
    }

    #[getter]
    fn attacks(&self) -> Vec<PyAttack> {
        match &self.card {
            Card::Pokemon(_) => self
                .card
                .get_attacks()
                .iter()
                .map(|a| a.clone().into())
                .collect(),
            _ => Vec::new(),
        }
    }

    #[getter]
    fn ability(&self) -> Option<PyAbility> {
        self.card.get_ability().map(|a| a.into())
    }

    #[getter]
    fn weakness(&self) -> Option<PyEnergyType> {
        match &self.card {
            Card::Pokemon(pokemon_card) => pokemon_card.weakness.map(|w| w.into()),
            _ => None,
        }
    }

    #[getter]
    fn retreat_cost(&self) -> usize {
        match &self.card {
            Card::Pokemon(pokemon_card) => pokemon_card.retreat_cost.len(),
            _ => 0,
        }
    }

    fn __repr__(&self) -> String {
        format!(
            "Card(id='{}', name='{}')",
            self.card.get_id(),
            self.card.get_name()
        )
    }
}

impl From<Card> for PyCard {
    fn from(card: Card) -> Self {
        PyCard { card }
    }
}

/// Python wrapper for PlayedCard
#[pyclass]
#[derive(Clone)]
pub struct PyPlayedCard {
    played_card: PlayedCard,
}

#[pymethods]
impl PyPlayedCard {
    #[getter]
    fn card(&self) -> PyCard {
        self.played_card.card.clone().into()
    }

    #[getter]
    fn remaining_hp(&self) -> u32 {
        self.played_card.get_remaining_hp()
    }

    #[getter]
    fn total_hp(&self) -> u32 {
        self.played_card.get_effective_total_hp()
    }

    #[getter]
    fn attached_energy(&self) -> Vec<PyEnergyType> {
        self.played_card
            .attached_energy
            .iter()
            .map(|&e| e.into())
            .collect()
    }

    #[getter]
    fn played_this_turn(&self) -> bool {
        self.played_card.played_this_turn
    }

    #[getter]
    fn ability_used(&self) -> bool {
        self.played_card.ability_used
    }

    #[getter]
    fn poisoned(&self) -> bool {
        self.played_card.is_poisoned()
    }

    #[getter]
    fn paralyzed(&self) -> bool {
        self.played_card.is_paralyzed()
    }

    #[getter]
    fn asleep(&self) -> bool {
        self.played_card.is_asleep()
    }

    #[getter]
    fn is_damaged(&self) -> bool {
        self.played_card.is_damaged()
    }

    #[getter]
    fn has_tool_attached(&self) -> bool {
        self.played_card.has_tool_attached()
    }

    /// The attached Tool's card id (e.g. `"P-A 001"`), or `None` if this
    /// Pokemon holds none.
    ///
    /// `has_tool_attached` above is boolean-only, which is exactly the gap
    /// `DeckgymHandle.position()` could not work around: a board holding a
    /// Tool could be *detected* but not *represented*, so it was refused
    /// outright rather than reconstructed with the Tool silently dropped.
    /// This getter is additive precisely so that refusal (still correct on
    /// an older build without it) becomes optional once the caller can read
    /// what is actually attached.
    #[getter]
    fn tool(&self) -> Option<String> {
        self.played_card.attached_tool.as_ref().map(|c| c.get_id())
    }

    /// The card ids of the Pokemon this one evolved from, oldest (its Basic)
    /// first, most recent previous stage last — the same order
    /// `PlayedCard::cards_behind` stores them in (`apply_evolve` appends the
    /// stage just evolved from to whatever was already behind it). Order
    /// matters: rules code reads `.last()` to mean "what this evolved from
    /// most recently" (`extra_damage_if_evolved_from_this_turn_attack`).
    /// Empty for a Pokemon that has never evolved on this board, whether
    /// it's a Basic or was placed directly as an already-evolved stage.
    ///
    /// Without this getter `DeckgymHandle.position()` can only see the
    /// current form of an evolved Pokemon, so its deck-remaining
    /// reconciliation comes up short by every pre-evolution buried in a
    /// stack and refuses the whole position. Additive for the same reason
    /// `tool` above is: a board with no evolutions in play keeps working on
    /// an older binding exactly as it does today.
    #[getter]
    fn cards_behind(&self) -> Vec<String> {
        self.played_card
            .cards_behind
            .iter()
            .map(|c| c.get_id())
            .collect()
    }

    #[getter]
    fn name(&self) -> String {
        self.played_card.get_name()
    }

    #[getter]
    fn energy_type(&self) -> Option<PyEnergyType> {
        self.played_card.get_energy_type().map(|t| t.into())
    }

    #[getter]
    fn attacks(&self) -> Vec<PyAttack> {
        self.played_card
            .get_attacks()
            .iter()
            .map(|a| a.clone().into())
            .collect()
    }

    #[getter]
    fn ability(&self) -> Option<PyAbility> {
        self.played_card.card.get_ability().map(|a| a.into())
    }

    fn __repr__(&self) -> String {
        format!(
            "PlayedCard(name='{}', hp={}/{}, energy={})",
            self.played_card.get_name(),
            self.played_card.get_remaining_hp(),
            self.played_card.get_effective_total_hp(),
            self.played_card.attached_energy.len()
        )
    }
}

impl From<PlayedCard> for PyPlayedCard {
    fn from(played_card: PlayedCard) -> Self {
        PyPlayedCard { played_card }
    }
}

/// Python wrapper for GameOutcome
#[pyclass]
#[derive(Clone)]
pub struct PyGameOutcome {
    #[pyo3(get)]
    pub winner: Option<usize>,
    #[pyo3(get)]
    pub is_tie: bool,
}

impl From<GameOutcome> for PyGameOutcome {
    fn from(outcome: GameOutcome) -> Self {
        match outcome {
            GameOutcome::Win(player) => PyGameOutcome {
                winner: Some(player),
                is_tie: false,
            },
            GameOutcome::Tie => PyGameOutcome {
                winner: None,
                is_tie: true,
            },
        }
    }
}

#[pymethods]
impl PyGameOutcome {
    fn __repr__(&self) -> String {
        if self.is_tie {
            "GameOutcome::Tie".to_string()
        } else if let Some(winner) = self.winner {
            format!("GameOutcome::Win({})", winner)
        } else {
            panic!("Invalid state: PyGameOutcome has neither a winner nor a tie.");
        }
    }
}

/// Python wrapper for Deck
#[pyclass]
pub struct PyDeck {
    deck: Deck,
}

#[pymethods]
impl PyDeck {
    #[new]
    pub fn new(deck_path: &str) -> PyResult<Self> {
        let deck = Deck::from_file(deck_path).map_err(|e| {
            PyErr::new::<pyo3::exceptions::PyIOError, _>(format!("Failed to load deck: {}", e))
        })?;
        Ok(PyDeck { deck })
    }

    fn __repr__(&self) -> String {
        format!("PyDeck(cards={})", self.deck.cards.len())
    }

    #[getter]
    fn card_count(&self) -> usize {
        self.deck.cards.len()
    }
}

/// Python wrapper for State
#[pyclass]
pub struct PyState {
    state: State,
}

#[pymethods]
impl PyState {
    #[getter]
    fn turn_count(&self) -> u8 {
        self.state.turn_count
    }

    #[getter]
    fn current_player(&self) -> usize {
        self.state.current_player
    }

    #[getter]
    fn points(&self) -> [u8; 2] {
        self.state.points
    }

    #[getter]
    fn winner(&self) -> Option<PyGameOutcome> {
        self.state.winner.map(|outcome| outcome.into())
    }

    #[getter]
    fn current_energy(&self) -> Option<PyEnergyType> {
        self.state.energy_zone[self.state.current_player]
            .current
            .map(|e| e.into())
    }

    /// The energy that will rotate into `current` at the start of the active player's next
    /// turn (visible preview).
    #[getter]
    fn next_energy(&self) -> Option<PyEnergyType> {
        self.state.energy_zone[self.state.current_player]
            .next
            .map(|e| e.into())
    }

    /// The current-slot energy for `player` (0 or 1).
    fn energy_zone_current(&self, player: usize) -> PyResult<Option<PyEnergyType>> {
        if player > 1 {
            return Err(PyErr::new::<pyo3::exceptions::PyIndexError, _>(
                "Player index must be 0 or 1",
            ));
        }
        Ok(self.state.energy_zone[player].current.map(|e| e.into()))
    }

    /// The next-slot energy for `player` (0 or 1).
    fn energy_zone_next(&self, player: usize) -> PyResult<Option<PyEnergyType>> {
        if player > 1 {
            return Err(PyErr::new::<pyo3::exceptions::PyIndexError, _>(
                "Player index must be 0 or 1",
            ));
        }
        Ok(self.state.energy_zone[player].next.map(|e| e.into()))
    }

    #[getter]
    fn has_played_support(&self) -> bool {
        self.state.has_played_support
    }

    #[getter]
    fn has_retreated(&self) -> bool {
        self.state.has_retreated
    }

    /// The card id of the Stadium currently in play (e.g. `"B2 154"`), or
    /// `None` if no Stadium is out.
    ///
    /// Ground truth for `DeckgymHandle.position()`'s deck-remaining
    /// reconciliation, which previously had to *guess* a Stadium's owner
    /// from a Basic's boosted HP plus which decklists could run it
    /// (`_guess_stadium_owner` in client.py). That heuristic cannot
    /// disambiguate a mirror match where both decks run the same Stadium —
    /// exactly `decks/hoopaxabsol.txt` vs itself, which runs one Starting
    /// Plains per side — so it silently dropped the card from `seen` for
    /// *both* seats and permanently under-counted whichever one actually
    /// played it, for the rest of the game. `State` already carries this
    /// exactly: `wrap_with_common_logic` (apply_action_helpers.rs) calls
    /// `set_active_stadium_for_player(action.actor, ..)` whenever a Stadium
    /// is played through the ordinary action path. There was simply no
    /// getter for it.
    #[getter]
    fn active_stadium(&self) -> Option<String> {
        self.state.active_stadium.as_ref().map(|c| c.get_id())
    }

    /// Which seat played the Stadium `active_stadium` names. `None` exactly
    /// when `active_stadium` is `None`.
    #[getter]
    fn active_stadium_owner(&self) -> Option<usize> {
        self.state.active_stadium_owner
    }

    /// The engine's pending mid-resolution choices, oldest first: for each
    /// stack frame, `(actor, action key strings)`. Each key is rendered the
    /// same way `PyAction.key` is (`format!("{:?}", action)`), so a key
    /// here is directly comparable to one already read off `legal_actions`.
    ///
    /// `State::move_generation_stack` (state/mod.rs) already carries this —
    /// it is what `generate_possible_actions` consults before anything else
    /// (`move_generation/mod.rs`: `state.move_generation_stack.last()`) —
    /// there was simply no getter for it. Read-only: this is enough to
    /// *observe* that the engine is waiting on a choice (for the advisor,
    /// or for debugging a position that refuses to reconstruct).
    /// *Rebuilding* a position that starts mid-choice is the harder half,
    /// and is not this getter's job — see `push_promotion_choice` below,
    /// which covers only the one entry shape that is reconstructible from
    /// board state alone, outside the effect that generated it.
    fn move_generation_stack(&self) -> Vec<(usize, Vec<String>)> {
        self.state
            .move_generation_stack
            .iter()
            .map(|(actor, actions)| (*actor, actions.iter().map(|a| format!("{:?}", a)).collect()))
            .collect()
    }

    fn is_game_over(&self) -> bool {
        self.state.is_game_over()
    }

    /// Get the hand of a specific player (0 or 1)
    fn get_hand(&self, player: usize) -> PyResult<Vec<PyCard>> {
        if player > 1 {
            return Err(PyErr::new::<pyo3::exceptions::PyIndexError, _>(
                "Player index must be 0 or 1",
            ));
        }
        Ok(self.state.hands[player]
            .iter()
            .map(|card| card.clone().into())
            .collect())
    }

    /// Get the number of cards remaining in a player's deck
    fn get_deck_size(&self, player: usize) -> PyResult<usize> {
        if player > 1 {
            return Err(PyErr::new::<pyo3::exceptions::PyIndexError, _>(
                "Player index must be 0 or 1",
            ));
        }
        Ok(self.state.decks[player].cards.len())
    }

    /// Get the discard pile of a specific player
    fn get_discard_pile(&self, player: usize) -> PyResult<Vec<PyCard>> {
        if player > 1 {
            return Err(PyErr::new::<pyo3::exceptions::PyIndexError, _>(
                "Player index must be 0 or 1",
            ));
        }
        Ok(self.state.discard_piles[player]
            .iter()
            .map(|card| card.clone().into())
            .collect())
    }

    /// Get all in-play pokemon for a specific player
    fn get_in_play_pokemon(&self, player: usize) -> PyResult<Vec<Option<PyPlayedCard>>> {
        if player > 1 {
            return Err(PyErr::new::<pyo3::exceptions::PyIndexError, _>(
                "Player index must be 0 or 1",
            ));
        }
        Ok(self.state.in_play_pokemon[player]
            .iter()
            .map(|opt_card| opt_card.as_ref().map(|card| card.clone().into()))
            .collect())
    }

    /// Get the active pokemon for a specific player (index 0)
    fn get_active_pokemon(&self, player: usize) -> PyResult<Option<PyPlayedCard>> {
        if player > 1 {
            return Err(PyErr::new::<pyo3::exceptions::PyIndexError, _>(
                "Player index must be 0 or 1",
            ));
        }
        Ok(self.state.in_play_pokemon[player][0]
            .as_ref()
            .map(|card| card.clone().into()))
    }

    /// Get the bench pokemon for a specific player (indices 1-3)
    fn get_bench_pokemon(&self, player: usize) -> PyResult<Vec<Option<PyPlayedCard>>> {
        if player > 1 {
            return Err(PyErr::new::<pyo3::exceptions::PyIndexError, _>(
                "Player index must be 0 or 1",
            ));
        }
        Ok(self.state.in_play_pokemon[player][1..4]
            .iter()
            .map(|opt_card| opt_card.as_ref().map(|card| card.clone().into()))
            .collect())
    }

    /// Get a specific pokemon by player and position
    fn get_pokemon_at_position(
        &self,
        player: usize,
        position: usize,
    ) -> PyResult<Option<PyPlayedCard>> {
        if player > 1 {
            return Err(PyErr::new::<pyo3::exceptions::PyIndexError, _>(
                "Player index must be 0 or 1",
            ));
        }
        if position > 3 {
            return Err(PyErr::new::<pyo3::exceptions::PyIndexError, _>(
                "Position index must be 0-3 (0=active, 1-3=bench)",
            ));
        }
        Ok(self.state.in_play_pokemon[player][position]
            .as_ref()
            .map(|card| card.clone().into()))
    }

    /// Get the remaining HP of a pokemon at a specific position
    fn get_remaining_hp(&self, player: usize, position: usize) -> PyResult<u32> {
        if player > 1 {
            return Err(PyErr::new::<pyo3::exceptions::PyIndexError, _>(
                "Player index must be 0 or 1",
            ));
        }
        if position > 3 {
            return Err(PyErr::new::<pyo3::exceptions::PyIndexError, _>(
                "Position index must be 0-3 (0=active, 1-3=bench)",
            ));
        }
        if let Some(pokemon) = &self.state.in_play_pokemon[player][position] {
            Ok(pokemon.get_remaining_hp())
        } else {
            Err(PyErr::new::<pyo3::exceptions::PyValueError, _>(
                "No pokemon at this position",
            ))
        }
    }

    /// Count the number of in-play pokemon of a specific energy type for a player
    fn count_in_play_of_type(&self, player: usize, energy_type: PyEnergyType) -> PyResult<usize> {
        if player > 1 {
            return Err(PyErr::new::<pyo3::exceptions::PyIndexError, _>(
                "Player index must be 0 or 1",
            ));
        }
        Ok(self
            .state
            .num_in_play_of_type(player, energy_type.energy_type))
    }

    /// Get a list of (position, pokemon) tuples for all in-play pokemon of a player
    fn enumerate_in_play_pokemon(&self, player: usize) -> PyResult<Vec<(usize, PyPlayedCard)>> {
        if player > 1 {
            return Err(PyErr::new::<pyo3::exceptions::PyIndexError, _>(
                "Player index must be 0 or 1",
            ));
        }
        Ok(self
            .state
            .enumerate_in_play_pokemon(player)
            .map(|(pos, card)| (pos, card.clone().into()))
            .collect())
    }

    /// Get a list of (position, pokemon) tuples for all bench pokemon of a player
    fn enumerate_bench_pokemon(&self, player: usize) -> PyResult<Vec<(usize, PyPlayedCard)>> {
        if player > 1 {
            return Err(PyErr::new::<pyo3::exceptions::PyIndexError, _>(
                "Player index must be 0 or 1",
            ));
        }
        Ok(self
            .state
            .enumerate_bench_pokemon(player)
            .map(|(pos, card)| (pos, card.clone().into()))
            .collect())
    }

    // --- mutation, for reconstructing an observed position ---------------------
    //
    // Search needs to start from a board that was seen rather than one the
    // engine happened to deal. These let a caller build that position, then
    // hand it back with `Env.restore`.

    /// Place Pokemon on both boards. Index 0 is active, 1-3 the bench.
    fn set_board(&mut self, player_0: Vec<PyPlayedCard>, player_1: Vec<PyPlayedCard>) {
        self.state.set_board(
            player_0.into_iter().map(|c| c.played_card).collect(),
            player_1.into_iter().map(|c| c.played_card).collect(),
        );
        // The Stadium bonus is derived from the board, so replacing the board
        // invalidates it. Refreshing here means the two setters commute and a
        // caller cannot get a Basic with a stale +20 by calling them in the
        // wrong order.
        self.state.refresh_starting_plains_bonus_all();
    }

    /// Place Pokemon on a player's bench (indices 1-3) while leaving the
    /// Active (index 0) empty.
    ///
    /// `set_board` above cannot express this board shape: it places a
    /// player's Pokemon positionally starting at index 0
    /// (`state/mod.rs::set_board`), so a caller that filters the empty
    /// Active out before calling it — the way every other reconstruction
    /// path in this binding filters `None` slots — would collapse the
    /// first bench Pokemon into the Active slot instead of leaving it
    /// empty. That is exactly wrong for the one board this exists to
    /// build: a Pokemon was just Knocked Out, survivors are on the bench,
    /// and nothing has been promoted yet. Needed alongside
    /// `push_promotion_choice` below, which requires the Active to
    /// genuinely be empty when it runs.
    fn set_bench(&mut self, player: usize, bench: Vec<PyPlayedCard>) -> PyResult<()> {
        if player > 1 {
            return Err(PyErr::new::<pyo3::exceptions::PyIndexError, _>(
                "Player index must be 0 or 1",
            ));
        }
        if bench.len() > 3 {
            return Err(PyErr::new::<pyo3::exceptions::PyValueError, _>(
                "a bench holds at most 3 Pokemon",
            ));
        }
        self.state.in_play_pokemon[player] = [None, None, None, None];
        for (i, card) in bench.into_iter().enumerate() {
            self.state.in_play_pokemon[player][i + 1] = Some(card.played_card);
        }
        self.state.refresh_starting_plains_bonus_all();
        Ok(())
    }

    /// Push the promotion choice the engine itself queues whenever
    /// `player`'s Active spot is empty: an `Activate` action for each
    /// benched Pokemon, or — if the bench is also empty — the game ending
    /// in the opponent's favor, exactly as a real empty-bench loss does.
    /// Reuses `State::trigger_promotion_or_declare_winner` (state/mod.rs)
    /// directly rather than reimplementing its bench enumeration and
    /// `Activate` construction.
    ///
    /// **Deliberately narrow.** This is the one `move_generation_stack`
    /// entry shape that is reconstructible from board state alone: an
    /// empty Active plus a bench is exactly what
    /// `trigger_promotion_or_declare_winner` itself needs, and it is the
    /// choice screen the vision side can already detect (empty Active,
    /// occupied bench). Every other pending effect (`SELECT_TARGET` for a
    /// bench-splash attack, `SELECT_CARD` for a search/discard effect, …)
    /// was generated by the specific attack or Trainer card that queued
    /// it and carries context — which cards are eligible, how much damage
    /// is pending — that is not recoverable from the board alone. Do not
    /// add a general "push an arbitrary stack frame" setter to paper over
    /// that; a caller facing one of those has no choice but the honest
    /// refusal `from_position` already gives it (`client.py`'s
    /// `_is_promotion_choice`).
    ///
    /// Call this after the board is already in the shape it describes
    /// (`set_board`/`set_bench` above) — it does not itself touch the
    /// board, only the choice stack.
    fn push_promotion_choice(&mut self, player: usize) -> PyResult<()> {
        if player > 1 {
            return Err(PyErr::new::<pyo3::exceptions::PyIndexError, _>(
                "Player index must be 0 or 1",
            ));
        }
        self.state.trigger_promotion_or_declare_winner(player);
        Ok(())
    }

    fn set_points(&mut self, player_0: u8, player_1: u8) {
        self.state.points = [player_0, player_1];
    }

    fn set_turn_count(&mut self, turn_count: u8) {
        self.state.turn_count = turn_count;
    }

    fn set_current_player(&mut self, player: usize) -> PyResult<()> {
        if player > 1 {
            return Err(PyErr::new::<pyo3::exceptions::PyIndexError, _>(
                "Player index must be 0 or 1",
            ));
        }
        self.state.current_player = player;
        Ok(())
    }

    /// Replace a player's hand. Lines are decklist lines without the count.
    /// Put a Stadium into play, or clear it with `None`.
    ///
    /// Needed because a Stadium changes what the board *means*, not just what
    /// is legal: Starting Plains gives every Basic +20 HP, so a reconstructed
    /// board without it disagrees with the screen about how much damage
    /// everything has taken. The per-Pokemon bonus is recalculated here rather
    /// than left to the caller, since it is derived state.
    #[pyo3(signature = (card_line=None, owner=None))]
    fn set_stadium(&mut self, card_line: Option<&str>, owner: Option<usize>) -> PyResult<()> {
        if let Some(player) = owner {
            if player > 1 {
                return Err(PyErr::new::<pyo3::exceptions::PyIndexError, _>(
                    "Player index must be 0 or 1",
                ));
            }
        }
        match card_line {
            None => {
                self.state.active_stadium = None;
                self.state.active_stadium_owner = None;
            }
            Some(line) => {
                let (_, card) = Card::from_str_with_count(&format!("1 {}", line))
                    .map_err(PyErr::new::<pyo3::exceptions::PyValueError, _>)?;
                self.state.active_stadium = Some(card);
                self.state.active_stadium_owner = owner;
            }
        }
        self.state.refresh_starting_plains_bonus_all();
        Ok(())
    }

    /// Set a player's Energy Zone: what they may attach now, and the preview
    /// of what comes next. `None` clears a slot.
    ///
    /// Needed to reconstruct a position rather than deal one. `State::initialize`
    /// gives the starting player an empty `current` slot, which is right on turn
    /// one and wrong on every turn after it: a rebuilt mid-game board inherits
    /// that empty slot and can never attach energy, so every line the search
    /// explores is one where the player passed their energy for the turn.
    #[pyo3(signature = (player, current=None, next=None))]
    fn set_energy_zone(
        &mut self,
        player: usize,
        current: Option<String>,
        next: Option<String>,
    ) -> PyResult<()> {
        if player > 1 {
            return Err(PyErr::new::<pyo3::exceptions::PyIndexError, _>(
                "Player index must be 0 or 1",
            ));
        }
        let parse = |name: Option<String>| -> PyResult<Option<EnergyType>> {
            match name {
                None => Ok(None),
                Some(text) => EnergyType::from_str(&text).map(Some).ok_or_else(|| {
                    PyErr::new::<pyo3::exceptions::PyValueError, _>(format!(
                        "unknown energy {:?}",
                        text
                    ))
                }),
            }
        };
        self.state.energy_zone[player].current = parse(current)?;
        self.state.energy_zone[player].next = parse(next)?;
        Ok(())
    }

    /// Spend the player-to-move's one-Supporter-per-turn allowance, or hand it
    /// back. Mirrors the `has_played_support` getter above.
    ///
    /// Needed to reconstruct a position rather than deal one, for the same
    /// reason as `set_energy_zone`. This is a turn flag: `State::new` starts it
    /// false, playing a Supporter sets it, and `end_turn_maintenance` clears
    /// it. A board rebuilt mid-turn from observation therefore always claims
    /// the Supporter is still available, so `can_play_support` keeps saying yes
    /// and `generate_possible_trainer_actions` keeps offering Cyrus after
    /// Research was already played. Without this the caller has to censor the
    /// hand instead, which puts a rule outside the legal-action generator and
    /// only works for as long as the caller's view of the hand is current.
    fn set_has_played_support(&mut self, played: bool) {
        self.state.has_played_support = played;
    }

    /// Spend the current player's once-per-turn retreat, or hand it back.
    /// Mirrors the `has_retreated` getter above, the same way
    /// `set_has_played_support` mirrors `has_played_support`.
    ///
    /// Needed for the identical reason: `hooks/retreat.rs::can_retreat` gates
    /// on `!state.has_retreated`, a turn flag `State::new` starts false and
    /// `Retreat` sets (`apply_action.rs`), reset every turn in
    /// `reset_turn_states`. A board reconstructed mid-turn from a `Position`
    /// therefore always claimed the retreat was still available, so a
    /// determinized world would happily retreat a Pokemon the real game had
    /// already retreated this turn — exactly the kind of move
    /// `ptcgp/eval/arena.py::_translate` then found nowhere in the real
    /// legal actions, one of the two turn flags (with per-Pokemon
    /// `ability_used` on `make_played_card` below) `Position` was missing
    /// alongside `has_played_support`.
    fn set_has_retreated(&mut self, retreated: bool) {
        self.state.has_retreated = retreated;
    }

    fn set_hand(&mut self, player: usize, card_lines: Vec<String>) -> PyResult<()> {
        if player > 1 {
            return Err(PyErr::new::<pyo3::exceptions::PyIndexError, _>(
                "Player index must be 0 or 1",
            ));
        }
        self.state.hands[player] = parse_card_lines(&card_lines)?;
        Ok(())
    }

    /// Replace what remains of a player's deck, in order.
    fn set_deck(&mut self, player: usize, card_lines: Vec<String>) -> PyResult<()> {
        if player > 1 {
            return Err(PyErr::new::<pyo3::exceptions::PyIndexError, _>(
                "Player index must be 0 or 1",
            ));
        }
        self.state.decks[player].cards = parse_card_lines(&card_lines)?;
        Ok(())
    }

    fn set_discard_pile(&mut self, player: usize, card_lines: Vec<String>) -> PyResult<()> {
        if player > 1 {
            return Err(PyErr::new::<pyo3::exceptions::PyIndexError, _>(
                "Player index must be 0 or 1",
            ));
        }
        self.state.discard_piles[player] = parse_card_lines(&card_lines)?;
        Ok(())
    }

    /// Get the debug string representation of the state
    fn debug_string(&self) -> String {
        self.state.debug_string()
    }

    /// Get hand size for a player
    fn get_hand_size(&self, player: usize) -> PyResult<usize> {
        if player > 1 {
            return Err(PyErr::new::<pyo3::exceptions::PyIndexError, _>(
                "Player index must be 0 or 1",
            ));
        }
        Ok(self.state.hands[player].len())
    }

    /// Get discard pile size for a player
    fn get_discard_pile_size(&self, player: usize) -> PyResult<usize> {
        if player > 1 {
            return Err(PyErr::new::<pyo3::exceptions::PyIndexError, _>(
                "Player index must be 0 or 1",
            ));
        }
        Ok(self.state.discard_piles[player].len())
    }

    /// Count the number of pokemon in play for a player
    fn count_in_play_pokemon(&self, player: usize) -> PyResult<usize> {
        if player > 1 {
            return Err(PyErr::new::<pyo3::exceptions::PyIndexError, _>(
                "Player index must be 0 or 1",
            ));
        }
        Ok(self.state.in_play_pokemon[player]
            .iter()
            .filter(|pokemon| pokemon.is_some())
            .count())
    }

    /// Check if a player has an active pokemon
    fn has_active_pokemon(&self, player: usize) -> PyResult<bool> {
        if player > 1 {
            return Err(PyErr::new::<pyo3::exceptions::PyIndexError, _>(
                "Player index must be 0 or 1",
            ));
        }
        Ok(self.state.in_play_pokemon[player][0].is_some())
    }

    /// Count the number of bench pokemon for a player
    fn count_bench_pokemon(&self, player: usize) -> PyResult<usize> {
        if player > 1 {
            return Err(PyErr::new::<pyo3::exceptions::PyIndexError, _>(
                "Player index must be 0 or 1",
            ));
        }
        Ok(self.state.in_play_pokemon[player][1..4]
            .iter()
            .filter(|pokemon| pokemon.is_some())
            .count())
    }

    fn __repr__(&self) -> String {
        format!(
            "PyState(turn={}, player={}, points={:?}, game_over={})",
            self.state.turn_count,
            self.state.current_player,
            self.state.points,
            self.state.is_game_over()
        )
    }
}

/// Python wrapper for Game
#[pyclass(unsendable)]
pub struct PyGame {
    game: Game<'static>,
}

#[pymethods]
impl PyGame {
    #[new]
    #[pyo3(signature = (deck_a_path, deck_b_path, players=None, seed=None))]
    pub fn new(
        deck_a_path: &str,
        deck_b_path: &str,
        players: Option<Vec<String>>,
        seed: Option<u64>,
    ) -> PyResult<Self> {
        let deck_a = Deck::from_file(deck_a_path).map_err(|e| {
            PyErr::new::<pyo3::exceptions::PyIOError, _>(format!("Failed to load deck A: {}", e))
        })?;
        let deck_b = Deck::from_file(deck_b_path).map_err(|e| {
            PyErr::new::<pyo3::exceptions::PyIOError, _>(format!("Failed to load deck B: {}", e))
        })?;

        let player_codes = if let Some(player_strs) = players {
            let mut codes = Vec::new();
            for player_str in player_strs {
                let code = parse_player_code(&player_str)
                    .map_err(PyErr::new::<pyo3::exceptions::PyValueError, _>)?;
                codes.push(code);
            }
            Some(codes)
        } else {
            None
        };

        let cli_players = fill_code_array(player_codes);
        let rust_players = create_players(deck_a, deck_b, cli_players);
        let game_seed = seed.unwrap_or_else(rand::random::<u64>);
        let game = Game::new(rust_players, game_seed);

        Ok(PyGame { game })
    }

    fn play(&mut self) -> Option<PyGameOutcome> {
        self.game.play().map(|outcome| outcome.into())
    }

    fn get_state(&self) -> PyState {
        PyState {
            state: self.game.get_state_clone(),
        }
    }

    fn play_tick(&mut self) -> String {
        let action = self.game.play_tick();
        format!("{:?}", action.action)
    }

    fn __repr__(&self) -> String {
        let state = self.game.get_state_clone();
        format!(
            "PyGame(turn={}, current_player={}, game_over={})",
            state.turn_count,
            state.current_player,
            state.is_game_over()
        )
    }
}

/// Simulation results
#[pyclass]
pub struct PySimulationResults {
    #[pyo3(get)]
    pub total_games: u32,
    #[pyo3(get)]
    pub player_a_wins: u32,
    #[pyo3(get)]
    pub player_b_wins: u32,
    #[pyo3(get)]
    pub ties: u32,
    #[pyo3(get)]
    pub player_a_win_rate: f32,
    #[pyo3(get)]
    pub player_b_win_rate: f32,
    #[pyo3(get)]
    pub tie_rate: f32,
}

#[pymethods]
impl PySimulationResults {
    fn __repr__(&self) -> String {
        format!(
            "SimulationResults(games={}, A_wins={} ({:.1}%), B_wins={} ({:.1}%), ties={} ({:.1}%))",
            self.total_games,
            self.player_a_wins,
            self.player_a_win_rate * 100.0,
            self.player_b_wins,
            self.player_b_win_rate * 100.0,
            self.ties,
            self.tie_rate * 100.0
        )
    }
}

/// Run multiple game simulations
#[pyfunction]
#[pyo3(signature = (deck_a_path, deck_b_path, players=None, num_simulations=100, seed=None))]
pub fn py_simulate(
    deck_a_path: &str,
    deck_b_path: &str,
    players: Option<Vec<String>>,
    num_simulations: u32,
    seed: Option<u64>,
) -> PyResult<PySimulationResults> {
    let deck_a = Deck::from_file(deck_a_path).map_err(|e| {
        PyErr::new::<pyo3::exceptions::PyIOError, _>(format!("Failed to load deck A: {}", e))
    })?;
    let deck_b = Deck::from_file(deck_b_path).map_err(|e| {
        PyErr::new::<pyo3::exceptions::PyIOError, _>(format!("Failed to load deck B: {}", e))
    })?;

    let player_codes = if let Some(player_strs) = players {
        let mut codes = Vec::new();
        for player_str in player_strs {
            let code = parse_player_code(&player_str)
                .map_err(PyErr::new::<pyo3::exceptions::PyValueError, _>)?;
            codes.push(code);
        }
        Some(codes)
    } else {
        None
    };

    let cli_players = fill_code_array(player_codes);

    // Run simulations
    let mut wins_per_deck = [0u32, 0u32, 0u32]; // [player_a, player_b, ties]

    for _ in 0..num_simulations {
        let players = create_players(deck_a.clone(), deck_b.clone(), cli_players.clone());
        let game_seed = seed.unwrap_or_else(rand::random::<u64>);
        let mut game = Game::new(players, game_seed);
        let outcome = game.play();

        match outcome {
            Some(GameOutcome::Win(winner)) => {
                if winner < 2 {
                    wins_per_deck[winner] += 1;
                } else {
                    return Err(PyErr::new::<pyo3::exceptions::PyValueError, _>(format!(
                        "Invalid winner index: {}",
                        winner
                    )));
                }
            }
            Some(GameOutcome::Tie) | None => {
                wins_per_deck[2] += 1;
            }
        }
    }

    Ok(PySimulationResults {
        total_games: num_simulations,
        player_a_wins: wins_per_deck[0],
        player_b_wins: wins_per_deck[1],
        ties: wins_per_deck[2],
        player_a_win_rate: wins_per_deck[0] as f32 / num_simulations as f32,
        player_b_win_rate: wins_per_deck[1] as f32 / num_simulations as f32,
        tie_rate: wins_per_deck[2] as f32 / num_simulations as f32,
    })
}

/// Python wrapper for Action.
///
/// `Action` derives only `Clone + PartialEq`, but its three fields (`usize`,
/// `SimpleAction`, `bool`) are all `Hash`, so we hash them individually rather
/// than changing the upstream derive. Hashing matters because tree searches
/// key child nodes by action.
#[pyclass(name = "Action")]
#[derive(Clone)]
pub struct PyAction {
    pub(crate) action: Action,
}

#[pymethods]
impl PyAction {
    /// The player this action belongs to.
    #[getter]
    fn actor(&self) -> usize {
        self.action.actor
    }

    /// Whether this action resolves a pending effect rather than starting one.
    #[getter]
    fn is_stack(&self) -> bool {
        self.action.is_stack
    }

    /// Stable textual identity of the underlying `SimpleAction`, for logging
    /// and for building a flat action index on the Python side.
    #[getter]
    fn key(&self) -> String {
        format!("{:?}", self.action.action)
    }

    fn __repr__(&self) -> String {
        format!(
            "Action(actor={}, {:?})",
            self.action.actor, self.action.action
        )
    }

    fn __eq__(&self, other: &PyAction) -> bool {
        self.action == other.action
    }

    fn __hash__(&self) -> u64 {
        let mut hasher = DefaultHasher::new();
        self.action.actor.hash(&mut hasher);
        self.action.action.hash(&mut hasher);
        self.action.is_stack.hash(&mut hasher);
        hasher.finish()
    }
}

/// A driveable environment: owns a `State` and its RNG, and nothing else.
///
/// `PyGame` runs simulations - `play()` plays to completion, and `play_tick()`
/// lets the Rust-side `Player` choose the move and returns a formatted string.
/// `PyEnv` instead lets the caller enumerate legal actions, apply a chosen one,
/// and restore an earlier position, which is what a tree search needs.
///
/// It deliberately skips `Game` and the `Player` trait. Every action is chosen
/// externally, so the player machinery is unused, and avoiding `Game` also
/// avoids threading its event-handler lifetime through the binding.
#[pyclass(unsendable, name = "Env")]
pub struct PyEnv {
    state: State,
    rng: StdRng,
}

#[pymethods]
impl PyEnv {
    #[new]
    #[pyo3(signature = (deck_a_path, deck_b_path, seed))]
    fn new(deck_a_path: &str, deck_b_path: &str, seed: u64) -> PyResult<Self> {
        let deck_a = Deck::from_file(deck_a_path).map_err(|e| {
            PyErr::new::<pyo3::exceptions::PyIOError, _>(format!("Failed to load deck A: {}", e))
        })?;
        let deck_b = Deck::from_file(deck_b_path).map_err(|e| {
            PyErr::new::<pyo3::exceptions::PyIOError, _>(format!("Failed to load deck B: {}", e))
        })?;
        let mut rng = StdRng::seed_from_u64(seed);
        let state = State::initialize(&deck_a, &deck_b, &mut rng);
        Ok(PyEnv { state, rng })
    }

    /// `(acting player, legal actions)`. The list is empty only when the game
    /// is over.
    fn legal_actions(&self) -> (usize, Vec<PyAction>) {
        if self.state.is_game_over() {
            return (self.state.current_player, Vec::new());
        }
        let (actor, actions) = self.state.generate_possible_actions();
        (
            actor,
            actions
                .into_iter()
                .map(|action| PyAction { action })
                .collect(),
        )
    }

    fn apply(&mut self, action: &PyAction) {
        apply_action(&mut self.rng, &mut self.state, &action.action);
    }

    /// Ask one of the engine's own players what it would do from the current
    /// position, without handing control of the env over to it.
    ///
    /// `PyEnv` deliberately has no decision hook of its own (see the type
    /// doc comment above) — every action is chosen externally — which made
    /// "our search vs the engine's own e3" inexpressible: there was no seat
    /// for anything but an external caller. This is that seat, added rather
    /// than routed through `Game`/`Player`, so it stays true to why `PyEnv`
    /// skips them in the first place.
    ///
    /// `code` is the same player-code syntax the CLI and `py_simulate`
    /// already accept ("r", "e3", "aa", ...), parsed with the same
    /// `parse_player_code`. The player is bound to whichever of
    /// `deck_a_path`/`deck_b_path` belongs to the player actually on turn —
    /// `PyEnv::new`'s convention is seat 0 = deck_a, seat 1 = deck_b, and
    /// `legal_actions`'s `actor` is that same seat.
    ///
    /// Constructing the player fresh on every call is fine: `ExpectiMiniMaxPlayer`
    /// replans from scratch per decision regardless, and the cost is trivial
    /// next to the search this is being compared against.
    ///
    /// Returns the chosen action's index into the exact ordering
    /// `legal_actions` would hand back for this same position — not the
    /// action itself, a `PyAction` cannot outlive the `Vec` it is cloned
    /// from without a second binding — so a caller re-reads `legal_actions()`
    /// and indexes into it. The two calls see the same state, and
    /// `generate_possible_actions` is a pure function of `&State`, so the
    /// ordering matches.
    ///
    /// Uses the env's own RNG, like `apply`, so a run seeded once stays
    /// reproducible end to end rather than drawing from an unseeded source
    /// only reachable through this one method.
    fn decide_with(&mut self, code: &str, deck_a_path: &str, deck_b_path: &str) -> PyResult<usize> {
        let (actor, actions) = self.state.generate_possible_actions();
        if actions.is_empty() {
            return Err(PyErr::new::<pyo3::exceptions::PyValueError, _>(
                "no legal actions: the game is over",
            ));
        }
        let player_code =
            parse_player_code(code).map_err(PyErr::new::<pyo3::exceptions::PyValueError, _>)?;
        let deck_path = if actor == 0 { deck_a_path } else { deck_b_path };
        let deck = Deck::from_file(deck_path).map_err(|e| {
            PyErr::new::<pyo3::exceptions::PyIOError, _>(format!("Failed to load deck: {}", e))
        })?;
        let mut player = get_player(deck, &player_code);
        let chosen = player.decision_fn(&mut self.rng, &self.state, &actions);
        actions.iter().position(|a| *a == chosen).ok_or_else(|| {
            PyErr::new::<pyo3::exceptions::PyValueError, _>(
                "player returned an action outside its own possible_actions",
            )
        })
    }

    fn is_over(&self) -> bool {
        self.state.is_game_over()
    }

    fn result(&self) -> Option<PyGameOutcome> {
        self.state.winner.map(|outcome| outcome.into())
    }

    /// A restorable copy of the current position.
    fn snapshot(&self) -> PyState {
        PyState {
            state: self.state.clone(),
        }
    }

    fn restore(&mut self, snap: &PyState) {
        self.state = snap.state.clone();
    }

    /// Reseed the RNG, resampling future chance outcomes without touching the
    /// board. Used to sample one determinized world per search iteration.
    fn reseed(&mut self, seed: u64) {
        self.rng = StdRng::seed_from_u64(seed);
    }

    /// The full current state. Callers are responsible for not showing one
    /// player the other's hidden information.
    #[getter]
    fn state(&self) -> PyState {
        PyState {
            state: self.state.clone(),
        }
    }

    #[getter]
    fn turn_count(&self) -> u8 {
        self.state.turn_count
    }

    #[getter]
    fn current_player(&self) -> usize {
        self.state.current_player
    }

    fn __repr__(&self) -> String {
        format!(
            "Env(turn={}, current_player={}, game_over={})",
            self.state.turn_count,
            self.state.current_player,
            self.state.is_game_over()
        )
    }
}

/// Parse decklist lines (without counts) into cards.
fn parse_card_lines(lines: &[String]) -> PyResult<Vec<Card>> {
    let mut cards = Vec::with_capacity(lines.len());
    for line in lines {
        let (_, card) = Card::from_str_with_count(&format!("1 {}", line))
            .map_err(PyErr::new::<pyo3::exceptions::PyValueError, _>)?;
        cards.push(card);
    }
    Ok(cards)
}

/// Build a `PlayedCard` for placing on a board.
///
/// `card_line` is a decklist line without the count, e.g. `"Hoopa ex B4 103"`,
/// reusing the same parser decks are read with rather than adding a second
/// way to name a card.
#[pyfunction]
#[pyo3(signature = (
    card_line,
    damage=0,
    energy=None,
    played_this_turn=false,
    asleep=false,
    paralyzed=false,
    poisoned=false,
    burned=false,
    confused=false,
    tool=None,
    cards_behind=None,
    ability_used=false,
))]
#[allow(clippy::too_many_arguments)]
pub fn make_played_card(
    card_line: &str,
    damage: u32,
    energy: Option<Vec<String>>,
    played_this_turn: bool,
    asleep: bool,
    paralyzed: bool,
    poisoned: bool,
    burned: bool,
    confused: bool,
    tool: Option<String>,
    cards_behind: Option<Vec<String>>,
    ability_used: bool,
) -> PyResult<PyPlayedCard> {
    let (_, card) = Card::from_str_with_count(&format!("1 {}", card_line))
        .map_err(PyErr::new::<pyo3::exceptions::PyValueError, _>)?;

    // The parser keys off the set code and ignores the name, so a mismatched
    // pair silently yields a different card - "Swablu B2 097" returned Alolan
    // Muk. Refuse it: a wrong Pokemon on a reconstructed board produces a
    // legal-looking position that is simply not the game being played.
    let named = card_line
        .rsplitn(3, ' ')
        .nth(2)
        .unwrap_or("")
        .trim()
        .to_lowercase();
    let actual = card.get_name().to_lowercase();
    if !named.is_empty() && named != actual {
        return Err(PyErr::new::<pyo3::exceptions::PyValueError, _>(format!(
            "card id in {:?} is {}, not {:?} - check the set code",
            card_line,
            card.get_name(),
            named
        )));
    }

    let mut attached = Vec::new();
    for name in energy.unwrap_or_default() {
        let parsed = EnergyType::from_str(&name).ok_or_else(|| {
            PyErr::new::<pyo3::exceptions::PyValueError, _>(format!("unknown energy {:?}", name))
        })?;
        attached.push(parsed);
    }

    // `tool` is a bare card id (e.g. "P-A 001"), not a "name id" line like
    // `card_line` above: `Card::from_str_with_count` only ever reads the
    // last two whitespace-separated tokens, so the name-match guard above
    // exists purely as a caller-facing typo check, not because the lookup
    // needs it. A Tool has no such caller-supplied name to check against
    // here, so the guard is just: is it actually a Tool.
    let attached_tool = match tool {
        None => None,
        Some(id) => {
            let (_, tool_card) = Card::from_str_with_count(&format!("1 {}", id))
                .map_err(PyErr::new::<pyo3::exceptions::PyValueError, _>)?;
            match &tool_card {
                Card::Trainer(t) if t.trainer_card_type == TrainerType::Tool => Some(tool_card),
                _ => {
                    return Err(PyErr::new::<pyo3::exceptions::PyValueError, _>(format!(
                        "{:?} is not a Tool card",
                        id
                    )))
                }
            }
        }
    };

    let base_hp = match &card {
        Card::Pokemon(p) => p.hp,
        _ => {
            return Err(PyErr::new::<pyo3::exceptions::PyValueError, _>(
                "only Pokemon can be placed on the board",
            ))
        }
    };

    // `cards_behind` restores the pre-evolution stack sitting under this
    // card, oldest (the Basic) first — the same order `PlayedCard` itself
    // maintains (`apply_evolve` in apply_action.rs) and that `.cards_behind`
    // on `PyPlayedCard` reads back out. Bare card ids like `tool` above, not
    // "name id" lines: there is no caller-supplied name to check them
    // against, only whether the id resolves at all and names a Pokemon —
    // KO, retreat-to-hand, and shuffle-into-deck all discard/move this whole
    // stack together with the current form (state/mod.rs::discard_from_play,
    // apply_action.rs's return/shuffle handlers), so restoring it wrong
    // would misreconstruct more than a card count.
    let mut restored_cards_behind = Vec::new();
    for id in cards_behind.unwrap_or_default() {
        let (_, behind_card) = Card::from_str_with_count(&format!("1 {}", id))
            .map_err(PyErr::new::<pyo3::exceptions::PyValueError, _>)?;
        match &behind_card {
            Card::Pokemon(_) => restored_cards_behind.push(behind_card),
            _ => {
                return Err(PyErr::new::<pyo3::exceptions::PyValueError, _>(format!(
                    "{:?} in cards_behind is not a Pokemon card",
                    id
                )))
            }
        }
    }

    // Special Conditions change what is *legal*, not just what is good: an
    // asleep or paralyzed Pokemon cannot attack or retreat. A reconstructed
    // board that drops them offers moves the game will refuse.
    //
    // Set raw rather than through `State::apply_status_condition`, which checks
    // immunity: this is describing a condition the board is already showing,
    // not applying a new one, and the game has already had its say.
    let mut played_card = PlayedCard::new(
        card,
        damage,
        base_hp,
        attached,
        played_this_turn,
        restored_cards_behind,
    );
    played_card.attached_tool = attached_tool;
    // A per-turn flag on the Pokemon, not a status condition: move_generation_
    // abilities.rs gates every `AbilityMechanic` on `!card.ability_used`, set
    // when `UseAbility` is applied (apply_action_helpers.rs's
    // `wrap_with_common_logic`) and cleared at the start of that Pokemon's
    // owner's next turn (`PlayedCard`'s own turn-reset, played_card.rs).
    // `PyPlayedCard.ability_used` has read this since `engine.lock`'s first
    // entry; there was simply no way to set it when rebuilding a board, so
    // a reconstructed mid-turn position always claimed a used ability was
    // fresh and a search could pick `UseAbility` for a Pokemon that had
    // already used it this turn -- one of the two turn flags (with the
    // state-level `has_retreated` above) `Position` was missing alongside
    // `has_played_support`.
    played_card.ability_used = ability_used;
    for (wanted, status) in [
        (asleep, StatusCondition::Asleep),
        (paralyzed, StatusCondition::Paralyzed),
        (poisoned, StatusCondition::Poisoned),
        (burned, StatusCondition::Burned),
        (confused, StatusCondition::Confused),
    ] {
        if wanted {
            played_card.set_status_raw(status);
        }
    }

    Ok(PyPlayedCard { played_card })
}

/// Get available player types
#[pyfunction]
pub fn get_player_types() -> HashMap<String, String> {
    let mut types = HashMap::new();
    types.insert("r".to_string(), "Random Player".to_string());
    types.insert("aa".to_string(), "Attach-Attack Player".to_string());
    types.insert("et".to_string(), "End Turn Player".to_string());
    types.insert("h".to_string(), "Human Player".to_string());
    types.insert("w".to_string(), "Weighted Random Player".to_string());
    types.insert("m".to_string(), "MCTS Player".to_string());
    types.insert("v".to_string(), "Value Function Player".to_string());
    types.insert("e".to_string(), "Expectiminimax Player".to_string());
    types
}

/// Python module definition
pub fn deckgym(_py: Python, m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<PyEnergyType>()?;
    m.add_class::<PyAttack>()?;
    m.add_class::<PyAbility>()?;
    m.add_class::<PyCard>()?;
    m.add_class::<PyPlayedCard>()?;
    m.add_class::<PyDeck>()?;
    m.add_class::<PyGame>()?;
    m.add_class::<PyState>()?;
    m.add_class::<PyGameOutcome>()?;
    m.add_class::<PySimulationResults>()?;
    m.add_class::<PyAction>()?;
    m.add_class::<PyEnv>()?;
    m.add_function(wrap_pyfunction!(py_simulate, m)?)?;
    m.add_function(wrap_pyfunction!(get_player_types, m)?)?;
    m.add_function(wrap_pyfunction!(make_played_card, m)?)?;
    Ok(())
}
