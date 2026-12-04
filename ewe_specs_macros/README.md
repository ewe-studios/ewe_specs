# ewe_specs_macros

The procedural macros for [`ewe_specs`](https://crates.io/crates/ewe_specs), a
small specification-by-example test framework for Rust.

Do not depend on this crate directly. Use `ewe_specs`, which re-exports these
macros together with the `Fixture` trait.

```rust
use ewe_specs::{specification, scenario};
```

## License

Licensed under the Apache License, Version 2.0. See
[LICENSE](https://github.com/ewe-studios/ewe_specs/blob/master/LICENSE).
