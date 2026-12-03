// 从 26.3 客户端 sounds.json 生成实体声音目录：实体/变体/幼年映射到原版声音事件
// 声音文件路径以 sounds.json 的 name 为准，对应 assets/minecraft/sounds/<name>.ogg
// 用法：node scripts/build-entity-sounds.mjs
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "../../..");
const soundsPath = path.join(root, "reference/minecraft-26.3/sounds.json");
const catalogPath = path.join(root, "apps/desktop/src/entity3d/entities.json");
const soundDir = path.join(root, "assets/minecraft/sounds");
const outPath = path.join(root, "apps/desktop/src/entity3d/sounds.json");

const sounds = JSON.parse(fs.readFileSync(soundsPath, "utf8"));
const catalog = JSON.parse(fs.readFileSync(catalogPath, "utf8"));
const entityLabels = new Map(catalog.entities.map((entity) => [entity.id, entity.label]));

const stripNs = (name) => name.replace(/^minecraft:/, "").replace(/\.ogg$/, "");

// 实体 id 与原版声音分组不一致时的映射
const GROUP = {
  player: "player",
  villager: "villager",
  wandering_trader: "wandering_trader",
  vindicator: "vindicator",
  pillager: "pillager",
  evoker: "evoker",
  illusioner: "illusioner",
  witch: "witch",
  zombie: "zombie",
  husk: "husk",
  drowned: "drowned",
  zombie_villager: "zombie_villager",
  skeleton: "skeleton",
  stray: "stray",
  bogged: "bogged",
  parched: "parched",
  wither_skeleton: "wither_skeleton",
  zombified_piglin: "zombified_piglin",
  piglin: "piglin",
  piglin_brute: "piglin_brute",
  iron_golem: "iron_golem",
  snow_golem: "snow_golem",
  copper_golem: "copper_golem",
  allay: "allay",
  armadillo: "armadillo",
  axolotl: "axolotl",
  bat: "bat",
  bee: "bee",
  camel: "camel",
  camel_husk: "camel_husk",
  cat: "cat",
  chicken: "chicken",
  cod: "cod",
  cow: "cow",
  mooshroom: "mooshroom",
  dolphin: "dolphin",
  donkey: "donkey",
  mule: "mule",
  horse: "horse",
  skeleton_horse: "skeleton_horse",
  zombie_horse: "zombie_horse",
  llama: "llama",
  trader_llama: "llama",
  fox: "fox",
  frog: "frog",
  glow_squid: "glow_squid",
  squid: "squid",
  goat: "goat",
  happy_ghast: "happy_ghast",
  nautilus: "nautilus",
  zombie_nautilus: "zombie_nautilus",
  ocelot: "ocelot",
  panda: "panda",
  parrot: "parrot",
  pig: "pig",
  polar_bear: "polar_bear",
  pufferfish: "puffer_fish",
  rabbit: "rabbit",
  salmon: "salmon",
  sheep: "sheep",
  sniffer: "sniffer",
  strider: "strider",
  tadpole: "tadpole",
  tropical_fish: "tropical_fish",
  turtle: "turtle",
  wolf: "wolf",
  enderman: "enderman",
  spider: "spider",
  cave_spider: "spider",
  blaze: "blaze",
  breeze: "breeze",
  creaking: "creaking",
  creeper: "creeper",
  elder_guardian: "elder_guardian",
  guardian: "guardian",
  endermite: "endermite",
  ghast: "ghast",
  hoglin: "hoglin",
  zoglin: "zoglin",
  magma_cube: "magma_cube",
  slime: "slime",
  phantom: "phantom",
  ravager: "ravager",
  shulker: "shulker",
  silverfish: "silverfish",
  vex: "vex",
  warden: "warden",
  ender_dragon: "ender_dragon",
  wither: "wither",
  arrow: "arrow",
  shulker_bullet: "shulker_bullet",
  wind_charge: "wind_charge",
  evoker_fangs: "evoker_fangs",
  minecart: "minecart",
  boat: "boat",
  chest_boat: "boat",
  cushion: "cushion",
  item: "item",
  tnt: "tnt",
  experience_orb: "experience_orb",
  painting: "painting",
  firework_rocket: "firework_rocket",
  fishing_bobber: "fishing_bobber",
  lightning_bolt: "lightning_bolt",
  dragon_fireball: "dragon_fireball"
};

// 没有独立声音分组、借用其他事件或方块/物品声音的实体
const SPECIAL = {
  trident: { item: "trident" },
  llama_spit: { keys: ["entity.llama.spit"] },
  end_crystal: { keys: ["entity.generic.explode", "block.glass.break", "block.glass.place"] },
  fireball: { keys: ["entity.generic.explode", "entity.ghast.shoot"] },
  small_fireball: { keys: ["entity.generic.explode", "entity.blaze.shoot"] },
  leash_knot: { item: "lead" },
  ominous_item_spawner: { keys: ["block.trial_spawner.about_to_spawn_item", "item.ominous_bottle.dispose"] },
  giant: {
    keys: ["entity.generic.big_fall", "entity.generic.small_fall", "entity.generic.hurt", "entity.generic.death"]
  },
  item_display: null,
  block_display: null,
  text_display: null
};

// 变体声音不同的实体；其余变体沿用实体分组
const VARIANT = {
  item_frame: {
    default: { group: "item_frame" },
    glow: { group: "glow_item_frame" },
    sword: { group: "item_frame" }
  },
  thrown_item: {
    snowball: { group: "snowball" },
    egg: { group: "egg" },
    ender_pearl: { group: "ender_pearl" },
    experience_bottle: { group: "experience_bottle" },
    eye_of_ender: { keys: ["entity.ender_eye.launch", "entity.ender_eye.death"] },
    potion: { keys: ["entity.generic.drink"] },
    splash_potion: { group: "splash_potion" },
    lingering_potion: { group: "lingering_potion" }
  },
  sulfur_cube: {
    default: { group: "sulfur_cube" },
    small: { group: "small_sulfur_cube" }
  },
  falling_block: {
    sand: { block: "sand" },
    gravel: { block: "gravel" },
    stone: { block: "stone" },
    anvil: { block: "anvil" }
  }
};

// 幼年使用独立声音组的实体；其余幼年沿用成年声音
const BABY_GROUP = {
  cat: "baby_cat",
  chicken: "baby_chicken",
  horse: "baby_horse",
  nautilus: "baby_nautilus",
  pig: "baby_pig",
  wolf: "baby_wolf"
};

// 26.3 起猫、鸡、牛、猪、狼在出生时随机分配声音变体，预览里按组列出供切换
const SOUND_VARIANTS = {
  cat: [
    { id: "classic", label: "经典", group: "cat" },
    { id: "royal", label: "皇家", group: "cat_royal" }
  ],
  chicken: [
    { id: "classic", label: "经典", group: "chicken" },
    { id: "picky", label: "挑剔", group: "chicken_picky" }
  ],
  cow: [
    { id: "classic", label: "经典", group: "cow" },
    { id: "moody", label: "低沉", group: "cow_moody" }
  ],
  pig: [
    { id: "classic", label: "经典", group: "pig" },
    { id: "big", label: "大只", group: "pig_big" },
    { id: "mini", label: "小只", group: "pig_mini" }
  ],
  wolf: [
    { id: "classic", label: "经典", group: "wolf" },
    { id: "angry", label: "愤怒", group: "wolf_angry" },
    { id: "big", label: "大只", group: "wolf_big" },
    { id: "cute", label: "可爱", group: "wolf_cute" },
    { id: "grumpy", label: "暴躁", group: "wolf_grumpy" },
    { id: "puglin", label: "巴哥", group: "wolf_puglin" },
    { id: "sad", label: "悲伤", group: "wolf_sad" }
  ]
};

const ACTION_LABELS = {
  ambient: "环境",
  ambient_water: "水中环境",
  ambient_land: "陆地环境",
  idle: "待机",
  idle_air: "空中待机",
  idle_water: "水中待机",
  idle_ground: "地面待机",
  stray_ambient: "流浪环境",
  hurt: "受伤",
  hurt_water: "水中受伤",
  hurt_land: "陆地受伤",
  hurt_closed: "闭合受伤",
  hurt_baby: "幼年受伤",
  hurt_drown: "溺水受伤",
  hurt_freeze: "冰冻受伤",
  hurt_on_fire: "着火受伤",
  hurt_sweet_berry_bush: "甜浆果丛受伤",
  hurt_reduced: "减伤",
  hurt_small: "小体型受伤",
  death: "死亡",
  death_water: "水中死亡",
  death_land: "陆地死亡",
  death_baby: "幼年死亡",
  death_small: "小体型死亡",
  attack: "攻击",
  attack_impact: "攻击命中",
  attack_iron_door: "攻击铁门",
  attack_wooden_door: "攻击木门",
  crit: "暴击",
  knockback: "击退",
  nodamage: "无伤",
  strong: "重击",
  sweep: "横扫",
  weak: "轻击",
  step: "脚步",
  step_sand: "沙地脚步",
  step_lava: "岩浆脚步",
  step_wood: "木板脚步",
  swim: "游泳",
  splash: "水花",
  eat: "进食",
  drink: "饮用",
  drink_milk: "喝奶",
  drink_potion: "喝药水",
  dispose: "使用",
  milk: "挤奶",
  shear: "剪毛",
  saddle: "上鞍",
  chest: "装箱",
  jump: "跳跃",
  long_jump: "长跳",
  land: "落地",
  flop: "扑腾",
  shoot: "发射",
  throw: "投掷",
  pickup: "拾取",
  retrieve: "收回",
  break: "破坏",
  place: "放置",
  fall: "下落",
  hit: "命中",
  hit_ground: "地面命中",
  return: "回收",
  thunder: "雷击",
  charge: "蓄力",
  primed: "引爆",
  explode: "爆炸",
  sting: "蜇刺",
  pollinate: "授粉",
  loop: "循环",
  loop_aggressive: "愤怒循环",
  takeoff: "起飞",
  fly: "飞行",
  flap: "拍翼",
  growl: "低吼",
  scream: "尖叫",
  screech: "尖啸",
  bite: "撕咬",
  sniff: "嗅探",
  sniffing: "嗅探",
  scenting: "追踪气味",
  searching: "搜寻",
  digging: "挖掘",
  digging_stop: "停止挖掘",
  dig: "挖掘",
  happy: "开心",
  hiss: "嘶嘶",
  purr: "呼噜",
  purreow: "呼噜收尾",
  beg_for_food: "讨食",
  breathe: "呼吸",
  gallop: "疾驰",
  squirt: "喷墨",
  close: "关闭",
  open: "打开",
  teleport: "传送",
  stare: "凝视",
  deflect: "反弹",
  inhale: "吸气",
  slide: "滑行",
  whirl: "旋风",
  wind_burst: "风爆",
  launch: "发射",
  blast: "爆炸",
  large_blast: "大爆炸",
  twinkle: "闪烁",
  dash: "冲刺",
  dash_ready: "冲刺就绪",
  sit: "坐下",
  stand: "站起",
  get_up: "起身",
  lay_spawn: "产卵",
  lay_egg: "产卵",
  tongue: "舌头",
  egg: "下蛋",
  egg_break: "蛋破碎",
  egg_crack: "蛋裂纹",
  egg_hatch: "孵化",
  shamble: "蹒跚",
  curse: "诅咒",
  spawn: "生成",
  break_block: "破坏方块",
  cure: "治愈",
  converted: "转化",
  converted_to_zombified: "转化为僵尸猪灵",
  converted_to_zombie: "转化为僵尸",
  converted_to_drowned: "转化为溺尸",
  converted_to_stray: "转化为流浪者",
  infect: "感染",
  destroy_egg: "破坏虫卵",
  break_wooden_door: "破坏木门",
  shake: "甩水",
  whine: "呜咽",
  pant: "喘气",
  roar: "咆哮",
  stunned: "眩晕",
  celebrate: "庆祝",
  drunk: "醉酒",
  trade: "交易",
  no: "拒绝",
  yes: "同意",
  prepare_blindness: "准备失明",
  prepare_mirror: "准备镜像",
  prepare_attack: "准备攻击",
  prepare_summon: "准备召唤",
  prepare_wololo: "准备迷幻",
  mirror_move: "镜像移动",
  cast_spell: "施法",
  want: "索要",
  angry: "愤怒",
  retreat: "退却",
  admiring_item: "欣赏物品",
  jealous: "嫉妒",
  roll: "翻滚",
  peek: "探头",
  scute_drop: "掉落鳞甲",
  unroll_start: "开始展开",
  unroll_finish: "展开完成",
  brush: "刷拭",
  saddle_up: "上鞍",
  equip: "装备",
  unequip: "卸下",
  riding: "骑乘",
  harness_goggles_up: "抬起护目镜",
  harness_goggles_down: "放下护目镜",
  flap_wing: "拍翼",
  arm: "蓄力",
  horn_break: "羊角破碎",
  prepare_ram: "准备冲撞",
  ram_impact: "冲撞命中",
  milking: "挤奶",
  suspicious_milk: "可疑的奶",
  convert: "转化",
  sonic_charge: "蓄能音波",
  sonic_boom: "音爆",
  tendril_clicks: "触须声",
  emerge: "钻出",
  listening: "聆听",
  listening_angry: "愤怒聆听",
  nearby_close: "附近接近",
  nearby_closer: "附近更近",
  nearby_closest: "附近最近",
  heartbeat: "心跳",
  agitated: "躁动",
  absorb: "吸收",
  activate: "激活",
  deactivate: "停用",
  add_item: "放入物品",
  remove_item: "取出物品",
  rotate_item: "旋转物品",
  aggressive_ambient: "攻击性环境",
  aggro: "激怒",
  ambient_baby: "幼年环境",
  ambient_with_item: "持有物品环境",
  ambient_without_item: "无物品环境",
  armor: "上甲",
  big_fall: "重摔",
  small_fall: "摔落",
  blast_far: "远处爆炸",
  large_blast_far: "远处大爆炸",
  twinkle_far: "远处闪烁",
  blow_out: "泄气",
  blow_up: "膨胀",
  bounce: "弹跳",
  breath: "呼吸",
  burn: "燃烧",
  extinguish_fire: "灭火",
  burp: "打嗝",
  cant_breed: "无法繁殖",
  damage: "受损",
  dash_land: "陆地冲刺",
  dash_ready_land: "陆地冲刺就绪",
  disappeared: "消失",
  reappeared: "出现",
  drop_seed: "掉落种子",
  eject: "弹出",
  freeze: "冻结",
  unfreeze: "解冻",
  gallop_water: "水中疾驰",
  grow_up: "成长",
  hit_player: "命中玩家",
  impact: "撞击",
  inside: "车厢内",
  underwater: "水下",
  item_drop: "掉落物品",
  item_given: "给予物品",
  item_no_drop: "未掉落物品",
  item_taken: "取走物品",
  item_thrown: "投掷物品",
  jump_small: "小跳",
  jump_water: "水中跳跃",
  levelup: "升级",
  no_item_get: "无物品",
  no_item_no_get: "无物品且未取到",
  paddle_land: "划桨登陆",
  paddle_water: "划水",
  play: "玩耍",
  pre_sneeze: "喷嚏前",
  sneeze: "喷嚏",
  repair: "修复",
  shamble_baby: "幼年蹒跚",
  sleep: "睡觉",
  spin: "旋转",
  spit: "吐口水",
  squish: "挤压",
  squish_small: "小体型挤压",
  step_water: "水中脚步",
  swag: "摇摆",
  sway: "摇晃",
  swoop: "俯冲",
  twitch: "抽搐",
  warn: "警告",
  warning: "警告",
  worried_ambient: "担忧环境",
  push: "推动",
  high_speed: "高速",
  riptide_1: "激流 1",
  riptide_2: "激流 2",
  riptide_3: "激流 3",
  tied: "系上",
  untied: "解开",
  about_to_spawn_item: "即将生成物品",
  destroy: "破坏",
  use: "使用"
};

const TYPE_LABELS = {
  imitate: "模仿",
  work: "工作",
  screaming: "尖叫",
  bouncy: "弹性",
  explosive: "爆炸",
  fast_flat: "快速扁平",
  fast_sliding: "快速滑动",
  high_resistance: "高抗性",
  hot: "高温",
  light: "轻盈",
  regular: "普通",
  slow_bouncy: "慢速弹性",
  slow_flat: "慢速扁平",
  slow_sliding: "慢速滑动",
  sticky: "粘性"
};

const WORK_LABELS = {
  armorer: "盔甲匠",
  butcher: "屠夫",
  cartographer: "制图师",
  cleric: "牧师",
  farmer: "农民",
  fisherman: "渔夫",
  fletcher: "制箭师",
  leatherworker: "皮匠",
  librarian: "图书管理员",
  mason: "石匠",
  shepherd: "牧羊人",
  toolsmith: "工具匠",
  weaponsmith: "武器匠"
};

const GROUP_LABELS = {
  generic: "通用",
  sand: "沙子",
  gravel: "沙砾",
  stone: "石头",
  anvil: "铁砧",
  glass: "玻璃",
  trial_spawner: "试炼刷怪笼",
  trident: "三叉戟",
  lead: "拴绳",
  ominous_bottle: "不祥之瓶"
};

function actionLabel(name) {
  return ACTION_LABELS[name] ?? name;
}

function eventLabel(key) {
  const parts = key.split(".");
  if (parts[0] === "block") {
    return `${GROUP_LABELS[parts[1]] ?? parts[1]}·${actionLabel(parts.slice(2).join("_"))}`;
  }
  if (parts[0] === "item") {
    return `${GROUP_LABELS[parts[1]] ?? parts[1]}·${actionLabel(parts.slice(2).join("_"))}`;
  }
  const prefix = parts[1] === "generic" ? "通用·" : "";
  const suffix = parts.slice(2);
  if (suffix[0] === "imitate") {
    return `模仿·${entityLabels.get(suffix[1]) ?? suffix[1]}`;
  }
  if (suffix[0]?.startsWith("work_")) {
    const work = suffix[0].slice(5);
    return `工作·${WORK_LABELS[work] ?? work}`;
  }
  if (suffix[0] === "screaming") {
    return `${prefix}尖叫·${actionLabel(suffix[1])}`;
  }
  const labels = suffix.map((part) => TYPE_LABELS[part] ?? actionLabel(part));
  return prefix + labels.join("·");
}

const ORDER = [
  "ambient",
  "ambient_water",
  "ambient_land",
  "idle",
  "idle_air",
  "idle_water",
  "idle_ground",
  "stray_ambient",
  "hurt",
  "hurt_water",
  "hurt_land",
  "death",
  "death_water",
  "death_land",
  "attack",
  "shoot",
  "throw",
  "step",
  "swim",
  "splash",
  "eat",
  "drink",
  "milk",
  "shear",
  "saddle",
  "chest",
  "jump",
  "long_jump",
  "land",
  "flop",
  "charge",
  "primed",
  "explode",
  "pickup",
  "break",
  "place"
];

function keyOrder(key) {
  const index = ORDER.indexOf(key.split(".")[2]);
  return index < 0 ? ORDER.length : index;
}

const resolveCache = new Map();

// sounds.json 里事件可以引用其他事件，按 volume/pitch 叠乘展开成文件条目
function resolveEvent(key, stack = []) {
  const cached = resolveCache.get(key);
  if (cached) return cached;
  if (stack.includes(key)) return [];
  const def = sounds[key];
  if (!def) return [];
  const result = [];
  for (const item of def.sounds ?? []) {
    const entry = typeof item === "string" ? { name: item } : item;
    if (entry.type === "event") {
      const sub = resolveEvent(stripNs(entry.name), [...stack, key]);
      for (const sound of sub) {
        result.push({
          name: sound.name,
          volume: round((entry.volume ?? 1) * sound.volume),
          pitch: round((entry.pitch ?? 1) * sound.pitch),
          weight: Math.max(1, entry.weight ?? sound.weight)
        });
      }
    } else {
      result.push({
        name: stripNs(entry.name),
        volume: round(entry.volume ?? 1),
        pitch: round(entry.pitch ?? 1),
        weight: Math.max(1, entry.weight ?? 1)
      });
    }
  }
  resolveCache.set(key, result);
  return result;
}

function round(value) {
  return Math.round(value * 1000) / 1000;
}

function sourceKeys(source) {
  if (!source) return [];
  if (source.group) return Object.keys(sounds).filter((key) => key.startsWith(`entity.${source.group}.`));
  if (source.block) return Object.keys(sounds).filter((key) => key.startsWith(`block.${source.block}.`));
  if (source.item) return Object.keys(sounds).filter((key) => key.startsWith(`item.${source.item}.`));
  return source.keys ?? [];
}

function buildEvents(source) {
  const events = [];
  for (const key of sourceKeys(source)) {
    const entries = resolveEvent(key);
    if (!entries.length) continue;
    events.push({ key, label: eventLabel(key), sounds: entries });
  }
  events.sort((a, b) => keyOrder(a.key) - keyOrder(b.key) || a.label.localeCompare(b.label, "zh"));
  return events;
}

const out = {};
const problems = [];

for (const entity of catalog.entities) {
  if (entity.id in SPECIAL && !SPECIAL[entity.id]) continue;
  if (entity.id in VARIANT) {
    const variants = {};
    for (const variant of entity.variants) {
      const source = VARIANT[entity.id][variant.id];
      const events = buildEvents(source);
      if (!events.length) problems.push(`${entity.id}/${variant.id}: 没有可用声音事件`);
      variants[variant.id] = events;
    }
    out[entity.id] = { variants };
    continue;
  }
  const soundVariants = SOUND_VARIANTS[entity.id];
  if (soundVariants) {
    const babyGroup = BABY_GROUP[entity.id];
    const baby = babyGroup ? buildEvents({ group: babyGroup }) : [];
    const sets = {};
    for (const item of soundVariants) {
      const events = buildEvents({ group: item.group });
      if (!events.length) {
        problems.push(`${entity.id}/${item.id}: 没有可用声音事件`);
        continue;
      }
      sets[item.id] = { label: item.label, events, ...(baby.length ? { baby } : {}) };
    }
    out[entity.id] = { soundVariants: sets };
    continue;
  }
  const source = SPECIAL[entity.id] ?? (GROUP[entity.id] ? { group: GROUP[entity.id] } : null);
  if (!source) {
    problems.push(`${entity.id}: 缺少声音分组映射`);
    continue;
  }
  const events = buildEvents(source);
  if (!events.length) {
    problems.push(`${entity.id}: 没有可用声音事件`);
    continue;
  }
  const entry = { events };
  const babyGroup = BABY_GROUP[entity.id];
  if (babyGroup) {
    const baby = buildEvents({ group: babyGroup });
    if (baby.length) entry.baby = baby;
    else problems.push(`${entity.id}: 幼年分组 ${babyGroup} 为空`);
  }
  out[entity.id] = entry;
}

const missing = new Set();
for (const entry of Object.values(out)) {
  const lists = [entry.events, entry.baby, ...Object.values(entry.variants ?? {})];
  for (const set of Object.values(entry.soundVariants ?? {})) lists.push(set.events, set.baby);
  for (const events of lists) {
    for (const event of events ?? []) {
      for (const sound of event.sounds) {
        if (!fs.existsSync(path.join(soundDir, `${sound.name}.ogg`))) missing.add(sound.name);
      }
    }
  }
}

fs.writeFileSync(outPath, JSON.stringify({ entities: out }));
console.log(`entities: ${Object.keys(out).length}`);
if (missing.size) {
  console.log("missing sounds:");
  for (const name of [...missing].sort()) console.log(`  ${name}.ogg`);
}
if (problems.length) {
  console.log("problems:");
  for (const problem of problems) console.log(`  ${problem}`);
}
if (missing.size || problems.length) process.exitCode = 1;
