# DiamondWare digitized audio (`.DWD`)

Used for `BACKGND.DWD` (the background music) and every sound in the `.SPD` archives
(types 5 and 10). It's the native format of the DiamondWare Sound Toolkit, whose DLLs ship
with the game.

## Header

| Offset | Size | Field |
|---|---|---|
| 0 | 24 | signature: `DiamondWare Digitized` + `0A 00 1A` |
| 24 | 1 | major version (observed 1) |
| 25 | 1 | minor version (observed 0) |
| 26 | 4 | sound ID (arbitrary) |
| 30 | 1 | reserved (observed 0) |
| 31 | 1 | compression (observed 0 = uncompressed PCM) |
| 32 | 2 | sample rate in Hz |
| 34 | 1 | channels |
| 35 | 1 | bits per sample |
| 36 | 2 | peak absolute sample value |
| 38 | 4 | data length in bytes |
| 40 | 4 | sample frames |
| 44 | 4 | absolute offset of the sample data |
| 48 | … | unspecified, up to the data offset |

Samples are **signed** 8-bit (silence is 0, not 128).

Observed in all 654 files: version 1.0, uncompressed, 22,050 Hz, mono, 8-bit, data at offset
56, data length = sample frames, and data offset + data length = file size.

A parser rejects compressed files, a data range past the end of the file, and a data length that
disagrees with frames × channels × bytes per sample.
