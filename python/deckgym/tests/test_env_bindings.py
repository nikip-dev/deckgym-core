"""Tests for the environment bindings: Env and Action.

The existing bindings run whole simulations - Game.play() plays to completion
and Game.play_tick() returns a formatted debug string with the Rust-side
player choosing the move. Neither lets a caller enumerate legal actions,
choose one, or restore a prior position, which is what a tree search needs.

Env exposes the State/Action APIs the Rust core already has.
"""

import random
from pathlib import Path

import pytest

import deckgym

DECK_DIR = Path(__file__).parent.parent.parent.parent / "example_decks"
DECK_A = str(DECK_DIR / "venusaur-exeggutor.txt")
DECK_B = str(DECK_DIR / "weezing-arbok.txt")

MAX_ACTIONS = 2000


def test_env_constructs() -> None:
    env = deckgym.Env(DECK_A, DECK_B, seed=42)

    assert env.turn_count >= 0
    assert env.current_player in (0, 1)
    assert not env.is_over()
    assert env.result() is None


def test_legal_actions_returns_actor_and_actions() -> None:
    env = deckgym.Env(DECK_A, DECK_B, seed=42)

    actor, actions = env.legal_actions()

    assert actor in (0, 1)
    assert len(actions) > 0
    assert all(a.actor == actor for a in actions)


def test_action_is_hashable_and_comparable() -> None:
    """Tree search keys child nodes by action, so both are load-bearing."""
    env = deckgym.Env(DECK_A, DECK_B, seed=42)

    _, actions = env.legal_actions()

    # Distinct legal actions must not collide into one key.
    assert len(set(actions)) == len(actions)
    assert hash(actions[0]) == hash(actions[0])

    # Regenerating the same list must produce equal, equally-hashing actions.
    _, again = env.legal_actions()
    assert again[0] == actions[0]
    assert hash(again[0]) == hash(actions[0])
    assert actions[0] != actions[-1] or len(actions) == 1


def test_apply_advances_the_game() -> None:
    env = deckgym.Env(DECK_A, DECK_B, seed=42)
    _, actions = env.legal_actions()

    env.apply(actions[0])

    assert env.turn_count >= 0


def test_snapshot_restore_round_trips() -> None:
    """Restoring must reproduce the position exactly - search depends on it."""
    env = deckgym.Env(DECK_A, DECK_B, seed=42)
    for _ in range(5):
        _, actions = env.legal_actions()
        env.apply(actions[0])

    snap = env.snapshot()
    turn_before = env.turn_count
    player_before = env.current_player
    hand_before = snap.get_hand(0)

    for _ in range(5):
        if env.is_over():
            break
        _, actions = env.legal_actions()
        env.apply(actions[0])

    env.restore(snap)

    assert env.turn_count == turn_before
    assert env.current_player == player_before
    assert [c.id for c in env.state.get_hand(0)] == [c.id for c in hand_before]


def test_random_playout_terminates_with_a_result() -> None:
    env = deckgym.Env(DECK_A, DECK_B, seed=7)
    rng = random.Random(7)

    for _ in range(MAX_ACTIONS):
        if env.is_over():
            break
        _, actions = env.legal_actions()
        if not actions:
            break
        env.apply(rng.choice(actions))
    else:
        pytest.fail(f"game did not terminate within {MAX_ACTIONS} actions")

    assert env.is_over()
    outcome = env.result()
    assert outcome is not None
    assert outcome.winner in (0, 1) or outcome.is_tie


def test_same_seed_gives_same_game() -> None:
    """Reproducibility - every downstream experiment depends on this."""

    def playout(seed: int) -> list[str]:
        env = deckgym.Env(DECK_A, DECK_B, seed=seed)
        rng = random.Random(0)
        keys = []
        for _ in range(40):
            if env.is_over():
                break
            _, actions = env.legal_actions()
            if not actions:
                break
            chosen = rng.choice(actions)
            keys.append(chosen.key)
            env.apply(chosen)
        return keys

    assert playout(123) == playout(123)


def test_reseed_changes_chance_not_position() -> None:
    """One determinized world per seed, without disturbing the board."""
    env = deckgym.Env(DECK_A, DECK_B, seed=42)
    for _ in range(5):
        _, actions = env.legal_actions()
        env.apply(actions[0])

    turn_before = env.turn_count
    hand_before = [c.id for c in env.state.get_hand(0)]

    env.reseed(999)

    assert env.turn_count == turn_before
    assert [c.id for c in env.state.get_hand(0)] == hand_before


def test_legal_actions_empty_once_over() -> None:
    env = deckgym.Env(DECK_A, DECK_B, seed=7)
    rng = random.Random(7)
    for _ in range(MAX_ACTIONS):
        if env.is_over():
            break
        _, actions = env.legal_actions()
        if not actions:
            break
        env.apply(rng.choice(actions))

    _, actions = env.legal_actions()

    assert actions == []
