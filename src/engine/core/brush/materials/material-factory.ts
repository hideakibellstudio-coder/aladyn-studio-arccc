/**
 * ARCcC Pillar 1 - Core Level 8: Brush Material Factory
 * Registry and singleton provider for physical brush mini-engines.
 */

import { EngineType, IBrushMaterialEngine } from './types';
import { StandardMaterial } from './standard-material';
import { InkerMaterial } from './inker-material';
import { PencilMaterial } from './pencil-material';
import { MarkerMaterial } from './marker-material';
import { WatercolorMaterial } from './watercolor-material';
import { OilImpastoMaterial } from './oil-material';
import { EraserMaterial } from './eraser-material';
import { SmudgeMaterial } from './smudge-material';
import { BlurMaterial } from './blur-material';

export class BrushMaterialFactory {
  private static _engines: Map<EngineType, IBrushMaterialEngine> = new Map();

  private static init(): void {
    if (this._engines.size > 0) return;
    this._engines.set('standard', new StandardMaterial());
    this._engines.set('inker', new InkerMaterial());
    this._engines.set('pencil', new PencilMaterial());
    this._engines.set('marker', new MarkerMaterial());
    this._engines.set('watercolor', new WatercolorMaterial());
    this._engines.set('oil_impasto', new OilImpastoMaterial());
    this._engines.set('eraser', new EraserMaterial());
    this._engines.set('smudge', new SmudgeMaterial());
    this._engines.set('blur', new BlurMaterial());
  }

  public static getEngine(type?: EngineType): IBrushMaterialEngine {
    this.init();
    const resolvedType = type ?? 'standard';
    const engine = this._engines.get(resolvedType);
    return engine ?? this._engines.get('standard')!;
  }

  public static listAvailableEngines(): EngineType[] {
    this.init();
    return Array.from(this._engines.keys());
  }
}
