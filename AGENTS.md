# AGENTS.md

Island Resort is a holiday island building game for macOS and Linux, written in Rust
with Bevy. The maintainer is new to game development and Rust and knows TypeScript
well. Explain ideas from both when they matter for a decision.

## Architecture documentation

Start with [the architecture document](docs/architecture/architecture.md). Use the
`architecture-docs` skill to change it, and update it in the same change when
modules, dependencies, processes or external systems change. The
[ADR index](docs/architecture/adr/README.md) records decisions.

## Code

- Game rules belong in `crates/simulation`. It must not use Bevy, files, the clock or
  random numbers without a seed. `apps/game` shows the simulation and passes on what
  the player does.
- Use the terms from the
  [domain language](docs/architecture/architecture.md#domain-language) in code, docs
  and conversation, and one word for one thing.
- Organize code by feature, not by technical layer. A feature is a Bevy plugin.
- Keep the project small. Don't add options, layers or settings before something
  needs them.
- Bevy changes its API in every release, so its version is pinned. Look up the pinned
  version's examples instead of relying on memory, and upgrade in a change of its own.

## Graphics

- The game must run at 60 frames per second on a MacBook Air with Low graphics.
- A graphics setting must never change the simulation.
- Look at the result yourself: `cargo run -- --screenshot island.png`, with
  `--graphics low` and `--graphics high`.

## Checks

- `scripts/check.sh` runs formatting, clippy, unused dependencies and all tests that
  need no window. For `crates/simulation` it also runs two stricter checks. The
  `pre-push` hook runs the script. Never push with `--no-verify`; there is no CI. The
  hooks check the files in the checkout, so commit everything before you push, and push
  the branch you are on.
  - **CRAP score**: complex code with few tests scores high, and more than 6 fails.
    Split the function or test it.
  - **Mutation tests** change the lines that differ from `main` in small ways. `MISSED`
    means that no test noticed. Add a test that does. Only a change that makes no
    difference belongs in `.cargo/mutants.toml`, with the reason.
- Before a pull request that changes what the game shows, also through
  `crates/simulation`, run these too. They open windows and disturb each other, so start
  each with `flock ~/.cache/island-resort-screen.lock` on Linux.
  - `cargo test -- --ignored` runs the end-to-end tests.
  - `scripts/speed.sh compare` builds the code before and after the change, and fails
    when frames take more than 10% longer with Low or High.
- `scripts/speed.sh limit desktop` and `limit laptop` check fixed limits. They fit the
  two computers that measure `main` every night, and a problem becomes a GitHub issue.
  Lower the frames per second in the script only on purpose, in the change that needs it,
  and say why in the commit.
- Turn on the hooks once per clone with `git config core.hooksPath .githooks`. They
  need `rustup component add llvm-tools` and
  `cargo install --locked cargo-machete cargo-llvm-cov cargo-crap cargo-mutants`.

## Tests

Put every test into the first layer that can prove the point. Move up only when that
layer cannot.

1. **Rules** in `crates/simulation`, next to the code. They take milliseconds, and most
   tests belong here.
2. **Parts of the game without a window**, next to the code in `apps/game`: one system
   or a small Bevy `App`, fed with input messages.
3. **End-to-end tests** in `apps/game/tests/`, which start the real game. Keep these to
   a few that show that the game starts and its parts work together.

Use `proptest` for a rule that must hold for every island or every input. Commit the
files it saves in `proptest-regressions/`.

## Commits

- Use Conventional Commits with the module in PascalCase, for example
  `feat(Camera): ...`, and put changes to different modules into separate commits.
