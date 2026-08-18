use deckgym::{
    actions::Action,
    card_ids::CardId,
    database::get_card_by_enum,
    models::PlayedCard,
    test_support::{attack_action, get_test_game_with_board},
};

/// Mime Jr.'s Mime-y Shuffle: shuffle your hand into your deck, then draw a card for each card
/// in your opponent's hand. The attack counterpart of the Copycat Supporter.
#[test]
fn test_mimey_shuffle_draws_opponent_hand_size() {
    let mut game = get_test_game_with_board(
        vec![PlayedCard::from_id(CardId::B4068MimeJr)],
        vec![PlayedCard::from_id(CardId::A1001Bulbasaur)],
    );

    // Give the actor a 2-card hand and the opponent a 5-card hand.
    let mut state = game.get_state_clone();
    let filler = get_card_by_enum(CardId::A1001Bulbasaur);
    state.hands[0] = vec![filler.clone(); 2];
    state.hands[1] = vec![filler.clone(); 5];
    let deck_before = state.decks[0].cards.len();
    game.set_state(state);

    game.apply_action(&Action {
        actor: 0,
        action: attack_action(CardId::B4068MimeJr, 0),
        is_stack: false,
    });

    let state = game.get_state_clone();
    // Drew one card per card in the opponent's hand.
    assert_eq!(state.hands[0].len(), 5);
    // Our 2 hand cards went into the deck, then 5 were drawn from it.
    assert_eq!(state.decks[0].cards.len(), deck_before + 2 - 5);
    // The opponent's hand is untouched.
    assert_eq!(state.hands[1].len(), 5);
}
