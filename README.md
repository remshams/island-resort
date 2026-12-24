# Island Resort

A holiday island building game for macOS and Linux, written in Rust with
[Bevy](https://bevy.org). So far you can look around on an island. Hotels, guests and
money come next.

![A green island with palms and white beaches in a blue sea](docs/island.png)

## Play

You need [Rust](https://rustup.rs). On Linux you also need the
[libraries for Bevy](https://github.com/bevyengine/bevy/blob/v0.20.1/docs/linux_dependencies.md).

```sh
cargo run --release
```

The first build takes a few minutes. On a Mac, `scripts/package-macos.sh` makes an app
in `dist/`.

| Action  | Keys                        | Mouse or trackpad                     |
| ------- | --------------------------- | ------------------------------------- |
| Move    | W, A, S, D or arrows        | Drag with the left or middle button   |
| Turn    | Q and E                     | Drag with the right button            |
| Tilt    | R and F                     | Drag up or down with the right button |
| Zoom    | + and -                     | Wheel, scroll or pinch                |

G switches between Low and High graphics. The game starts with High when the computer
has a separate graphics card, and with Low otherwise.

`cargo run --release -- --help` lists the options, such as `--seed 42` for another
island.

## Develop

[AGENTS.md](AGENTS.md) describes the rules and checks, and
[the architecture document](docs/architecture/architecture.md) how the game is built.
