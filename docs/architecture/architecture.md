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
- **Sharpness**: how many of the window's rows High draws, 100% for all of them.
- **Sky light**: the light that reaches the island from the whole sky, not straight from
  the sun. It brightens the shadows.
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
    capture["capture<br>apps/game/src/capture.rs<br>Screenshots and frame rate measurements"]:::module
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
| Picture | At most 1080 rows, enlarged to the window | Same size as the window, smaller on a slow computer |
| Smooth edges | FXAA | TAA, which uses earlier frames |
| Shadow maps | 3 of 2048 pixels | 4 of 4096 pixels |
| Bloom | No | Yes |

The game starts with High on a graphics card with its own memory and with Low
otherwise. The sky and the sky light are the same for both.

The sun stands still, so the graphics card filters the sky light only once. `sky` reads
the result back until it is no longer black, because the shaders need a different time
to get ready on every computer, and then stops the filtering. Bevy keeps drawing the
small image of the sky that the light comes from, which costs next to nothing. A new
`AtmosphereEnvironmentMapLight` on the camera starts it all again, with black shadows for
a few frames. That suits a sun that moves now and then. For one that moves all the time,
don't stop the filtering.

High measures the time between frames and draws fewer rows until the game reaches 60
frames per second, or the rate of a slower screen. It never draws fewer rows than Low.
After 10 seconds with enough speed it tries more rows again. When that is too slow, it
goes back and doubles the wait, up to 5 minutes. The wait is 10 seconds again after an
attempt that worked, or when the game gets slower for another reason. It starts again
with every pixel when the window size or the quality changes. A window without the focus
doesn't count, because Bevy slows it down on purpose. `--benchmark` and `--screenshot`
always draw every pixel.
Known limits:

- It cannot tell why a frame is late. If the processor is too slow, it draws fewer rows
  without a gain.
- With every attempt, a computer at its limit misses some frames for about a second.
- It tries more rows in steps of a quarter, so it can stay up to one step below the best
  sharpness.
- Some screens can only show a late frame at the next refresh, so a frame that is a
  little late counts as twice as long. High then draws too few rows for some seconds.
- While the player drags the edge of the window, a slow computer draws every pixel.

Neither quality shades corners (`ScreenSpaceAmbientOcclusion`). It took about a quarter
of the time of High, and nobody could see it on an island without buildings. Try it
again on High when there are buildings with corners and walls.

The sea is a flat mesh. Its shader draws the waves, and it knows the depth of the water
from the mesh, so it needs no extra pass for foam and shallow water. The palms share one
mesh and one material, so the graphics card draws them together.

## Tests and quality gates

`scripts/check.sh` runs formatting, clippy, unused dependencies and the tests, and the
`pre-push` hook runs it before each push. There is no CI yet.

- Property tests in `simulation` check rules for random seeds, such as "the sea
  surrounds every island".
- Unit and property tests in `apps/game` cover each module except `hud` and `island`
  without a window. One rule holds for every mesh: its triangles face the side
  of their normals, because Bevy otherwise hides them or turns the light around.
- `cargo test -- --ignored` starts the real game with both qualities and checks that it
  saves a picture and quits.

Nothing checks the look or the frame rate. `--screenshot` and `--benchmark` help a
person or an agent to do it.

## Decisions

The [ADR index](adr/README.md) lists the decision records.
