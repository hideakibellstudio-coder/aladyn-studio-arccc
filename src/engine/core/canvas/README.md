# Sparse Tile & Canvas Engine (`src/engine/core/canvas`)

Core Level 5 jurisdiction. Implements the 128×128 pixel Sparse Tile Grid (`SparseTileGrid` and `SparseTile`) with Copy-on-Write (`ensureUnique`), zero allocation for untouched regions (Law 12), and damage rectangle tracking.
