// An Asleep or Paralyzed Active cannot attack or retreat.
//
// The Pokemon Checkup flips a coin at the end of a turn to wake a sleeper, so a
// Pokemon that fails its flip is still Asleep when its own controller moves —
// this is reachable in ordinary play and was previously offering both actions.

use deckgym::{
    actions::SimpleAction,
    card_ids::CardId,
    models::{EnergyType, PlayedCard, StatusCondition},
    test_support::get_test_game_with_board,
};

/// A Caterpie carrying enough energy to attack and to pay a retreat cost.
fn charged_caterpie() -> PlayedCard {
    let mut card = PlayedCard::from_id(CardId::A1005Caterpie);
    card.attached_energy = vec![EnergyType::Grass, EnergyType::Grass, EnergyType::Grass];
    card
}

fn actions_for_player_zero(status: Option<StatusCondition>) -> Vec<SimpleAction> {
    let mut game = get_test_game_with_board(
        vec![
            charged_caterpie(),
            PlayedCard::from_id(CardId::A1001Bulbasaur),
        ],
        vec![PlayedCard::from_id(CardId::A1005Caterpie)],
    );
    if let Some(status) = status {
        let mut state = game.get_state_clone();
        state.apply_status_condition(0, 0, status);
        game.set_state(state);
    }
    let (_, actions) = game.get_state_clone().generate_possible_actions();
    actions.into_iter().map(|a| a.action).collect()
}

fn can_attack(actions: &[SimpleAction]) -> bool {
    actions.iter().any(|a| matches!(a, SimpleAction::Attack(_)))
}

fn can_retreat(actions: &[SimpleAction]) -> bool {
    actions
        .iter()
        .any(|a| matches!(a, SimpleAction::Retreat(_)))
}

#[test]
fn test_healthy_active_can_attack_and_retreat() {
    let actions = actions_for_player_zero(None);

    assert!(
        can_attack(&actions),
        "a healthy Active should be able to attack"
    );
    assert!(
        can_retreat(&actions),
        "a healthy Active should be able to retreat"
    );
}

#[test]
fn test_asleep_active_cannot_attack_or_retreat() {
    let actions = actions_for_player_zero(Some(StatusCondition::Asleep));

    assert!(
        !can_attack(&actions),
        "an Asleep Active must not be offered an attack"
    );
    assert!(
        !can_retreat(&actions),
        "an Asleep Active must not be offered a retreat"
    );
}

#[test]
fn test_paralyzed_active_cannot_attack_or_retreat() {
    let actions = actions_for_player_zero(Some(StatusCondition::Paralyzed));

    assert!(
        !can_attack(&actions),
        "a Paralyzed Active must not be offered an attack"
    );
    assert!(
        !can_retreat(&actions),
        "a Paralyzed Active must not be offered a retreat"
    );
}
