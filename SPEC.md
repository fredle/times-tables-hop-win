# Times Tables Hop

Say the answer out loud to hop the frog across the road before the traffic arrives.

## Problem

Young children can say an answer long before they can type one, and times tables drills are dull. A voice-controlled game lets them practise numbers, letters, first words and tables by speaking, on the family PC as well as the phone. Children repeat and correct themselves ("forty... forty-two", "twelve, no, eighteen") and are often marked wrong or not heard at all.

## Features (1.0)

- Road-crossing game: each lane shows a question and a car drives at the frog; the right answer hops the frog forward before the car arrives
- Four games picked on the start screen: numbers 1-9, letters, three-letter words, and times tables with a choice of which tables
- Answer by voice with speech recognition that runs on the PC (no server, no account); the frog hops as soon as the answer is heard, on partial results
- Typed answers always work too, so the game is playable with no microphone or when speech recognition is unavailable; the game says plainly which of the two it is using and why
- Repeats and self-corrections count: "forty... forty-two" and "twelve, no, eighteen" both pass; fillers ("um") and homophones ("bee" for b, "to" for 2) are understood
- Reeling off numbers ("six, seven, eight, nine") is a guess, not an answer: more than two different numbers in one go does not count
- Missed questions come back a couple of questions later
- Score, best score per game and the chosen tables are saved on the PC
- Block puzzle mode for the same four games: three blocks in a tray each carry a question, saying a block's answer drops it onto an 8x8 board, full rows and columns clear, no timer, three swaps a game ("swap" by voice or button), game over when nothing fits
- Listening stops whenever no game is being played, and a microphone indicator shows when it is on
- "What comes next?" game: a short number sequence with the next number missing; say or type it
- Spelling game: a word is given and the child spells it out letter by letter, by voice or keyboard, with hints as in the web version
- "Mend the bridge" as a third way to play, alongside Cross the road and Block puzzle, for the games the web version allows it with
- Speed setting on the start screen: Relaxed, Normal or Speedy

## Non-goals

- No accounts, analytics or purchases
- No cloud speech service and no audio leaving the PC
- No voiceprint or speaker check in 1.0
- No letter-sound (phonics) recognition and no "Record sounds" tool in 1.0
- No embedded web view: the game is drawn natively

## Evidence of demand

- Windows version of the iPhone app in C:\devel\code\times-tables-hop (same game rules, ported from public/*.js)
