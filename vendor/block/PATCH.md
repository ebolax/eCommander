# block 0.1.6 compatibility patch

Source: the crates.io `block` 0.1.6 archive, from
https://github.com/SSheldon/rust-block (MIT, Steven Sheldon).

The private `Class` type is an inhabited `#[repr(C)]` opaque struct instead of an
empty enum. `_NSConcreteStackBlock` is only addressed, never read as a Rust value.
This preserves the pointer passed to the Blocks runtime without an uninhabited
extern static (`uninhabited_static`, Rust issue #74840). No warning is suppressed.
Implicit `extern` ABIs are explicitly written as `extern "C"` (their existing
default) to avoid `missing_abi` warnings now that this is a local dependency.
The production code is otherwise unchanged apart from formatting.

The published archive references an Objective-C test helper that it does not ship.
That dev dependency and its helper-dependent tests are replaced with self-contained
tests of native Blocks runtime copying, invocation, reference counting and disposal.
The original README and MIT notice are retained.

Run `scripts/release.sh cargo test -p block --lib --offline` from the repository root.
The root Cargo patch covers both wgpu-hal and metal. Remove this directory, the
patch and workspace exclusion when the Iced graphics stack no longer needs block.
