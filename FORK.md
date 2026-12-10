# mark-ik/RustPython

A patch fork of [RustPython](https://github.com/RustPython/RustPython) for
embedding Python under host-set limits. Upstream base: `1ad89e3`
(2026-12-10). The patches stay a short series on top of upstream `main` and
are rebased, not merged.

| Change | Where | Upstreamable |
|---|---|---|
| `host_env` asks windows-sys for `Win32_Security_Cryptography` itself, so `rustpython-vm` builds on Windows without the default features | `crates/host_env/Cargo.toml` | yes |
| `zlib-rs` at `^0.6.8` rather than `=0.6.8`, so the fork shares a graph with crates that resolved a later 0.6 | `Cargo.toml` | maybe |
| `fuel` feature: `VirtualMachine::set_fuel` / `fuel_exhausted`, an instruction budget taken in the eval breaker; once out, every instruction re-raises | `crates/vm/src/vm/mod.rs`, `frame.rs`, `thread.rs` | maybe |
| `heap-cap` feature: `heap_cap::CountingAlloc` around the host's global allocator, `VirtualMachine::set_heap_limit` / `heap_exhausted`; over the limit raises `MemoryError` before the next instruction | `crates/vm/src/heap_cap.rs`, `vm/mod.rs`, `frame.rs` | maybe |

Both features are off by default; with them off the VM is upstream's.
