use deckgym::{
    actions::Action,
    card_ids::CardId,
    models::{EnergyType, PlayedCard},
    test_support::{attack_action, get_test_game_with_board},
};

/// Gouging Fire's Scorching Interruption: 100 damage, discard 2 Energy from this Pokémon
/// (no type named — any attached Energy), take -30 damage during the opponent's next turn.
#[test]
fn test_scorching_interruption_discards_two_untyped_energy() {
    let mut game = get_test_game_with_board(
        vec![
            PlayedCard::from_id(CardId::B3a054GougingFire).with_energy(vec![
                EnergyType::Fire,
                EnergyType::Lightning,
                EnergyType::Lightning,
            ]),
        ],
        vec![PlayedCard::from_id(CardId::B1036MegaBlazikenEx)],
    );

    game.apply_action(&Action {
        actor: 0,
        action: attack_action(CardId::B3a054GougingFire, 0),
        is_stack: false,
    });

    let state = game.get_state_clone();
    // 100 damage dealt to the defender (210 HP Mega Blaziken ex survives it).
    assert_eq!(state.get_remaining_hp(1, 0), 110);
    // Two of the three attached Energy were discarded, typed or not.
    assert_eq!(
        state.in_play_pokemon[0][0]
            .as_ref()
            .unwrap()
            .attached_energy
            .len(),
        1
    );
    assert_eq!(state.discard_energies[0].len(), 2);
}
