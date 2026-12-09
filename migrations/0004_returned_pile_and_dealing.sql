-- Cards sent back from the hand wait in a returned pile, out of the deck, until the pile is
-- shuffled back in (to the bottom of the deck).
ALTER TABLE tasks ADD COLUMN returned_at TEXT;
-- The day a scheduled task was last dealt into the hand on its own, so a card the player
-- returns is not dealt again the same day.
ALTER TABLE tasks ADD COLUMN dealt_on TEXT;
