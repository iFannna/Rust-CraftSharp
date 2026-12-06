import type * as THREE from "three";
import { PLAYER_SKINS } from "@/entity3d";

export const ANIMATION_LABELS: Record<string, string> = {
  idle: "待机",
  walk: "走路",
  run: "跑步",
  crouch: "蹲下",
  sit: "坐下",
  bow: "拉弓",
  trident: "举三叉戟",
  wave: "挥手",
  fly: "滑翔",
  swim: "游泳",
  attack: "攻击",
  death: "死亡",
  sleep: "睡觉",
  rest: "休息",
  angry: "愤怒",
  charge: "蓄力",
  row: "划船",
  open: "打开",
  hide: "缩壳",
  dance: "跳舞",
  dig: "挖掘",
  roar: "咆哮",
  sniff: "嗅探",
  jump: "跳跃"
};

export const SKIN_OPTIONS = PLAYER_SKINS.map((skin) => ({ value: skin, label: skin }));

export const BACKGROUND_OPTIONS: { value: "dark" | "checker"; label: string }[] = [
  { value: "dark", label: "深色" },
  { value: "checker", label: "棋盘格" }
];

// 默认视角与皮肤设置页一致：相机在正面偏上 35°，向模型左侧偏 40°
export const DEFAULT_THETA = (40 * Math.PI) / 180;
export const DEFAULT_PHI = (55 * Math.PI) / 180;
// 逆时针，约 6 秒一圈
export const SPIN_SPEED = (Math.PI * 2) / 6;
// 鼠标到屏幕边缘时约偏转 39°
export const FOLLOW_SPREAD = 0.8;

export interface Orbit {
  theta: number;
  phi: number;
  radius: number;
  target: THREE.Vector3;
}
