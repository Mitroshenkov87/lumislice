# Lumislice

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/branding/lumislice-lockup-dark.png">
    <source media="(prefers-color-scheme: light)" srcset="assets/branding/lumislice-lockup-light.png">
    <img src="assets/branding/lumislice-lockup-light.png" alt="Lumislice" width="480">
  </picture>
</p>

Open-source slicer for resin (MSLA/LCD/DLP) 3D printers that print from CTB and CBDDLP files. An open alternative for preparing prints on printers that use these formats, with the files the printers accept as-is (including encrypted CTB).

Works with resin printers built on ChituSystems (Chitu) mainboards, which read CTB/CBDDLP files natively. This covers many models from Elegoo, Anycubic, Phrozen, Creality, EPAX and others.

## Supported formats

- CTB v4
- Encrypted CTB v5
- CBDDLP

## Supported printers

Pick your printer from the built-in list and print. The built-in database lists 198 models from 25 vendors; run `lumislice --list-printers` to see them all with their ids.

- **Anycubic** (29): Photon, Photon D2, Photon M3, Photon M3 Max, Photon M3 Plus, Photon M3 Premium, Photon Mono, Photon Mono 2, Photon Mono 4, Photon Mono 4 Ultra, Photon Mono 4K, Photon Mono M5, Photon Mono M5s, Photon Mono M5s Pro, Photon Mono M7, Photon Mono M7 Max, Photon Mono M7 Pro, Photon Mono SE, Photon Mono X, Photon Mono X 6K, Photon Mono X2, Photon Mono X6Ks, Photon P1, Photon P1 Max, Photon S, Photon SQ, Photon Ultra, Photon X, Photon Zero
- **Elegoo** (26): Jupiter, Jupiter 2, Jupiter Se, Mars, Mars 2, Mars 2 Pro, Mars 3, Mars 3 Pro, Mars 4, Mars 4 Dlp, Mars 4 Max, Mars 4 Ultra, Mars 5, Mars 5 Ultra, Mars C, Mars Pro, Saturn, Saturn 2, Saturn 3, Saturn 3 Ultra, Saturn 4, Saturn 4 Ultra, Saturn 4 Ultra 16K, Saturn 5 Ultra, Saturn 8K, Saturn S
- **EPAX** (26): DX1 PRO, DX10 PRO 5K, DX10 PRO 8K/8KW, E10 14K, E10 14KW, E10 16K, E10 4K, E10 5K, E10 8K, E6, X1, X1-4K, X1-4KS, X1-9K, X10 14KW, X10 16K, X10 2K Color, X10 4K, X10 5K, X10 8K/8kW, X133 4K, X133 6K, X133 7K, X156 4K Color, X160 8K, X1K
- **Phrozen** (22): Shuffle, Shuffle 4K, Shuffle Lite, Shuffle XL, Shuffle XL Lite, Sonic, Sonic 4K, Sonic Mega 8K, Sonic Mega 8K S, Sonic Mega 8K V2, Sonic Mighty 12K, Sonic Mighty 4K, Sonic Mighty 8K, Sonic Mighty Revo, Sonic Mighty Revo 16K, Sonic Mighty Revo 16K Max, Sonic Mini, Sonic Mini 4K, Sonic Mini 8K, Sonic Mini 8K S, Sonic XL 4K, Transform
- **Creality** (17): HALOT-LITE, HALOT-MAGE, HALOT-MAGE PRO, HALOT-MAGE S, HALOT-ONE, HALOT-ONE PLUS, HALOT-ONE PRO, HALOT-PLAY, HALOT-R6, HALOT-RAY, HALOT-SKY 2025, HALOT-X1, HALOT-X1 Max, HALOT-X1 Neo, LD-002H, LD-002R, LD-006
- **Carima** (13): DM400, IMC-110, IMC-57, IMC-76, IMC-96, IMD-110, IMD-124, IMD-57, IMD-76, IMD-96, IML, LM1, X1
- **Nova3D** (8): Bene6, Whale2, Whale2 Pro, Whale3 Pro, Whale3 SE, Whale3 Super-14k, Whale3 Ultra-14k, Whale4
- **PIOCREAT** (7): C01, C02, HALOT-SKY 2025, HALOT-X1, HALOT-X1 Max, PioNext Mini, PioNext Ultra
- **HIFUN** (5): HF-L1-9K, HF-L3-14K, HF-L3-14K PRO, HF-L5-7K, HF-L6-8K
- **Peopoly** (5): Phenom, Phenom L, Phenom Noir, Phenom Prime, Phenom XXL
- **QIDI** (5): 6.08 mono, i-box mono, S-box, Shadow5.5s, Shadow6.0 Pro
- **PioNext** (4): C01, D158, D160, DJ89 PLUS
- **Uniformation** (4): GK3, GK3 Pro, GK3 Ultra, GKtwo
- **WanHao** (4): CGR MINI MONO, CGR MONO, D7, D8
- **EMAKE3D** (3): Galaxy 1, Megalabs 1, Stellar 1
- **Flashforge** (3): Explorer Max, Foto 6.0, Foto 8.9
- **Longer 3D** (3): Orange10, Orange30, Orange4K
- **Voxelab** (3): Ceres 8.9, Polaris 5.5, Proxima 6
- **ApexMaker** (2): X1, X1 mini
- **EvoDent** (2): E128, E230
- **Newbie Box** (2): Kylin Two, Phoenix One
- **SparkMaker** (2): FHD, Original
- **JAMG HE** (1): Sonic Mighty Revo 16k
- **LYNcase** (1): LYN cast LY-01
- **Zortrax** (1): Inkspire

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

## Hollowing and drain holes

Hollow the model with a 2 mm wall and automatically add a 5 mm vertical drain hole at the lowest point of each enclosed cavity before slicing:

```sh
cargo run --release -p lumislice-cli -- assets/cube.stl hollow-cube.ctb --hollow --wall-thickness 2 --drain-hole-diameter 5 --resolution-x 64 --resolution-y 64 --display-mm-x 12.8 --display-mm-y 12.8 --machine-z 20
```

`--infill-density` accepts a percentage for the planned lattice-infill stage. The current mesh pipeline performs hollowing and drain-hole subtraction before layer generation.

Add medium supports using the embedded support profiles:

```sh
cargo run --release -p lumislice-cli -- model.stl supported.ctb --supports medium
```

`light` and `heavy` select the corresponding profile dimensions.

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

## Desktop GUI

Run the desktop application with an STL, OBJ, or 3MF model selected at startup:

```sh
cargo run -p lumislice-gui -- --open assets/cube.stl
```

For automated screenshot runs, `LUMISLICE_OPEN=/path/to/model.stl` provides the same autoload behavior. The command-line option takes precedence over the environment variable.

## License
Lumislice is licensed under either of **MIT** ([LICENSE-MIT](LICENSE-MIT)) or **Apache License 2.0** ([LICENSE-APACHE](LICENSE-APACHE)) at your option. Third-party open-source components keep their own licenses.

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in the work by you, as defined in the Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.
