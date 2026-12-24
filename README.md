# Island Resort

A holiday island building game for macOS and Linux, written in Rust with
[Bevy](https://bevy.org). Build bungalows and bars, look after your guests, and make
your resort pay before the season ends.

![Guests walk between bungalows and beach bars on a green island](docs/island.png)

## Play

You need [Rust](https://rustup.rs). On Linux you also need the
[libraries for Bevy](https://github.com/bevyengine/bevy/blob/v0.20.1/docs/linux_dependencies.md).

```sh
cargo run --release
```

The first build takes a few minutes. On a Mac, `scripts/package-macos.sh` makes an app
in `dist/`.

You have 12 days to send 60 guests home happy and save $10,000. The boat brings a guest
for every free bed. Guests sleep in a bungalow, eat at a snack bar and have fun at a beach
bar, and they pay for each visit. A colored sign above a head shows what a guest misses.
Every building costs upkeep at the end of the day, and you lose if you can't pay it.

| Action   | Keys                   | Mouse or trackpad                     |
| -------- | ---------------------- | ------------------------------------- |
| Move     | W, A, S, D or arrows   | Drag with the left or middle button   |
| Turn     | Q and E                | Drag with the right button            |
| Tilt     | R and F                | Drag up or down with the right button |
| Zoom     | + and -                | Wheel, scroll or pinch                |
| Build    | 1, 2 and 3             | Choose a building, then click         |
| Demolish | X                      | Choose "Demolish", then click         |
| Time     | Space stops, T is fast | Buttons at the top                    |
| Menu     | Escape                 | "Menu"                                |

G switches between Low and High graphics. The game starts with High when the computer
has a separate graphics card, and with Low otherwise.

`cargo run --release -- --help` lists the options, such as `--seed 42` for another
island.

## Develop

[AGENTS.md](AGENTS.md) describes the rules and checks, and
[the architecture document](docs/architecture/architecture.md) how the game is built.
