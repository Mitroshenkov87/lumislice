# Third-party components

## CSG selection: manifold-rust

`lumislice-mesh-ops` uses **manifold-rust 0.19.6** for constructive solid geometry, Minkowski erosion, and boolean subtraction. It is a pure Rust port of Emmett Lalish's Manifold geometry kernel used in OpenSCAD. The crate is licensed under **Apache-2.0** and does not require a C++ toolchain.

Selection result: the crate builds on Windows and the hollowing and drain-hole tests pass. Its pure Rust API fits the cross-platform build.

Evidence of adoption and maintenance:

- **328,756 downloads** on crates.io, with 327,410 recent downloads, checked for version 0.19.6.
- **11 reverse dependencies**, including `solidmesh-mesh`, `jackdaw_csg`, `cutrail`, `morphit`, `threers`, and `zumen-geom3d`.
- MatterHackers sponsors the port and uses its mesh booleans in production 3D-printing workflows.
- The port implements the Manifold v3.5.4 algorithms and documents its ported test suite and validation against the C++ reference.

Sources:
- <https://crates.io/crates/manifold-rust>
- <https://crates.io/api/v1/crates/manifold-rust/reverse_dependencies>
- <https://github.com/larsbrubaker/manifold-rust>
- <https://github.com/elalish/manifold>
- <https://docs.rs/manifold-rust/0.19.6/manifold_rust/>

`manifold3d` was evaluated as the alternative. Its API and Apache-2.0 OR MIT license are suitable, but the C++/CMake toolchain is not needed for the selected implementation.

## Transitive dependencies added with manifold-rust

| Crate | Role | License |
| --- | --- | --- |
| `autocfg` 1.5.1 | Compiler-feature configuration for build scripts | Apache-2.0 OR MIT |
| `clipper2-rust` 1.3.0 | Polygon clipping and offsets used by the geometry kernel | BSL-1.0 |
| `dashu-base` 0.5.1 | Shared numeric types for exact geometry arithmetic | MIT OR Apache-2.0 |
| `dashu-int` 0.5.1 | Arbitrary-precision signed integers | MIT OR Apache-2.0 |
| `dashu-ratio` 0.5.1 | Arbitrary-precision rational arithmetic | MIT OR Apache-2.0 |
| `num-modular` 0.6.5 | Modular arithmetic | Apache-2.0 |
| `num-traits` 0.2.19 | Numeric traits used by geometry dependencies | MIT OR Apache-2.0 |
| `rustc-hash` 2.1.4 | Fast deterministic hash maps | Apache-2.0 OR MIT |
| `rustversion` 1.0.23 | Compiler-version-sensitive procedural macros | MIT OR Apache-2.0 |
| `static_assertions` 1.1.0 | Compile-time assertions | MIT OR Apache-2.0 |

These versions come from `Cargo.lock` and `cargo tree --format "{p} {l}"`. License metadata was checked against the complete workspace tree, including transitive dependencies.

An automated `cargo deny check licenses` run was attempted, but cargo-deny could not be compiled in this environment because the Rust GNU linker could not find `dlltool.exe`. The verified fallback is `cargo tree --format "{p} {l}"` plus the complete license list above; no MSYS2 or other toolchain components are required by the project.

## Support generation

`lumislice-supports` uses the same **manifold-rust** component for support-body and raft boolean unions. Support profiles are loaded from the repository's deduplicated TOML tables; no additional geometry package is required. The detection code uses triangle normals, centroid contact points, and connected components instead of a ray-casting library, so `parry3d` is not added.

## Existing workspace dependencies

The workspace also uses `byteorder`, `thiserror`, `aes`, `sha2`, `serde`, and `toml`, together with their transitive dependencies. Their package metadata lists MIT OR Apache-2.0, MIT, Apache-2.0, Unlicense OR MIT, and Unicode-3.0 license terms. The complete dependency tree is checked in every dependency update.
