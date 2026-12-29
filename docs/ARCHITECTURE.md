# How vybe is built

A workspace of crates cut by dependency: each heavier or stranger dependency (a window, egui, GStreamer, a file format) is in a crate of its own, so a program compiles only what it uses.

| Crate | What | Stands on |
|---|---|---|
| `vybe-core` | device, passes, targets, corner warp, the traits of a video clip | wgpu, bytemuck |
| `vybe-window` | a window and its surface, a loop, the screens | `vybe-core`, winit |
| `vybe-sketch` | the chains, the `.vy` patches, their window and headless render | `vybe-window` |
| `vybe-egui` | egui on the core, with a look, controls and windows | `vybe-core`, `vybe-window`, egui |
| `vybe-video` | video with sound | `vybe-core`, and GStreamer as it runs |
| `vybe-io` | OSC, and a projector's calibration on disk | rosc |
| `vybe-cli` | the `vybe` command: a program in a window or a browser, and a patch | `vybe-sketch`, `vybe-video` |
| `vybe` | one name for the set, by feature; it holds no code | the libraries above |

A library depends on `vybe-core`; a program may use `vybe`. The core opens no window, owns no loop and knows no file format.

## Terms

| Term | Meaning |
|---|---|
| **Signal** | what flows along a chain: a texture on the GPU |
| **Chain** | a sketch in Rust: links that describe a picture and end in `.show()` |
| **Patch** | the same description as text, a `.vy` file: one node a line |
| **Recipe** | what both become: a list of nodes, drawn each frame |
| **`.render()`** | where geometry or particles become a texture, ready for feedback |
| **Scene space** | centre `(0, 0)`, y up, the shorter side of the picture is 1, units square on any aspect |
| **Tune** | a named value with a range, which a panel or a key can turn |

## Inside vybe-sketch

`sugar` holds the chains and `patch` the `.vy` language (parse, check, play). Both build a `recipe`, which `gpu` draws: every node renders into its own texture, and one last pass lands the picture on a window or on a headless frame. `stage` holds the clock, `shell` the window, `tweak` the optional panel.

Whatever comes from outside enters through a trait: `Binding` for live values, `Overlay` for a panel, `Decoder` and `Clip` for video. The library behind it stays in its own crate.

A node keeps its state by its key, so a picture can be described again each frame, or its patch saved while it plays, and trails and particles go on.

Rendering without a window uses a fixed clock and scripted inputs: the same command gives the same pixels on the same machine. The tests compare a chain with its patch that way.
