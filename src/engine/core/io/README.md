# Engine Core Level 11: IO Engine (`src/engine/core/io`)

## Responsibility
Implements lossless serialization and atomic deserialization of the open `.lumen` document package (`LUMEN_FORMAT_VERSION = '1.1.0'`), preserving all 128×128 sparse tiles, layer metadata, blend modes, masks, `documentName`, `dpi`, `paperColor`, `paperVisible`, `paperTextureId`, `paperTextureStrength`, `colorSpace`, and `iccProfile`.

## Exports
- `IoEngine`
- `LUMEN_FORMAT_VERSION`
- `LumenDocumentPackage`
