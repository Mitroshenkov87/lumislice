# Lumislice

Open-source slicer for resin (MSLA/LCD/DLP) 3D printers that print from CTB and CBDDLP files. An open alternative for preparing prints on printers that use these formats, with the files the printers accept as-is (including encrypted CTB).

## Supported formats

- CTB v4
- Encrypted CTB v5
- CBDDLP

## Workspace
- `lumislice-core` — shared types: layers, geometry, printer settings.
- `lumislice-fileformats` — readers/writers for resin printer files (CTB, …).
- `lumislice-slice` — mesh → per-layer contours → rasterized layer images.

## License
AGPL-3.0 is a **draft placeholder** pending the owner's decision — not final. See `LICENSE` and `NOTES.md`.
