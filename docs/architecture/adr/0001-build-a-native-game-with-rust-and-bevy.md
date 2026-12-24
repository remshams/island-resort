# 0001: Build a native game with Rust and Bevy

## Status

Accepted

## Date

2026-12-24

## Context

The game should run on macOS and Linux, look modern, and work on a MacBook Air as well
as on a computer with a strong graphics card. The maintainer wants to learn how a game
works and chose Rust.

- **Godot** has a visual editor and better menus, but Rust only works through an add-on.
- **Unreal** has the most realistic graphics, but it uses C++, is large and asks for
  more than a MacBook Air offers.
- **TypeScript with PixiJS** would be the best choice for a game in the browser.
- **wgpu** alone would mean writing most of an engine.

## Decision

Use Rust and Bevy with one program for both systems. The look is stylized 3D instead
of realistic. The exact Bevy version is pinned.

## Consequences

Simulation and graphics share one language and one build. Bevy has no full editor, so
models and scenes are made in code or in other programs. Bevy releases break code
several times a year, so an upgrade is a task of its own. A web version stays possible,
because Bevy also builds for WebAssembly.
