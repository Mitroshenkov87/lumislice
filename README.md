# Lumislice

Open-source slicer for resin (MSLA/LCD/DLP) 3D printers that print from CTB and CBDDLP files. An open alternative for preparing prints on printers that use these formats, with the files the printers accept as-is (including encrypted CTB).

## Supported formats

- CTB v4
- Encrypted CTB v5
- CBDDLP

## Workspace
- `lumislice-cli` — the `lumislice` end-to-end command-line slicer.
- `lumislice-core` — shared types: layers, geometry, printer settings.
- `lumislice-fileformats` — readers/writers for resin printer files (CTB, …).
- `lumislice-slice` — STL loading, mesh → contours → rasterized layer images.

The CTB v4 structures, compatibility caveats, and RLE vectors are
documented in [`docs/ctb-v4-format.md`](docs/ctb-v4-format.md).

## Run the sample cube

From the workspace root, slice the original 10 mm cube in `assets/cube.stl` to
unencrypted CTB v4 using small demo-printer settings:

```sh
cargo run --release -p lumislice-cli -- assets/cube.stl cube.ctb --resolution-x 64 --resolution-y 64 --display-mm-x 12.8 --display-mm-y 12.8 --machine-z 20
```

Expected output summary:

```text
Layers: 200
Output size: 68605 bytes
Output: cube.ctb
```

The default layer height is 0.05 mm, normal exposure is 2.5 s, bottom exposure
is 30 s, and the first 5 layers are bottom layers. The demo resolution and
display dimensions keep this example fast; replace them with your printer's
values. Run `cargo run -p lumislice-cli -- --help` for every option, including
`--format cbddlp`.

## License
Lumislice is licensed under either of **MIT** ([LICENSE-MIT](LICENSE-MIT)) or **Apache License 2.0** ([LICENSE-APACHE](LICENSE-APACHE)) at your option. Third-party open-source components keep their own licenses.

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in the work by you, as defined in the Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.
