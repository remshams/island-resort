# Island Resort architecture

Island Resort is one native program for macOS and Linux, written in Rust with the game
engine Bevy ([ADR 0001](adr/0001-build-a-native-game-with-rust-and-bevy.md)). The rules
of the game live in a crate that knows nothing about graphics, so that tests can run
them without a window
([ADR 0002](adr/0002-keep-the-rules-in-a-core-without-bevy.md)). So far the program
shows one island and lets the player look around.

## Domain language

- **Island**: the land and the sea around it, a square map of 128 by 128 tiles.
- **Seed**: the number an island is made from. The same seed always gives the same
  island.
- **Tile**: a square of the map, one unit wide. Buildings will stand on tiles.
- **Corner**: a point where tiles meet. The island stores one height per corner.
- **Ground**: what a tile is: water, beach or grass.
- **Building ground**: a tile that is dry and flat enough for a building.
- **Palm**: a tree on the beach or grass.
- **Sea level**: height 0. Everything below is under water.
- **Quality**: how much work the graphics card gets, Low or High.
- **Picture**: the image of the island before it is enlarged to the window.
- **View**: where the camera is and what it looks at.

## Context

```mermaid
---
title: Island Resort and its surroundings
---
flowchart TD
    player(["Player<br>Looks around the island"]):::person
    game["Island Resort<br>Simulates and shows the island"]:::system
    gpu["Graphics card<br>Metal or Vulkan"]:::external
    file[("Screenshot<br>PNG file")]:::store
    output["stdout<br>Frame rates"]:::external
    failed["stderr<br>exit 1 or 2"]:::error
    player -->|uses keyboard, mouse and trackpad| game
    game -->|sends meshes and shaders| gpu
    game -->|writes with --screenshot| file
    game -->|prints frame rates with --benchmark| output
    game --x|names the mistake| failed
```

The program uses no network and saves nothing else.

## Modules and dependencies

```mermaid
---
title: Modules of the game
---
flowchart TD
    main["main<br>apps/game/src/main.rs<br>Opens the window, joins the plugins"]:::module
    options["options<br>apps/game/src/options.rs<br>Reads the command line"]:::module
    capture["capture<br>apps/game/src/capture.rs<br>Screenshots, frame rate measurements and a pressed key"]:::module
    hud["hud<br>apps/game/src/hud.rs<br>Frame rate and help text"]:::module
    graphics["graphics<br>apps/game/src/graphics.rs<br>Applies Low or High quality"]:::module
    camera["camera<br>apps/game/src/camera.rs<br>Turns input into a view of the island"]:::module
    island["island<br>apps/game/src/island.rs<br>Holds the island that is shown"]:::module
    scenery["scenery<br>apps/game/src/scenery/mod.rs<br>Ground, sea, palms and sky"]:::module
    simulation["simulation<br>crates/simulation<br>The island and later all rules"]:::module
    main --> options & capture & hud & graphics & camera & scenery & island
    options --> graphics & capture
    capture --> graphics
    hud --> graphics
    graphics --> camera & scenery
    camera --> island & simulation
    scenery --> island & simulation
    island --> simulation
```

Cargo makes sure that `simulation` cannot use Bevy, because its
[manifest](../../crates/simulation/Cargo.toml) does not list it. Nothing enforces the
arrows between the modules of `apps/game`, so check them in review.

Each module of `apps/game` except `main` and `options` is a Bevy plugin: a function that
adds the data and the systems of one feature. A system is a function that Bevy calls
every frame, or once at the start, with the data that its parameters ask for.

World coordinates are the same as island coordinates, with y up, so nothing converts
between the two.

## Runtime flow

```mermaid
---
title: From start to the first picture
---
sequenceDiagram
    actor Player
    participant main
    participant island
    participant simulation
    participant graphics
    participant scenery
    participant camera
    Player->>main: starts the game
    main->>island: seed
    island->>simulation: Island::new(seed)
    simulation-->>island: heights and palms
    graphics->>graphics: picks Low or High for the graphics card
    scenery->>island: reads heights and palms, builds the meshes once
    camera->>camera: adds the island camera
    graphics->>camera: adds effects, draws into the picture
    graphics-->>Player: shows the picture in the window
```

```mermaid
---
title: One frame while the player moves
---
sequenceDiagram
    actor Player
    participant camera
    participant simulation
    participant graphics
    Player->>camera: holds W
    camera->>camera: moves the target view, glides toward it
    camera->>simulation: height below the camera and the focus
    simulation-->>camera: heights
    camera->>graphics: new camera position
    graphics-->>Player: next picture
```

## Graphics

| | Low | High |
| --- | --- | --- |
| Picture | At most 1080 rows, enlarged to the window | Same size as the window |
| Smooth edges | FXAA | TAA, which uses earlier frames |
| Shadow maps | 3 of 2048 pixels | 4 of 4096 pixels |
| Ambient occlusion and bloom | No | Yes |

The game starts with High on a graphics card with its own memory and with Low
otherwise. The sky and the light that comes from it are the same for both.

The sea is a flat mesh. Its shader draws the waves, and it knows the depth of the water
from the mesh, so it needs no extra pass for foam and shallow water. The palms share one
mesh and one material, so the graphics card draws them together.

## Tests and quality gates

The tests form a pyramid with three layers, from fast to slow:

1. Unit and property tests in `simulation` check the rules for random seeds, such as "the
   sea surrounds every island". One test pins the exact heights and palms of an island,
   so that no change alters existing islands by accident.
2. Unit and property tests in `apps/game` cover each module except `hud`, `island` and
   the sky without a window. One rule holds for every mesh: its triangles face the side
   of their normals, because Bevy otherwise hides them or turns the light around.
3. End-to-end tests start the real game. It must save a picture with both qualities, and
   after a switch between them the picture must look like one from a fresh start.

| When | What runs | Fails when |
| --- | --- | --- |
| Each push, in the `pre-push` hook | `scripts/check.sh`: formatting, clippy, unused dependencies, layers 1 and 2 | One of them finds a problem |
| | For `simulation` only: CRAP scores | A function scores above 6, so it is complex and has few tests |
| | For `simulation` only: mutation tests of the changed lines | No test notices a small change to the code |
| Before a pull request that changes what the game shows | `cargo test -- --ignored`: layer 3 | The real game does not start or shows a wrong picture |
| | `scripts/speed.sh compare` | Frames take more than 10% longer than before the change |
| Each night on `main` | Layer 3 and `scripts/speed.sh limit` on two computers | The real game shows a wrong picture or is slower than a fixed limit |

There is no CI. Agents on two computers run the nightly checks and open a GitHub issue
when one fails. `apps/game` has no CRAP limit and no mutation tests, because most of its
functions only connect things to Bevy. Whether the game looks good is still for a person
or an agent to judge, with `--screenshot`.

## Decisions

The [ADR index](adr/README.md) lists the decision records.
