# Lumislice — build notes

## Provenance of the current code
The initial scaffold (lumislice-core, lumislice-fileformats RLE1 + CBDDLP writer,
lumislice-slice) is a **hand-written bootstrap**. It was written quickly to get a
building, test-passing skeleton in place.

**Status: to be reviewed by an LLM coding assistant.** From this point on, all analysis
and all Lumislice code are produced through an LLM coding assistant. The first
job is a review of this bootstrap. Hand-edited code is not added after this point;
the box only does plumbing (moving files, running cargo, committing).

## License
Licensed under **MIT OR Apache-2.0** (owner's decision, 2026-12-09): our own
code is MIT or Apache-2.0; third-party open-source components keep their own
licenses. See LICENSE-MIT and LICENSE-APACHE.

