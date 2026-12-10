# Command-line slicer

The `lumislice-cli` package builds the `lumislice` command (installed as `lumislice-cli` by the Windows installer, the .deb and the portable archives). The examples below use `cargo run` from a source checkout.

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

## Desktop GUI from the command line

Run the desktop application with an STL, OBJ, or 3MF model selected at startup:

```sh
cargo run -p lumislice-gui -- --open assets/cube.stl
```

For automated screenshot runs, `LUMISLICE_OPEN=/path/to/model.stl` provides the same autoload behavior. The command-line option takes precedence over the environment variable.
