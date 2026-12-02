// 实体注册表：全部实体的模型、贴图、变体与分组，数据在 entities.json
import data from "./entities.json";

export interface DecorSlot {
  id: string;
  label: string;
  options: { id: string; label: string }[];
}

export interface DecorDef {
  id: string;
  label: string;
  layers?: { layer: string; texture?: string; translucent?: boolean }[];
  duplicate?: boolean;
  texture?: string;
  translucent?: boolean;
}

export interface EntityVariant {
  id: string;
  label: string;
  model?: string;
  block?: string;
  item?: string;
  painting?: string;
  sprite?: string;
  spriteSize?: number;
  text?: string;
  overlayItem?: string;
  lightning?: boolean;
  display?: "ground" | "fixed" | "none";
  babyModel?: string;
  texture: string;
  babyTexture?: string;
  scale?: number;
  offsetY?: number;
  extraLayers?: string[];
  babyExtraLayers?: string[];
  extras?: { layer?: string; texture?: string; duplicate?: boolean; emissive?: boolean; emissiveAll?: boolean; translucent?: boolean }[];
  decor?: DecorDef[];
  decorSlots?: DecorSlot[];
  keep?: boolean;
}

export interface EntityDef {
  id: string;
  label: string;
  group: string;
  variants: EntityVariant[];
}

export const GROUPS: { id: string; label: string }[] = data.groups;
export const ENTITIES = data.entities as EntityDef[];

export type EntityId = string;

export const PLAYER_SKINS = ["steve", "alex", "ari", "efe", "kai", "makena", "noor", "sunny", "zuri"];

export function findEntity(id: EntityId): EntityDef {
  const entry = ENTITIES.find((item) => item.id === id);
  if (!entry) throw new Error(`unknown entity ${id}`);
  return entry;
}

export function findVariant(entity: EntityDef, id?: string): EntityVariant {
  return (id && entity.variants.find((variant) => variant.id === id)) || entity.variants[0];
}
