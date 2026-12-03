// 实体声音播放：按实体/变体/幼年取原版事件，随机取一条声音并播放
import { assetUrl } from "@/lib/assets";
import data from "./sounds.json";

export interface SoundEntry {
  name: string;
  volume: number;
  pitch: number;
  weight: number;
}

export interface SoundEvent {
  key: string;
  label: string;
  sounds: SoundEntry[];
}

interface SoundSet {
  label?: string;
  events?: SoundEvent[];
  baby?: SoundEvent[];
}

interface EntitySounds extends SoundSet {
  variants?: Record<string, SoundEvent[]>;
  soundVariants?: Record<string, SoundSet>;
}

const catalog = (data as { entities: Record<string, EntitySounds> }).entities;

export interface SoundVariantOption {
  id: string;
  label: string;
}

export function entitySoundVariantOptions(entity: string): SoundVariantOption[] {
  const sets = catalog[entity]?.soundVariants;
  if (!sets) return [];
  return Object.entries(sets).map(([id, set]) => ({ id, label: set.label ?? id }));
}

function pickEvents(set: SoundSet | undefined, baby: boolean): SoundEvent[] {
  if (!set) return [];
  return (baby && set.baby ? set.baby : set.events) ?? [];
}

export function entitySoundEvents(
  entity: string,
  variant: string,
  baby: boolean,
  soundVariant = ""
): SoundEvent[] {
  const entry = catalog[entity];
  if (!entry) return [];
  if (entry.soundVariants) {
    const ids = Object.keys(entry.soundVariants);
    return pickEvents(entry.soundVariants[soundVariant] ?? entry.soundVariants[ids[0]], baby);
  }
  if (entry.variants) {
    return entry.variants[variant] ?? entry.variants[Object.keys(entry.variants)[0]] ?? [];
  }
  return pickEvents(entry, baby);
}

// 与原版生物一致：音高在 0.8 到 1.2 之间按三角分布随机，随实体载入固定
export function randomVoicePitch(): number {
  return 1 + (Math.random() - Math.random()) * 0.2;
}

const playing = new Set<HTMLAudioElement>();

function pick(entries: SoundEntry[]): SoundEntry | undefined {
  let total = 0;
  for (const entry of entries) total += entry.weight;
  let roll = Math.random() * total;
  for (const entry of entries) {
    roll -= entry.weight;
    if (roll <= 0) return entry;
  }
  return entries[entries.length - 1];
}

export function playEntitySound(event: SoundEvent | undefined, voicePitch = 1) {
  const entry = pick(event?.sounds ?? []);
  if (!entry) return;
  const audio = new Audio(assetUrl(`minecraft/sounds/${entry.name}.ogg`));
  audio.preload = "auto";
  audio.volume = Math.max(0, Math.min(1, entry.volume));
  audio.playbackRate = Math.max(0.25, Math.min(4, entry.pitch * voicePitch));
  playing.add(audio);
  audio.addEventListener("ended", () => playing.delete(audio));
  void audio.play().catch(() => playing.delete(audio));
}

export function stopEntitySounds() {
  for (const audio of playing) {
    audio.pause();
    audio.currentTime = 0;
  }
  playing.clear();
}
