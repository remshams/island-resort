# 0002: Keep the rules in a core without Bevy

## Status

Accepted

## Date

2026-12-24

## Context

A resort game has many rules that depend on each other: money, guests, buildings and
time. Testing them through the window would be slow and fragile. Bevy could hold the
rules in its own systems, which is the usual way, but then each test needs a Bevy app,
and every Bevy upgrade touches the rules.

## Decision

`crates/simulation` holds the rules and has no dependency on Bevy. It uses no files, no
clock and no random numbers without a seed. The same seed and the same actions always
give the same result, on every computer. For that it uses only basic arithmetic on
floating-point numbers, and no functions such as `sin` that differ between systems.

`apps/game` shows the state and passes on what the player does.

## Consequences

Unit and property tests cover the rules in milliseconds. Saved games and replays can
rely on the same results everywhere. The game has to copy what it shows from the
simulation into Bevy, which is extra code when things start to move.
