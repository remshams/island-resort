# Island Resort architecture

Island Resort is one native program for macOS and Linux, written in Rust with the game
engine Bevy ([ADR 0001](adr/0001-build-a-native-game-with-rust-and-bevy.md)). The rules
of the game live in a crate that knows nothing about graphics, so that tests can run
them without a window
([ADR 0002](adr/0002-keep-the-rules-in-a-core-without-bevy.md)). The player builds a
holiday resort on one island and has one season to reach two goals.

## Domain language

- **Island**: the land and the sea around it, a square map of 128 by 128 tiles.
- **Seed**: the number an island is made from. The same seed always gives the same
  island.
- **Tile**: a square of the map, one unit wide. A building covers 3 by 3 tiles.
- **Place**: any point on the map.
- **Corner**: a point where tiles meet. The island stores one height per corner.
- **Ground**: what a tile is: water, beach or grass.
- **Building ground**: a tile that is dry and flat enough for a building.
- **Resort**: the island with its buildings, its guests and its money.
- **Building**: a bungalow, a snack bar or a beach bar. Its **kind** decides what it
  costs, what it offers and how many guests fit in. Beach bars stand on the beach.
- **Obstacle**: why a building can't stand somewhere.
- **Guest**: someone who arrives by boat, lives in one bungalow for two days and goes
  home, or earlier when the mood is gone or the bungalow is demolished.
- **Want**: how much a guest misses sleep, food or fun. Each kind of building meets one
  want. A strong want sends the guest to a building with a free place. The strongest
  want spoils the mood until it is met.
- **Mood**: decides whether a guest goes home happy or annoyed. Only happy guests count.
- **Visit**: a stay in a building. The guest pays at the end of it.
- **Boat**: brings a guest for each free bed and takes home those who wait at
  the **dock**, the end of the pier. The pier starts on land at the **landing**.
- **Upkeep**: what a building costs at the end of each day.
- **Step**: a twentieth of a second, in which the simulation moves on. 800 steps are a
  **day**.
- **Season**: the 12 days of a game. It ends with an **outcome**: the player reached both
  goals, ran out of money, or ran out of time.
- **Tool**: what a click on the island does: build one kind of building or demolish.
- **Preview**: what a click would do right now, and whether it is possible.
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
    player(["Player<br>Builds and runs a resort"]):::person
    game["Island Resort<br>Simulates and shows the resort"]:::system
    gpu["Graphics card<br>Metal or Vulkan"]:::external
    file[("Screenshot<br>PNG file")]:::store
    output["stdout<br>Frame rates and reports"]:::external
    failed["stderr<br>exit 1 or 2"]:::error
    player -->|uses keyboard, mouse and trackpad| game
    game -->|sends meshes and shaders| gpu
    game -->|writes with --screenshot or --script| file
    game -->|prints with --benchmark or --script| output
    game --x|names the mistake| failed
```

The program uses no network and saves nothing else.

## Modules and dependencies

```mermaid
---
title: Modules of the game
---
flowchart TD
    options["options<br>apps/game/src/options.rs<br>Reads the command line"]:::module
    capture["capture<br>apps/game/src/capture.rs<br>Screenshots and frame rate measurements"]:::module
    script["script<br>apps/game/src/script.rs<br>Plays a list of commands"]:::module
    hud["hud<br>apps/game/src/hud.rs<br>Goals, tools, speed and advice"]:::module
    menu["menu<br>apps/game/src/menu.rs<br>Start, pause and end of a season"]:::module
    graphics["graphics<br>apps/game/src/graphics.rs<br>Applies Low or High quality"]:::module
    scenery["scenery<br>apps/game/src/scenery/mod.rs<br>Shows island, buildings, guests and boat"]:::module
    construction["construction<br>apps/game/src/construction.rs<br>Turns clicks into buildings"]:::module
    camera["camera<br>apps/game/src/camera.rs<br>Turns input into a view of the island"]:::module
    widgets["widgets<br>apps/game/src/widgets.rs<br>Look of buttons, panels and text"]:::module
    resort["resort<br>apps/game/src/resort.rs<br>Holds the resort, lets time pass"]:::module
    simulation["simulation<br>crates/simulation<br>All rules of the game"]:::module
    options --> capture & graphics & script
    capture --> graphics & script
    script --> resort
    hud --> construction & graphics & resort & widgets & simulation
    menu --> construction & resort & widgets & simulation
    graphics --> camera & scenery
    scenery --> construction & resort & widgets & simulation
    construction --> camera & resort & widgets & simulation
    camera --> resort & simulation
    widgets --> simulation
    resort --> simulation
```

`main` opens the window and joins all of them.

```mermaid
---
title: Modules of the simulation
---
flowchart TD
    player["player<br>crates/simulation/src/player.rs<br>Plays the game without a person"]:::module
    resort["resort<br>crates/simulation/src/resort.rs<br>Buildings, guests, money and season"]:::module
    guest["guest<br>crates/simulation/src/guest.rs<br>Wants, mood and activity"]:::module
    ways["ways<br>crates/simulation/src/ways.rs<br>Where guests can walk"]:::module
    boat["boat<br>crates/simulation/src/boat.rs<br>Timetable of the boat"]:::module
    building["building<br>crates/simulation/src/building.rs<br>Prices and offers of each kind"]:::module
    island["island<br>crates/simulation/src/island.rs<br>Heights, ground and palms"]:::module
    noise["noise<br>crates/simulation/src/noise.rs<br>Random numbers from a seed"]:::module
    player --> resort & building & island
    resort --> guest & ways & boat & building & island
    guest --> building & island & noise
    ways --> building & island
    boat --> noise
    building --> island
    island --> noise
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
    participant resort
    participant simulation
    participant graphics
    participant scenery
    participant camera
    Player->>main: starts the game
    main->>resort: seed
    resort->>simulation: Resort::new(seed)
    simulation-->>resort: island, money, no guests
    graphics->>graphics: picks Low or High for the graphics card
    scenery->>resort: reads heights and palms, builds the meshes once
    camera->>camera: adds the island camera
    graphics->>camera: adds effects, draws into the picture
    graphics-->>Player: shows the picture in the window
```

```mermaid
---
title: A click builds a bungalow
---
sequenceDiagram
    actor Player
    participant construction
    participant camera
    participant resort
    participant simulation
    participant scenery
    Player->>construction: chooses a tool, moves the mouse
    construction->>camera: line of sight below the mouse
    camera-->>construction: ray
    construction->>simulation: height along the ray, check(kind, tile)
    simulation-->>construction: possible, or an obstacle
    construction-->>scenery: preview
    scenery-->>Player: building in green or red
    Player->>construction: clicks
    construction->>resort: build(kind, tile)
    resort->>simulation: build(kind, tile)
    scenery->>resort: reads the buildings in the same frame
    scenery-->>Player: the building stands
```

```mermaid
---
title: Time passes in one frame
---
sequenceDiagram
    participant resort
    participant simulation
    participant scenery
    participant hud
    participant menu
    actor Player
    resort->>resort: turns the frame time and the speed into steps
    loop each step
        resort->>simulation: step()
        simulation->>simulation: boat, guests, money, outcome
    end
    scenery->>resort: reads guests and boat
    scenery-->>Player: everyone glides to the new place
    hud->>resort: reads money, guests and day
    hud-->>Player: numbers and advice
    opt the season is over
        resort->>menu: Screen::Ended
        menu-->>Player: won or lost, "Play again"
    end
```

The game reads the simulation and never the other way around. A part of the scenery finds
its building or guest by id, appears when a new id is there and goes away with it.
Because the scenery glides toward the last step, the pictures are smooth at any frame
rate and any speed.

A press of the left button that moves the mouse by more than 6 pixels is a drag and only
moves the camera.

## Guests and balance

A guest who has nothing to do takes a walk nearby. A strong want sends them to their
bungalow or to the nearest bar with a free place, which stays reserved for them. They
walk straight if nothing is in the way. Otherwise a breadth-first search over the tiles
finds a way around the sea and the buildings, and only its corners stay. A building that
would cut off another building, a guest or the way inland can't be built, so every way
exists. Nobody walks into a gap that buildings close on all sides.

The prices and goals are constants in `building` and `resort`. Simulated players in
`player` test them on six islands: a slow and careful player wins, and players who spend
everything, stay small, never stop building, build only bungalows or do nothing lose.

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
mesh and one material, so the graphics card draws them together. The same is true for the
buildings of one kind, the guests, the coins and the signs above guests, whose colors are
in the mesh.

## Tests and quality gates

`scripts/check.sh` runs formatting, clippy, unused dependencies and the tests, and the
`pre-push` hook runs it before each push. There is no CI yet.

- Property tests in `simulation` check rules for random seeds and random actions, such as
  "money and guests never change without a reason".
- Unit and property tests in `apps/game` cover each module except the sky without a
  window. One rule holds for every mesh: its triangles face the side
  of their normals, because Bevy otherwise hides them or turns the light around.
- `cargo test -- --ignored` starts the real game with both qualities and checks that it
  saves a picture and quits. With `--script` it also builds a bungalow with a click.

Nothing checks the look or the frame rate. `--screenshot`, `--script` and `--benchmark`
help a person or an agent to do it. `--benchmark` measures a full resort with 60 buildings
and about 100 guests, and `--full-resort` shows it.

## Decisions

The [ADR index](adr/README.md) lists the decision records.
