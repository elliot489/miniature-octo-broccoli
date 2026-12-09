# Blind & Bloom for macOS

A native SwiftUI client for the balatro-todo server, built on the Felt Table design. It talks only to the JSON API (`/api/v1`), so the server stays the single source of truth and Claude can keep editing the same data.

## Run it

1. Start the server (`~/.config/balatro-todo/start.sh`, or `./target/release/balatro-todo serve`).
2. Make a key for the app: `./target/release/balatro-todo key create --name mac --scope write`.
3. Open `macos/BlindAndBloom/BlindAndBloom.xcodeproj` in Xcode 16 or later and press Run (macOS 14+).
4. Enter the server address (default `http://127.0.0.1:8787`) and the key. The key is kept in `~/Library/Application Support/com.elliot489.BlindAndBloom/api-key` (readable by your user only). It is not in the keychain: the app signs ad hoc, so each rebuild has a new signature and the keychain would ask for your password after every reinstall. A key saved by an older build is moved out of the keychain on first launch.

The project signs ad hoc (`CODE_SIGN_IDENTITY = -`) so it runs without a developer account. To keep a copy in Applications, use Product > Archive, or copy the built app from Products.

## What's in it

- **Table**: the blind as the hero, the hand fanned on the felt, Play and Return, the deck to draw from, played cards as a slim pile with undo, quick add, jokers, projects and goals.
- **Plan**: the queue (drag to reorder, draw, top, split, edit, drop with undo), projects as decks of steps, and goals (tasks-only or number-based with baseline and final tests).
- **Shop**: buy, sell, reroll and reorder jokers.
- **You**: table style (Felt, Vice Nights, Vice Day, or Day by day and Nights after dark), stats with the radar, badges, hand size and the server connection.

Goals are open from the start. The rest appears as you play, following the UX review: scoring after your first card, the Shop and jokers after your first beaten blind, Projects at ten queued cards (or a task with three subtasks), Stats after a week, Badges with the first one earned. You > "Show every feature now" skips the reveal.

## Sounds

The Neon Drive set (80s synthwave): a soft pluck when you pick a card, a deal when you draw, a stab when you play, a rising note for each joker that fires (each one a step higher than the last), a riser when a blind streak of three or more days is running, and a fanfare when you beat the blind. They're synthesised by `macos/sounds/neon_drive.py` (numpy) and bundled as .m4a. Turn them off in You > Settings.

## Fonts

Fraunces (Felt numbers and headings), Anton (Vice numbers) and DM Sans (Vice headings) are bundled as static instances under the SIL Open Font License; see `macos/BlindAndBloom/Licenses`. Body text uses the system font.
