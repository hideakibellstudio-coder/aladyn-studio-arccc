import type { LayerMetadata } from "../../../infrastructure/bridge-client";

export interface HierarchicalTreeRow {
  readonly layer: LayerMetadata;
  readonly depth: number;
  readonly hasChildren: boolean;
  readonly childCount: number;
}

function getValidParentUid(
  layer: LayerMetadata,
  layersByUid: ReadonlyMap<number, LayerMetadata>,
): number | null {
  if (layer.parentUid === null || layer.parentUid === undefined) return null;
  const parent = layersByUid.get(layer.parentUid);
  return parent?.nodeType === "group" ? parent.uid : null;
}

/** Build the visible tree in compositor z-order: topmost siblings first. */
export function buildHierarchicalTree(
  layers: readonly LayerMetadata[],
): HierarchicalTreeRow[] {
  const layersByUid = new Map(layers.map((layer) => [layer.uid, layer]));
  const childrenByParent = new Map<number | null, LayerMetadata[]>();

  for (let index = layers.length - 1; index >= 0; index -= 1) {
    const layer = layers[index];
    const parentUid = getValidParentUid(layer, layersByUid);
    const siblings = childrenByParent.get(parentUid) ?? [];
    siblings.push(layer);
    childrenByParent.set(parentUid, siblings);
  }

  const rows: HierarchicalTreeRow[] = [];
  const visited = new Set<number>();

  const append = (layer: LayerMetadata, depth: number): void => {
    if (visited.has(layer.uid)) return;
    visited.add(layer.uid);

    const directChildren = childrenByParent.get(layer.uid) ?? [];
    rows.push({
      layer,
      depth,
      hasChildren: directChildren.length > 0,
      childCount: directChildren.length,
    });

    if (layer.nodeType === "group" && !layer.collapsed) {
      for (const child of directChildren) append(child, depth + 1);
    }
  };

  for (const rootLayer of childrenByParent.get(null) ?? []) {
    append(rootLayer, 0);
  }

  const hasCollapsedAncestor = (layer: LayerMetadata): boolean => {
    let parentUid = getValidParentUid(layer, layersByUid);
    const ancestors = new Set<number>();
    while (parentUid !== null && !ancestors.has(parentUid)) {
      ancestors.add(parentUid);
      const parent = layersByUid.get(parentUid);
      if (!parent) return false;
      if (parent.collapsed) return true;
      parentUid = getValidParentUid(parent, layersByUid);
    }
    return false;
  };

  // Keep malformed or cyclic legacy nodes visible, but never leak descendants
  // of a collapsed group back into the root list during recovery.
  for (let index = layers.length - 1; index >= 0; index -= 1) {
    const layer = layers[index];
    if (!hasCollapsedAncestor(layer)) append(layer, 0);
  }

  return rows;
}

/** Collect the same cascade that the Rust layer engine deletes for a UID. */
export function collectLayerSubtreeUids(
  layers: readonly LayerMetadata[],
  uid: number,
): Set<number> {
  if (!layers.some((layer) => layer.uid === uid)) return new Set();

  const result = new Set<number>([uid]);
  let changed = true;
  while (changed) {
    changed = false;
    for (const layer of layers) {
      if (
        layer.parentUid !== null &&
        layer.parentUid !== undefined &&
        result.has(layer.parentUid) &&
        !result.has(layer.uid)
      ) {
        result.add(layer.uid);
        changed = true;
      }
    }
  }

  return result;
}

export function canDeleteLayer(
  layers: readonly LayerMetadata[],
  uid: number,
): boolean {
  const subtree = collectLayerSubtreeUids(layers, uid);
  return subtree.size > 0 && layers.length > subtree.size;
}

/** UI "up" means a higher compositor index; "down" means a lower one. */
export function canMoveLayer(
  layers: readonly LayerMetadata[],
  uid: number,
  direction: "up" | "down",
): boolean {
  const layer = layers.find((candidate) => candidate.uid === uid);
  if (!layer) return false;

  const siblings = layers.filter(
    (candidate) => candidate.parentUid === layer.parentUid,
  );
  const index = siblings.findIndex((candidate) => candidate.uid === uid);
  if (index < 0) return false;

  return direction === "up" ? index < siblings.length - 1 : index > 0;
}

/** Merge is only valid with the immediately lower drawing sibling in the same group. */
export function canMergeLayerDown(
  layers: readonly LayerMetadata[],
  uid: number,
): boolean {
  const layerIndex = layers.findIndex((candidate) => candidate.uid === uid);
  if (layerIndex < 0 || layers[layerIndex].nodeType === "group") return false;

  const layer = layers[layerIndex];
  const siblings = layers.filter(
    (candidate) => candidate.parentUid === layer.parentUid,
  );
  const siblingIndex = siblings.findIndex((candidate) => candidate.uid === uid);
  if (siblingIndex <= 0) return false;

  const lowerSibling = siblings[siblingIndex - 1];
  if (lowerSibling.nodeType === "group") return false;

  const lowerIndex = layers.findIndex((candidate) => candidate.uid === lowerSibling.uid);
  return lowerIndex >= 0 && lowerIndex + 1 === layerIndex;
}
