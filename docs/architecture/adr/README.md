# Architecture decision records

A record is one file named `NNNN-kebab-title.md` with the sections Status, Date,
Context, Decision and Consequences. Write one only for a decision that is expensive
to reverse, had a real alternative and would otherwise be undone later. Accepted
records stay as they are. A new decision gets a new record, and both link to each
other.

| Record                                                   | Decision                                  | Status   |
| -------------------------------------------------------- | ----------------------------------------- | -------- |
| [0001](0001-build-a-native-game-with-rust-and-bevy.md)   | Build a native game with Rust and Bevy    | Accepted |
| [0002](0002-keep-the-rules-in-a-core-without-bevy.md)    | Keep the rules in a core without Bevy     | Accepted |
