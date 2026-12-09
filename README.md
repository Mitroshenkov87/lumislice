# Lumislice

<p align="center">
  <img src="assets/branding/lumislice-lockup.png" alt="Lumislice" width="480">
</p>

Open-source slicer for resin (MSLA/LCD/DLP) 3D printers that print from CTB and CBDDLP files. An open alternative for preparing prints on printers that use these formats, with the files the printers accept as-is (including encrypted CTB).

Works with resin printers built on ChituSystems (Chitu) mainboards, which read CTB/CBDDLP files natively. This covers many models from Elegoo, Anycubic, Phrozen, Creality, EPAX and others.

## Supported formats

- CTB v4
- Encrypted CTB v5
- CBDDLP

## Workspace
- `lumislice-cli` — the `lumislice` end-to-end command-line slicer.
- `lumislice-core` — shared types, embedded printer database, layers, and geometry.
- `lumislice-fileformats` — readers/writers for resin printer files (CTB, …).
- `lumislice-slice` — STL loading, mesh → contours → rasterized layer images.

The CTB v4 structures, compatibility caveats, and RLE vectors are
documented in [`docs/ctb-v4-format.md`](docs/ctb-v4-format.md). The encrypted
container, settings cipher, signature, and layer encryption are documented in
[`docs/ctb-encrypted-format.md`](docs/ctb-encrypted-format.md).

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
is 30 s, and the first 5 layers are bottom layers. The demo resolution and display dimensions keep this example fast.
Run `cargo run -p lumislice-cli -- --help` for every option, including `--format cbddlp`.

## Printer database

The embedded database contains 198 printer models from 25 vendors. Each entry stores display resolution and size, build height, mirror mode, output format, source information, and available print defaults. Manufacturer pages and the CHITUBOX 1.4.1 machine presets provide the source data.

List every printer, or filter by vendor:

```sh
cargo run -p lumislice-cli -- --list-printers
cargo run -p lumislice-cli -- --list-printers Elegoo
```

Select a printer by id or by its vendor and model. Names are case-insensitive and spaces, dashes, and underscores are interchangeable:

```sh
cargo run --release -p lumislice-cli -- assets/cube.stl cube.ctb --printer "Elegoo Mars 5 Ultra"
```

The printer entry supplies machine geometry, output format, and available exposure, motion, and resin defaults. Explicit options such as `--resolution-x`, `--exposure`, and `--format` override the selected entry. The database also records native formats beyond Lumislice's current writers; choose `--format ctb`, `--format ctb-encrypted`, or `--format cbddlp` for those machines.

Read the machine profile from an existing CTB, encrypted CTB, or CBDDLP file:

```sh
cargo run --release -p lumislice-cli -- assets/cube.stl cube.ctb --printer-file existing.ctb
```

## Encrypted CTB

Use `--format ctb-encrypted` to write a self-contained encrypted CTB v5 file that
UVtools (and CHITUBOX) can open without a user-supplied key file:

```sh
cargo run --release -p lumislice-cli -- assets/cube.stl encrypted.ctb --format ctb-encrypted --resolution-x 1620 --resolution-y 2560 --display-mm-x 82.62 --display-mm-y 130.56 --machine-z 160 --bottom-exposure 35
```

The public UVtools-compatible derivation is the default. `--encryption-material`
is an optional override for advanced callers, not a requirement. Anti-alias level,
resin density, and resin price are configurable with `--anti-alias-level`,
`--resin-density`, and `--resin-cost-per-kg`.

## License
Lumislice is licensed under either of **MIT** ([LICENSE-MIT](LICENSE-MIT)) or **Apache License 2.0** ([LICENSE-APACHE](LICENSE-APACHE)) at your option. Third-party open-source components keep their own licenses.

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in the work by you, as defined in the Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.
