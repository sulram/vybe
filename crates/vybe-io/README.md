# vybe-io

What comes into a program and what stays on disk: OSC, and a projector's calibration. It draws nothing and needs no GPU.

## OSC, in and out, over UDP

```rust,no_run
use vybe_io::{Message, Osc};

fn main() -> std::io::Result<()> {
    let mut osc = Osc::bind(9000)?;
    loop {
        // Never waits: it gives what has arrived, as a loop that draws wants.
        while let Some((message, from)) = osc.recv() {
            println!("{} {:?}", message.address, message.number(0));
            osc.send(from, &Message::new("/heard", [1.into()]))?;
        }
        std::thread::sleep(std::time::Duration::from_millis(16));
    }
}
```

`Osc::open` takes whatever port is free, for the side that speaks first.

## A calibration, in a file

`keystone` keeps where the four corners of a picture fall on a projector, in a small JSON file:

```rust,no_run
use std::path::Path;
use vybe_io::keystone::{Error, Keystone};

fn main() -> Result<(), Error> {
    let file = Path::new("config/keystone.json");
    // No file yet is a picture that fills the output; a broken one is an error.
    let mut keystone = Keystone::load_or_default(file)?;
    keystone.corners[0] = [0.02, 0.01]; // top left, as a part of the output
    keystone.save(file) // whole or not at all, with the last one kept as .bak
}
```

What the corners do to the picture is `warp`, in [`vybe-core`](https://crates.io/crates/vybe-core).

Part of [vybe](https://github.com/sulram/vybe), which brings it by feature too. MIT or Apache-2.0, as you choose.
