// 前後端共用契約（對應 docs/03_api_schema.md、docs/05_stats_economy.md）。

export const PROTAGONIST_ID = 'player'; // 舊存檔相容；新局以 is_protagonist 辨識

export type Gender = 'male' | 'female';

export type BaseLine =
  | 'farmer'
  | 'lumberjack'
  | 'miner'
  | 'water'
  | 'wanderer'
  | 'apprentice'
  | 'medical';

/** @deprecated 相容舊型別別名 */
export type JobKind = BaseLine;

export type MentalState =
  | 'stable'
  | 'strained'
  | 'shaken'
  | 'paranoid'
  | 'broken'
  | 'dementia';

export interface Stats {
  str: number;
  agi: number;
  wis: number;
  sta: number;
  luk: number;
}

export interface ProfessionSlot {
  line: BaseLine | null;
  grade?: number;
  branch?: number;
  tier: number;
  tier_action_count?: number;
  grade_action_count?: number;
  /** @deprecated 舊欄位 */
  kind?: BaseLine | null;
}

export interface Agent {
  id: string;
  name: string;
  gender: Gender;
  job: ProfessionSlot;
  /** 後端計算：對口工作（升階用）。 */
  counterpart_action?: PlayerAction;
  /** 後端計算：職業對口工作（通常一項；流浪者對口為探索）。 */
  work_actions?: PlayerAction[];
  action_labels?: Partial<Record<PlayerAction, string>>;
  job_display?: string;
  stats: Stats;
  max_stats: Stats;
  loop_count: number;
  hp: number;
  max_hp: number;
  sp: number;
  sp_max: number;
  mental: number;
  mental_stability?: number;
  stress: number;
  mental_state: MentalState;
  days_starving: number;
  days_thirsty: number;
  alive: boolean;
  persona_seed: string;
  soul_digest: string;
  is_protagonist?: boolean;
  worked_today?: boolean;
  rested_today?: boolean;
  heals_used_today?: number;
  /** 後端計算：對口工作名稱與單次 SP 產量區間。 */
  work_output_preview?: WorkOutputPreview;
}

export interface WorkOutputPreview {
  actionLabel: string;
  resource: string;
  min: number;
  max: number;
  note?: string;
}

export function formatWorkOutputRange(p: WorkOutputPreview): string {
  if (p.min <= 0 && p.max <= 0) {
    return `${p.resource}（目前無產出）`;
  }
  if (p.min === p.max) {
    return `${p.resource} +${p.min}／次 SP`;
  }
  return `${p.resource} +${p.min}～+${p.max}／次 SP`;
}

function normalizeWorkOutputPreview(raw: unknown): WorkOutputPreview | undefined {
  if (!raw || typeof raw !== 'object') return undefined;
  const o = raw as Record<string, unknown>;
  const actionLabel = String(o['actionLabel'] ?? o['action_label'] ?? '');
  const resource = String(o['resource'] ?? '');
  if (!actionLabel || !resource) return undefined;
  return {
    actionLabel,
    resource,
    min: Number(o['min'] ?? 0),
    max: Number(o['max'] ?? 0),
    note: o['note'] != null ? String(o['note']) : undefined,
  };
}

export interface Fortification {
  current: number;
  max: number;
  level?: number;
}

export interface FortUpgradeCost {
  food: number;
  water: number;
  wood: number;
  stone: number;
}

export interface FortRepairCost {
  wood: number;
  stone: number;
  gain: number;
}

export interface Resources {
  food: number;
  water: number;
  wood: number;
  stone: number;
  fortification: Fortification;
}

export interface Inventory {
  herbs: number;
  hp_potions: number;
  sp_potions: number;
  enhancement_potions: number;
  stability_potions: number;
  revival_items: number;
}

export interface Facilities {
  farms: number;
  reservoirs: number;
  sawmills: number;
  greenhouses: number;
  food_boosts?: number;
  water_boosts?: number;
  wood_boosts?: number;
  stone_boosts?: number;
  herb_boosts?: number;
}

export interface CampUpgrades {
  meditation_orbs: number;
  recovery_orbs: number;
  stability_orbs: number;
  str_crystals: number;
  agi_crystals: number;
  wis_crystals: number;
  sta_crystals: number;
  luk_crystals: number;
}

export interface MineShaft {
  id: string;
}

export interface ExplorationState {
  rivers_unlocked: number;
  mines_unlocked: number;
}

export interface PassiveRates {
  food: number;
  water: number;
  wood: number;
  stone: number;
}

export interface ResourcePassiveLine {
  facility: number;
  direct: number;
  bonus_pct: number;
  boost_pct?: number;
  total: number;
  profession?: string | null;
}

export interface PassiveBreakdown {
  food: ResourcePassiveLine;
  water: ResourcePassiveLine;
  wood: ResourcePassiveLine;
  stone: ResourcePassiveLine;
  herbs: ResourcePassiveLine;
}

/** 每日淨變化（被動產出 − 消耗），供 UI 日收支欄顯示。 */
export type DailyDelta = PassiveRates;

/** 資源／數量向下取整（顯示與 UI 判斷用，避免四捨五入誤導）。 */
export function floorAmt(n: number): number {
  return Math.floor(n);
}

export function formatDailyDelta(n: number): string {
  const r = Math.floor(n);
  if (r > 0) return `(+${r})`;
  if (r < 0) return `(${r})`;
  return '(0)';
}

/** 與 formatDailyDelta 相同進位，供樣式判斷用 */
export function flooredDelta(n: number): number {
  return Math.floor(n);
}

/** @deprecated 使用 flooredDelta */
export const roundedDelta = flooredDelta;

/** 數量顯示：固定 5 位寬、右對齊（不足補空格） */
export function formatAmt(n: number): string {
  const s = String(Math.floor(n));
  if (s.length >= 5) return s;
  return s.padStart(5, ' ');
}

/** 現值/上限，例如 150/200 */
export function formatPair(current: number, max: number): string {
  return `${Math.floor(current)}/${Math.floor(max)}`;
}

export interface ProfessionRules {
  spawnNone: number;
  spawnTier0: number;
  spawnTierHigh: number;
  /** 名額滿時無職業者野外悟職成功率 */
  selfDiscoverChance: number;
  /** @deprecated 悟職業已併入野外遭遇 */
  jobDiscoveryChance?: number;
  gradeUpChancePerTier: number;
  tierUpChancePerTier: number;
  /** @deprecated 同 gradeUpChancePerTier */
  gradeUpChance: number;
  /** @deprecated 同 gradeUpChancePerTier */
  promoteChance: number;
  tierBaseChance: number;
  tierChancePer10Actions: number;
  tierPityCount: number;
  tierPityCounts: number[];
  gradePityCounts: number[];
  maxTier: number;
  protagonistMaxGrade: number;
}

export const DEFAULT_PROFESSION_RULES: ProfessionRules = {
  spawnNone: 0.9,
  spawnTier0: 0.09,
  spawnTierHigh: 0.01,
  selfDiscoverChance: 0.05,
  gradeUpChancePerTier: 0.0001,
  tierUpChancePerTier: 0.001,
  gradeUpChance: 0.0001,
  promoteChance: 0.0001,
  tierBaseChance: 0.0001,
  tierChancePer10Actions: 0.0001,
  tierPityCount: 500,
  tierPityCounts: [500, 1000, 1500, 2000, 2500, 3000, 3500, 4000, 4500, 5000],
  gradePityCounts: [15000, 50000],
  maxTier: 10,
  protagonistMaxGrade: 4,
};

export interface SaveMeta {
  autoSave: boolean;
  restored?: boolean;
  path?: string;
}

export interface Snapshot {
  currentDay: number;
  totalDays: number;
  loopIndex: number;
  gameOver?: boolean;
  saveMeta?: SaveMeta;
  livingCount: number;
  maxSurvivors?: number;
  statCap?: number;
  statCapsByTier?: number[];
  resources: Resources;
  inventory?: Inventory;
  facilities?: Facilities;
  campUpgrades?: CampUpgrades;
  mineShafts?: MineShaft[];
  exploration?: ExplorationState;
  passiveRates?: PassiveRates;
  passiveBreakdown?: PassiveBreakdown;
  dailyDelta?: DailyDelta;
  dailyHerbDelta?: number;
  herbHealCost?: number;
  herbHealAmount?: number;
  facilityCosts?: FacilityCosts;
  facilityBuildable?: FacilityBuildable;
  shopCosts?: ShopCosts;
  fortUpgradeCost?: FortUpgradeCost;
  fortRepairCost?: FortRepairCost;
  weather?: WeatherKind;
  professionRules?: ProfessionRules;
  omens: string[];
  agents: Agent[];
}

export type PlayerAction =
  | 'gather'
  | 'chop_wood'
  | 'build'
  | 'explore'
  | 'mine'
  | 'draw_water'
  | 'herbalism';

export const PROTAGONIST_WORK_ACTIONS: PlayerAction[] = [
  'gather',
  'chop_wood',
  'mine',
  'draw_water',
  'herbalism',
  'explore',
];

export type WeatherKind =
  | 'hot'
  | 'humid'
  | 'cold'
  | 'dry'
  | 'fog'
  | 'earthquake'
  | 'sandstorm';

export const WEATHER_LABEL: Record<WeatherKind, string> = {
  hot: '炎熱',
  humid: '潮濕',
  cold: '寒冷',
  dry: '乾燥',
  fog: '大霧',
  earthquake: '地震',
  sandstorm: '沙塵暴',
};

export const WEATHER_DESC: Record<WeatherKind, string> = {
  hot: '水源消耗 +50%',
  humid: '總木材 −10%',
  cold: '食物消耗 +50%',
  dry: '總石材 −10%',
  fog: '戶外工作效率降低',
  earthquake: '體力工作大幅減效',
  sandstorm: '戶外探索幾近停擺',
};

export type FacilityKind =
  | 'farm'
  | 'reservoir'
  | 'sawmill'
  | 'mine_shaft'
  | 'greenhouse'
  | 'food_boost'
  | 'water_boost'
  | 'wood_boost'
  | 'stone_boost'
  | 'herb_boost';

export type ShopItemKind =
  | 'meditation_orb'
  | 'recovery_orb'
  | 'stability_orb'
  | 'str_crystal'
  | 'agi_crystal'
  | 'wis_crystal'
  | 'sta_crystal'
  | 'luk_crystal';

export type CampItem = 'revival' | 'hp_potion' | 'sp_potion' | 'enhancement' | 'stability_potion';

/** 消耗品在 inventory 的欄位（不含 herbs）。 */
export type ConsumableInventoryKey =
  | 'revival_items'
  | 'hp_potions'
  | 'sp_potions'
  | 'enhancement_potions'
  | 'stability_potions';

export interface CampItemDef {
  id: CampItem;
  inventoryKey: ConsumableInventoryKey;
  shortLabel: string;
  label: string;
}

/** CampItem ↔ inventory 欄位 ↔ 文案（前後端 key 一致：snake_case）。 */
export const CAMP_ITEM_DEFS: readonly CampItemDef[] = [
  {
    id: 'revival',
    inventoryKey: 'revival_items',
    shortLabel: '復活',
    label: '復活道具',
  },
  {
    id: 'hp_potion',
    inventoryKey: 'hp_potions',
    shortLabel: 'HP藥',
    label: 'HP 藥水',
  },
  {
    id: 'sp_potion',
    inventoryKey: 'sp_potions',
    shortLabel: 'SP藥',
    label: 'SP 藥水',
  },
  {
    id: 'enhancement',
    inventoryKey: 'enhancement_potions',
    shortLabel: '增強',
    label: '增強藥水',
  },
  {
    id: 'stability_potion',
    inventoryKey: 'stability_potions',
    shortLabel: '安定',
    label: '安定藥',
  },
];

export const CAMP_ITEMS: CampItem[] = CAMP_ITEM_DEFS.map((d) => d.id);

export const ITEM_LABEL: Record<CampItem, string> = Object.fromEntries(
  CAMP_ITEM_DEFS.map((d) => [d.id, d.label]),
) as Record<CampItem, string>;

export function campItemDef(item: CampItem): CampItemDef {
  return CAMP_ITEM_DEFS.find((d) => d.id === item)!;
}

export function campItemCount(inv: Inventory, item: CampItem): number {
  return inv[campItemDef(item).inventoryKey];
}

export const ACTION_LABEL: Record<PlayerAction, string> = {
  gather: '採集',
  chop_wood: '伐木',
  build: '修繕勞動',
  explore: '探索',
  mine: '挖礦',
  draw_water: '引水',
  herbalism: '採藥',
};

export interface FacilityDef {
  kind: FacilityKind;
  label: string;
  icon: string;
  hint: string;
  countKey: keyof Facilities | 'mine_shafts';
}

export const FACILITY_RESOURCE_DEFS: readonly FacilityDef[] = [
  {
    kind: 'farm',
    label: '農田',
    icon: '🌾',
    hint: '每日被動產糧',
    countKey: 'farms',
  },
  {
    kind: 'reservoir',
    label: '水庫',
    icon: '💧',
    hint: '每日被動產水（需探索河流）',
    countKey: 'reservoirs',
  },
  {
    kind: 'sawmill',
    label: '伐木機',
    icon: '🪓',
    hint: '每日被動產木',
    countKey: 'sawmills',
  },
  {
    kind: 'mine_shaft',
    label: '礦井',
    icon: '⛏',
    hint: '每日被動產石（需探索礦坑）',
    countKey: 'mine_shafts',
  },
  {
    kind: 'greenhouse',
    label: '培養間',
    icon: '🌿',
    hint: '每日被動產藥',
    countKey: 'greenhouses',
  },
];

export const FACILITY_BOOST_DEFS: readonly FacilityDef[] = [
  {
    kind: 'food_boost',
    label: '糧食強化',
    icon: '🌾',
    hint: '糧食產出每級 +5%（最終乘法）',
    countKey: 'food_boosts',
  },
  {
    kind: 'water_boost',
    label: '水源強化',
    icon: '💧',
    hint: '水源產出每級 +5%（最終乘法）',
    countKey: 'water_boosts',
  },
  {
    kind: 'wood_boost',
    label: '木材強化',
    icon: '🪓',
    hint: '木材產出每級 +5%（最終乘法）',
    countKey: 'wood_boosts',
  },
  {
    kind: 'stone_boost',
    label: '石材強化',
    icon: '⛏',
    hint: '石材產出每級 +5%（最終乘法）',
    countKey: 'stone_boosts',
  },
  {
    kind: 'herb_boost',
    label: '藥草強化',
    icon: '🌿',
    hint: '藥草產出每級 +5%（最終乘法）',
    countKey: 'herb_boosts',
  },
];

export const FACILITY_LABEL: Record<FacilityKind, string> = Object.fromEntries(
  [...FACILITY_RESOURCE_DEFS, ...FACILITY_BOOST_DEFS].map((d) => [d.kind, d.label]),
) as Record<FacilityKind, string>;

export const FACILITY_KINDS: FacilityKind[] = [
  ...FACILITY_RESOURCE_DEFS.map((d) => d.kind),
  ...FACILITY_BOOST_DEFS.map((d) => d.kind),
];

export interface ShopCost {
  food: number;
  water: number;
  wood: number;
  stone: number;
  herbs: number;
}

export type ShopCosts = Record<ShopItemKind, ShopCost>;

export interface ShopItemDef {
  id: ShopItemKind;
  label: string;
  hint: string;
  icon: string;
  upgradeKey: keyof CampUpgrades;
}

export const SHOP_ITEM_DEFS: readonly ShopItemDef[] = [
  {
    id: 'meditation_orb',
    label: '冥想球',
    hint: '全隊 SP 上限+3、每日 SP+1',
    icon: '🔮',
    upgradeKey: 'meditation_orbs',
  },
  {
    id: 'recovery_orb',
    label: '回復球',
    hint: '全隊 HP 上限+10、每日 HP+5',
    icon: '💚',
    upgradeKey: 'recovery_orbs',
  },
  {
    id: 'stability_orb',
    label: '安定球',
    hint: '每日全隊精神+5（每顆累加，無上限提升）',
    icon: '🧘',
    upgradeKey: 'stability_orbs',
  },
  {
    id: 'str_crystal',
    label: '力量水晶',
    hint: '全隊力量+1（含上限）',
    icon: '💪',
    upgradeKey: 'str_crystals',
  },
  {
    id: 'agi_crystal',
    label: '敏捷水晶',
    hint: '全隊敏捷+1（含上限）',
    icon: '💨',
    upgradeKey: 'agi_crystals',
  },
  {
    id: 'wis_crystal',
    label: '智慧水晶',
    hint: '全隊智慧+1（含上限）',
    icon: '📜',
    upgradeKey: 'wis_crystals',
  },
  {
    id: 'sta_crystal',
    label: '耐力水晶',
    hint: '全隊耐力+1（含上限）',
    icon: '🛡',
    upgradeKey: 'sta_crystals',
  },
  {
    id: 'luk_crystal',
    label: '幸運水晶',
    hint: '全隊幸運+1（含上限）',
    icon: '🍀',
    upgradeKey: 'luk_crystals',
  },
];

export const SHOP_ORB_DEFS: readonly ShopItemDef[] = SHOP_ITEM_DEFS.slice(0, 3);
export const SHOP_STAT_CRYSTAL_DEFS: readonly ShopItemDef[] = SHOP_ITEM_DEFS.slice(3);

export const SHOP_ITEM_KINDS: ShopItemKind[] = SHOP_ITEM_DEFS.map((d) => d.id);

export const DEFAULT_ORB_SHOP_COST: ShopCost = {
  food: 100,
  water: 100,
  wood: 100,
  stone: 100,
  herbs: 100,
};

export const DEFAULT_CRYSTAL_SHOP_COST: ShopCost = {
  food: 50,
  water: 50,
  wood: 50,
  stone: 50,
  herbs: 50,
};

export const DEFAULT_SHOP_COSTS: ShopCosts = Object.fromEntries(
  SHOP_ITEM_KINDS.map((k) => [
    k,
    {
      ...(k.endsWith('_orb')
        ? DEFAULT_ORB_SHOP_COST
        : DEFAULT_CRYSTAL_SHOP_COST),
    },
  ]),
) as ShopCosts;

export interface BuildCost {
  wood: number;
  stone: number;
}

export type FacilityCosts = Record<FacilityKind, BuildCost>;

export type FacilityBuildable = Record<FacilityKind, boolean>;

export const DEFAULT_BUILD_COST: BuildCost = { wood: 0, stone: 0 };

export const DEFAULT_FACILITY_COSTS: FacilityCosts = {
  farm: { wood: 10, stone: 5 },
  reservoir: { wood: 12, stone: 3 },
  sawmill: { wood: 15, stone: 0 },
  mine_shaft: { wood: 6, stone: 9 },
  greenhouse: { wood: 10, stone: 5 },
  food_boost: { wood: 8, stone: 7 },
  water_boost: { wood: 8, stone: 7 },
  wood_boost: { wood: 8, stone: 7 },
  stone_boost: { wood: 8, stone: 7 },
  herb_boost: { wood: 8, stone: 7 },
};

export interface CommandResult {
  ok: boolean;
  message: string;
  log_lines?: string[];
  recruited?: Agent;
  agentId?: string;
  tier_up?: string;
  grade_up?: string;
  /** 升等當下職業階 0～10，光暈強度。 */
  gradeUpTier?: number;
  job_discovered?: string;
  /** 行動完成當下職業標籤（日誌名稱右側）。 */
  speakerJob?: string;
}

export interface DayReport {
  day: number;
  omens: string[];
  disaster: string | null;
  casualties: string[];
  injuries?: string[];
  breakdowns: string[];
  volcano: boolean;
  loop_ended: boolean;
  game_over?: boolean;
  events?: string[];
  disaster_effects?: string[];
}

export interface ChatMessage {
  id?: string;
  name: string;
  /** 名稱右側顯示的職業（如 0階農民）。 */
  jobLabel?: string;
  text: string;
  streaming?: boolean;
  /** 整行醒目播報（天災／火山／日結）。 */
  banner?: 'disaster' | 'volcano' | 'day';
}

export const BASE_LINE_LABEL: Record<BaseLine, string> = {
  farmer: '農民',
  lumberjack: '樵夫',
  miner: '礦工',
  water: '担水人',
  wanderer: '流浪者',
  apprentice: '學徒',
  medical: '药童',
};

const BASE_LINES = new Set<BaseLine>(Object.keys(BASE_LINE_LABEL) as BaseLine[]);

/** 舊版 13 職業存檔 → 新體系 line / grade / branch（僅顯示遷移用） */
const LEGACY_KIND_MAP: Record<
  string,
  { line: BaseLine; grade?: number; branch?: number }
> = {
  farmer: { line: 'farmer' },
  lumberjack: { line: 'lumberjack' },
  miner: { line: 'miner' },
  wanderer: { line: 'wanderer' },
  hunter: { line: 'farmer', grade: 1, branch: 0 },
  scholar: { line: 'apprentice', grade: 1, branch: 0 },
  soldier: { line: 'apprentice', grade: 1, branch: 1 },
  caretaker: { line: 'medical', grade: 1, branch: 0 },
  doctor: { line: 'medical', grade: 2, branch: 0 },
  engineer: { line: 'apprentice', grade: 1, branch: 2 },
  meteorologist: { line: 'apprentice', grade: 2, branch: 0 },
  geologist: { line: 'miner', grade: 1, branch: 1 },
  naturalist: { line: 'wanderer', grade: 1, branch: 1 },
  water: { line: 'water' },
  apprentice: { line: 'apprentice' },
  medical: { line: 'medical' },
};

function isBaseLine(v: string | null | undefined): v is BaseLine {
  return v != null && BASE_LINES.has(v as BaseLine);
}

function normalizeJobSlot(
  jobRaw?: ProfessionSlot | null,
  legacy?: string | null,
): ProfessionSlot {
  const rawKind = jobRaw?.kind ?? legacy ?? null;
  let line: BaseLine | null = isBaseLine(jobRaw?.line ?? null)
    ? (jobRaw!.line as BaseLine)
    : null;
  let grade = Number(jobRaw?.grade ?? 0);
  let branch = Number(jobRaw?.branch ?? 0);
  const tier = Number(jobRaw?.tier ?? 0);

  if (!line && rawKind) {
    const mig = LEGACY_KIND_MAP[rawKind];
    if (mig) {
      line = mig.line;
      if (mig.grade != null) grade = mig.grade;
      if (mig.branch != null) branch = mig.branch;
    } else if (isBaseLine(rawKind)) {
      line = rawKind;
    }
  }

  return {
    line,
    grade: Number.isFinite(grade) ? grade : 0,
    branch: Number.isFinite(branch) ? branch : 0,
    tier: Number.isFinite(tier) ? tier : 0,
    tier_action_count: Number(jobRaw?.tier_action_count ?? 0),
    grade_action_count: Number(jobRaw?.grade_action_count ?? 0),
  };
}

export function professionTitle(line: BaseLine, grade: number, _branch = 0): string {
  const g = Math.min(2, Math.max(0, Math.floor(grade)));
  switch (line) {
    case 'farmer':
      return ['農民', '農師', '豐收使'][g] ?? '農民';
    case 'lumberjack':
      return ['樵夫', '木匠', '大匠'][g] ?? '樵夫';
    case 'miner':
      return ['礦工', '工頭', '礦山主'][g] ?? '礦工';
    case 'water':
      return ['担水人', '引水师', '泉誓者'][g] ?? '担水人';
    case 'wanderer':
      return ['流浪者', '探險家', '開拓者'][g] ?? '流浪者';
    case 'apprentice':
      return ['學徒', '工匠', '築城師'][g] ?? '學徒';
    case 'medical':
      return ['药童', '藥師', '藥聖'][g] ?? '药童';
    default:
      return BASE_LINE_LABEL[line as BaseLine] ?? '未知職業';
  }
}

export function protagonistTitle(grade: number): string {
  if (grade >= 4) return '救世主';
  if (grade >= 3) return '守島者';
  if (grade >= 2) return '傳奇';
  if (grade >= 1) return '英雄';
  return '主角';
}

export function protagonistNextTitle(grade: number, maxGrade = 4): string | null {
  if (grade >= maxGrade) return null;
  return protagonistTitle(grade + 1);
}

export function protagonistDisplay(tier: number, grade: number): string {
  return `${tier}階${protagonistTitle(grade)}`;
}

export function jobDisplay(
  job: ProfessionSlot | null | undefined,
  isProtagonist?: boolean,
  displayOverride?: string,
): string {
  if (isProtagonist) {
    if (displayOverride && displayOverride !== 'undefined') return displayOverride;
    return protagonistDisplay(job?.tier ?? 0, job?.grade ?? 0);
  }
  if (displayOverride && displayOverride !== 'undefined') return displayOverride;
  const line = job?.line ?? null;
  if (!line) return '無職業';
  const tier = job?.tier ?? 0;
  const grade = job?.grade ?? 0;
  const branch = job?.branch ?? 0;
  const title = professionTitle(line, grade, branch);
  return `${tier}階${title}`;
}

/** 職業系排序（與後端 BaseLine::BASIC_POOL 一致）。 */
const BASE_LINE_ORDER: readonly BaseLine[] = [
  'farmer',
  'lumberjack',
  'miner',
  'water',
  'wanderer',
  'apprentice',
  'medical',
];

export function agentJobLine(agent: Agent): BaseLine | null {
  const line = agent.job?.line ?? agent.job?.kind ?? null;
  return line ?? null;
}

/** 倖存者名冊：有職業者在前，同系再依階級／生等／姓名。 */
export function compareAgentsByProfession(a: Agent, b: Agent): number {
  const aHas = agentJobLine(a) !== null ? 0 : 1;
  const bHas = agentJobLine(b) !== null ? 0 : 1;
  if (aHas !== bHas) return aHas - bHas;

  const lineRank = (line: BaseLine | null): number => {
    if (line === null) return BASE_LINE_ORDER.length;
    const idx = BASE_LINE_ORDER.indexOf(line);
    return idx >= 0 ? idx : BASE_LINE_ORDER.length;
  };
  const lineCmp = lineRank(agentJobLine(a)) - lineRank(agentJobLine(b));
  if (lineCmp !== 0) return lineCmp;

  const tierA = a.job?.tier ?? 0;
  const tierB = b.job?.tier ?? 0;
  if (tierB !== tierA) return tierB - tierA;

  const gradeA = a.job?.grade ?? 0;
  const gradeB = b.job?.grade ?? 0;
  if (gradeB !== gradeA) return gradeB - gradeA;

  return a.name.localeCompare(b.name, 'zh-Hant');
}

export function isDoctor(agent: Agent): boolean {
  const line = agent.job?.line ?? agent.job?.kind;
  return line === 'medical' && (agent.job.grade ?? 0) >= 1;
}

export function isClergy(agent: Agent): boolean {
  const line = agent.job?.line ?? agent.job?.kind;
  return line === 'medical' && (agent.job.grade ?? 0) >= 2;
}

/** @deprecated 使用 isDoctor */
export function isMedicalHealer(agent: Agent): boolean {
  return isDoctor(agent);
}

export function tierUpDisplayChance(tier: number, rules: ProfessionRules): number {
  const t = Math.min(tier, rules.maxTier);
  return t * rules.tierUpChancePerTier;
}

export function gradeUpDisplayChance(tier: number, rules: ProfessionRules): number {
  const t = Math.min(tier, rules.maxTier);
  return t * rules.gradeUpChancePerTier;
}

/** 保底門檻：index = 當前 tier/grade，更高沿用末項。 */
export function pityThreshold(counts: number[], index: number): number {
  if (!counts.length) return Number.POSITIVE_INFINITY;
  const i = Math.max(0, Math.min(Math.floor(index), counts.length - 1));
  return counts[i] ?? counts[counts.length - 1];
}

export function tierPityThreshold(rules: ProfessionRules, tier: number): number {
  if (tier >= rules.maxTier) return Number.POSITIVE_INFINITY;
  return pityThreshold(rules.tierPityCounts, tier);
}

export function gradePityThreshold(
  rules: ProfessionRules,
  grade: number,
  protagonist: boolean,
): number {
  const max = protagonist ? rules.protagonistMaxGrade : 2;
  if (grade >= max) return Number.POSITIVE_INFINITY;
  return pityThreshold(rules.gradePityCounts, grade);
}

export function pityProgressLabel(current: number, threshold: number): string {
  if (!Number.isFinite(threshold)) return '已滿';
  return `${Math.max(0, Math.floor(current))} / ${threshold}`;
}

export interface AutoExecuteContext {
  fortCurrent: number;
  fortMax: number;
}

/** @deprecated 使用 gradeUpDisplayChance(agent.job.tier, rules) */
export function gradeUpChance(rules: ProfessionRules): number {
  return rules.gradeUpChancePerTier;
}

/** @deprecated 使用 tierUpDisplayChance / gradeUpDisplayChance */
export function tierChanceAt(_count: number, rules: ProfessionRules): number {
  return rules.gradeUpChancePerTier;
}

export function formatPercent(rate: number): string {
  if (rate >= 0.01) return `${(rate * 100).toFixed(2)}%`;
  if (rate >= 0.0001) return `${(rate * 100).toFixed(4)}%`;
  return `${(rate * 100).toFixed(6)}%`;
}

export function nextTierLabel(tier: number, grade?: number, maxTier = 10): string {
  if (tier < maxTier) return `${tier + 1}階`;
  if ((grade ?? 0) < 2) return '升等（進階→傳奇）';
  return '—';
}

export const MENTAL_LABEL: Record<MentalState, string> = {
  stable: '安定',
  strained: '緊繃',
  shaken: '動搖',
  paranoid: '偏執',
  broken: '崩潰',
  dementia: '崩潰',
};

/** 精神狀態最差（崩潰）— 用於人物卡警示外框。 */
export function isWorstMentalState(state: MentalState): boolean {
  return state === 'broken' || state === 'dementia';
}

export const GENDER_LABEL: Record<Gender, string> = {
  male: '男',
  female: '女',
};

export const STAT_LABEL = {
  str: '力',
  agi: '敏',
  wis: '智',
  sta: '體',
  luk: '運',
} as const;

export const STAT_KEYS = Object.keys(STAT_LABEL) as (keyof Stats)[];

export const DEFAULT_STAT_CAPS_BY_TIER = [20, 30, 40, 50, 65, 80, 95, 110, 130, 150, 200];

/** @deprecated 使用 statCapForTier */
export const DEFAULT_STAT_CAP = 200;

export function statCapForTier(
  tier: number,
  caps: readonly number[] = DEFAULT_STAT_CAPS_BY_TIER,
): number {
  const t = Math.max(0, Math.floor(tier));
  if (t < caps.length) return caps[t]!;
  return caps[caps.length - 1] ?? 200;
}

export function agentStatCap(
  agent: Agent,
  caps: readonly number[] = DEFAULT_STAT_CAPS_BY_TIER,
): number {
  return statCapForTier(agent.job?.tier ?? 0, caps);
}

/** 該夥伴使用此道具是否仍有實際收益（與後端 use_item 對齊）。 */
export function agentCanBenefitFromItem(
  agent: Agent,
  item: CampItem,
  statCaps: readonly number[] = DEFAULT_STAT_CAPS_BY_TIER,
): boolean {
  switch (item) {
    case 'revival':
      return !agent.alive;
    case 'hp_potion':
      return agent.alive && agent.hp < agent.max_hp;
    case 'sp_potion':
      return agent.alive && agent.sp < agent.sp_max;
    case 'stability_potion':
      return agent.alive && agent.mental < 100;
    case 'enhancement':
      return (
        agent.alive &&
        STAT_KEYS.some((k) => agent.stats[k] < agentStatCap(agent, statCaps))
      );
    default:
      return false;
  }
}

/** 是否可執行探索（一次耗盡 SP）。 */
export function canExplore(agent: Agent): boolean {
  if (!agent.alive) return false;
  if (agent.mental_state === 'broken' || agent.mental_state === 'paranoid') {
    return false;
  }
  if (agent.rested_today) return false;
  if ((agent.sp ?? 0) <= 0) return false;
  return canDoAction(agent, 'explore');
}

/** 與後端 `Agent::can_do_action` 對齊。 */
export function canDoAction(agent: Agent, action: PlayerAction): boolean {
  if (!agent.alive) return false;
  if (
    agent.mental_state === 'broken' ||
    agent.mental_state === 'paranoid'
  ) {
    return false;
  }
  if (action === 'explore') return true;

  if (agent.is_protagonist) {
    return PROTAGONIST_WORK_ACTIONS.includes(action);
  }

  const line = agent.job?.line ?? agent.job?.kind ?? null;
  if (line === null) {
    return false;
  }
  if (agent.work_actions?.length) {
    return agent.work_actions.includes(action);
  }
  return false;
}

export function allowedActions(agent: Agent): PlayerAction[] {
  const all: PlayerAction[] = [
    'gather',
    'chop_wood',
    'build',
    'explore',
    'mine',
    'draw_water',
    'herbalism',
  ];
  return all.filter((a) => canDoAction(agent, a));
}

/** 人物卡左側：職業對口工作（僅一項）。 */
export function cardWorkActions(agent: Agent): PlayerAction[] {
  if (agent.mental_state === 'broken' || agent.mental_state === 'paranoid') {
    return [];
  }
  if (agent.work_actions?.length) {
    return agent.work_actions.filter((a) => canDoAction(agent, a));
  }
  if (agent.is_protagonist) {
    return PROTAGONIST_WORK_ACTIONS.filter((a) => canDoAction(agent, a));
  }
  return [];
}

/** 探索：全員常駐（偏執／崩潰除外）；對口已是探索的職業不重複顯示。 */
export function cardGlobalActions(agent: Agent): PlayerAction[] {
  if (!agent.alive) return [];
  if (agent.mental_state === 'broken' || agent.mental_state === 'paranoid') {
    return [];
  }
  if (cardWorkActions(agent).includes('explore')) return [];
  return ['explore'];
}

/** 智能執行：依職業自動選對口工作；無職業則探索。工滿時學徒改探索。 */
export function autoExecuteAction(
  agent: Agent,
  ctx?: AutoExecuteContext,
): PlayerAction | null {
  if (!agent.alive) return null;

  if (agent.mental_state === 'broken' || agent.mental_state === 'paranoid') {
    return null;
  }

  if (agent.rested_today) return null;

  const line = agent.job?.line ?? agent.job?.kind ?? null;
  if (line === null && !agent.is_protagonist) {
    return canExplore(agent) ? 'explore' : null;
  }

  if ((agent.sp ?? 0) <= 0) return null;

  const cp = agent.counterpart_action;
  if (cp && canDoAction(agent, cp)) {
    if (
      cp === 'build' &&
      ctx &&
      ctx.fortCurrent >= ctx.fortMax &&
      canExplore(agent)
    ) {
      return 'explore';
    }
    if (cp === 'build' && ctx && ctx.fortCurrent >= ctx.fortMax) {
      return null;
    }
    return cp;
  }

  const works = cardWorkActions(agent);
  if (works.length) return works[0];

  return canExplore(agent) ? 'explore' : null;
}

export function canAutoExecute(agent: Agent, ctx?: AutoExecuteContext): boolean {
  return autoExecuteAction(agent, ctx) !== null;
}

/** 自動執行佇列：每人一次指令（後端會耗盡 SP）；有職業做對口工作，無職業則探索。 */
export function buildExecuteAllTasks(
  agents: Agent[],
  ctx?: AutoExecuteContext,
): { id: string; action: PlayerAction }[] {
  const tasks: { id: string; action: PlayerAction }[] = [];
  for (const a of agents) {
    const action = autoExecuteAction(a, ctx);
    if (!action) continue;
    tasks.push({ id: a.id, action });
  }
  return tasks;
}

const DEFAULT_STATS: Stats = { str: 10, agi: 10, wis: 10, sta: 10, luk: 10 };

export function actionLabelFor(agent: Agent, action: PlayerAction): string {
  return agent.action_labels?.[action] ?? ACTION_LABEL[action];
}

/** 兼容舊 API（profession 字串）與新 API（job 物件）。 */
export function normalizeAgent(raw: Record<string, unknown>): Agent {
  const legacyProfession = raw['profession'] as string | undefined;
  const jobRaw = raw['job'] as ProfessionSlot | undefined;
  const job = normalizeJobSlot(jobRaw, legacyProfession ?? null);

  const mental =
    (raw['mental'] as number | undefined) ??
    (raw['mental_stability'] as number | undefined) ??
    100;

  const id = String(raw['id'] ?? '');
  const isProtagonist =
    Boolean(raw['is_protagonist']) || id === 'player';

  return {
    id,
    name: String(raw['name'] ?? '未知'),
    gender: (raw['gender'] as Gender | undefined) ?? 'male',
    job,
    work_actions: raw['work_actions'] as PlayerAction[] | undefined,
    counterpart_action: raw['counterpart_action'] as PlayerAction | undefined,
    action_labels: raw['action_labels'] as
      | Partial<Record<PlayerAction, string>>
      | undefined,
    job_display: raw['job_display'] as string | undefined,
    is_protagonist: isProtagonist,
    stats: (raw['stats'] as Stats | undefined) ?? { ...DEFAULT_STATS },
    max_stats: (raw['max_stats'] as Stats | undefined) ??
      (raw['stats'] as Stats | undefined) ?? { ...DEFAULT_STATS },
    loop_count: Number(raw['loop_count'] ?? 0),
    hp: Number(raw['hp'] ?? 0),
    max_hp: Number(raw['max_hp'] ?? 100),
    sp: Number(raw['sp'] ?? raw['sp_max'] ?? 5),
    sp_max: Number(raw['sp_max'] ?? 5),
    mental,
    stress: Number(raw['stress'] ?? Math.max(0, 100 - mental)),
    mental_state: (raw['mental_state'] as MentalState | undefined) ?? 'stable',
    days_starving: Number(raw['days_starving'] ?? 0),
    days_thirsty: Number(raw['days_thirsty'] ?? 0),
    alive: Boolean(raw['alive'] ?? true),
    persona_seed: String(raw['persona_seed'] ?? ''),
    soul_digest: String(raw['soul_digest'] ?? ''),
    worked_today: Boolean(raw['worked_today'] ?? false),
    rested_today: Boolean(raw['rested_today'] ?? false),
    heals_used_today: Number(raw['heals_used_today'] ?? 0),
    work_output_preview: normalizeWorkOutputPreview(raw['work_output_preview']),
  };
}

export function normalizeResources(raw: Record<string, unknown>): Resources {
  const fortRaw = raw['fortification'];
  const fortification: Fortification =
    typeof fortRaw === 'number'
      ? { current: fortRaw, max: 200 }
      : (fortRaw as Fortification | undefined) ?? { current: 0, max: 200 };

  return {
    food: floorAmt(Number(raw['food'] ?? 0)),
    water: floorAmt(Number(raw['water'] ?? 0)),
    wood: floorAmt(Number(raw['wood'] ?? 0)),
    stone: floorAmt(Number(raw['stone'] ?? 0) + Number(raw['ore'] ?? 0)),
    fortification: {
      current: floorAmt(fortification.current),
      max: floorAmt(fortification.max),
      level: Number(fortification.level ?? 0),
    },
  };
}

function normalizePassiveRates(raw?: Record<string, unknown>): PassiveRates {
  const r = raw ?? {};
  return {
    food: floorAmt(Number(r['food'] ?? 0)),
    water: floorAmt(Number(r['water'] ?? 0)),
    wood: floorAmt(Number(r['wood'] ?? 0)),
    stone: floorAmt(Number(r['stone'] ?? r['ore'] ?? 0)),
  };
}

function normalizeFacilityCosts(raw: unknown): FacilityCosts {
  const r = (raw ?? {}) as Record<string, unknown>;
  const pick = (key: FacilityKind): BuildCost => {
    const c = r[key] as Record<string, unknown> | undefined;
    return {
      wood: Number(c?.['wood'] ?? DEFAULT_FACILITY_COSTS[key].wood),
      stone: Number(c?.['stone'] ?? DEFAULT_FACILITY_COSTS[key].stone),
    };
  };
  return {
    reservoir: pick('reservoir'),
    mine_shaft: pick('mine_shaft'),
    sawmill: pick('sawmill'),
    farm: pick('farm'),
    greenhouse: pick('greenhouse'),
    food_boost: pick('food_boost'),
    water_boost: pick('water_boost'),
    wood_boost: pick('wood_boost'),
    stone_boost: pick('stone_boost'),
    herb_boost: pick('herb_boost'),
  };
}

function normalizeShopCosts(raw: unknown): ShopCosts {
  const r = (raw ?? {}) as Record<string, unknown>;
  const pick = (key: ShopItemKind): ShopCost => {
    const c = r[key] as Record<string, unknown> | undefined;
    return {
      food: floorAmt(Number(c?.['food'] ?? DEFAULT_SHOP_COSTS[key].food)),
      water: floorAmt(Number(c?.['water'] ?? DEFAULT_SHOP_COSTS[key].water)),
      wood: floorAmt(Number(c?.['wood'] ?? DEFAULT_SHOP_COSTS[key].wood)),
      stone: floorAmt(Number(c?.['stone'] ?? DEFAULT_SHOP_COSTS[key].stone)),
      herbs: floorAmt(Number(c?.['herbs'] ?? DEFAULT_SHOP_COSTS[key].herbs)),
    };
  };
  return {
    meditation_orb: pick('meditation_orb'),
    recovery_orb: pick('recovery_orb'),
    stability_orb: pick('stability_orb'),
    str_crystal: pick('str_crystal'),
    agi_crystal: pick('agi_crystal'),
    wis_crystal: pick('wis_crystal'),
    sta_crystal: pick('sta_crystal'),
    luk_crystal: pick('luk_crystal'),
  };
}

function normalizeCampUpgrades(raw: unknown): CampUpgrades {
  const r = (raw ?? {}) as Record<string, unknown>;
  return {
    meditation_orbs: Number(r['meditation_orbs'] ?? 0),
    recovery_orbs: Number(r['recovery_orbs'] ?? 0),
    stability_orbs: Number(r['stability_orbs'] ?? 0),
    str_crystals: Number(r['str_crystals'] ?? 0),
    agi_crystals: Number(r['agi_crystals'] ?? 0),
    wis_crystals: Number(r['wis_crystals'] ?? 0),
    sta_crystals: Number(r['sta_crystals'] ?? 0),
    luk_crystals: Number(r['luk_crystals'] ?? 0),
  };
}

function normalizeFacilityBuildable(raw: unknown): FacilityBuildable {
  const r = (raw ?? {}) as Record<string, unknown>;
  const pick = (key: FacilityKind, fallback: boolean): boolean =>
    r[key] !== undefined ? Boolean(r[key]) : fallback;
  return {
    reservoir: pick('reservoir', false),
    mine_shaft: pick('mine_shaft', false),
    sawmill: pick('sawmill', true),
    farm: pick('farm', true),
    greenhouse: pick('greenhouse', true),
    food_boost: pick('food_boost', true),
    water_boost: pick('water_boost', true),
    wood_boost: pick('wood_boost', true),
    stone_boost: pick('stone_boost', true),
    herb_boost: pick('herb_boost', true),
  };
}

function normalizeResourcePassiveLine(raw: unknown): ResourcePassiveLine {
  const r = (raw ?? {}) as Record<string, unknown>;
  return {
    facility: floorAmt(Number(r['facility'] ?? 0)),
    direct: floorAmt(Number(r['direct'] ?? 0)),
    bonus_pct: floorAmt(Number(r['bonus_pct'] ?? 0)),
    boost_pct: floorAmt(Number(r['boost_pct'] ?? 0)),
    total: floorAmt(Number(r['total'] ?? 0)),
    profession: (r['profession'] as string | null | undefined) ?? null,
  };
}

function normalizePassiveBreakdown(raw: unknown): PassiveBreakdown {
  const r = (raw ?? {}) as Record<string, unknown>;
  return {
    food: normalizeResourcePassiveLine(r['food']),
    water: normalizeResourcePassiveLine(r['water']),
    wood: normalizeResourcePassiveLine(r['wood']),
    stone: normalizeResourcePassiveLine(r['stone']),
    herbs: normalizeResourcePassiveLine(r['herbs']),
  };
}

function normalizeProfessionRules(raw: unknown): ProfessionRules {
  const r = (raw ?? {}) as Record<string, unknown>;
  return {
    spawnNone: Number(r['spawnNone'] ?? DEFAULT_PROFESSION_RULES.spawnNone),
    spawnTier0: Number(r['spawnTier0'] ?? DEFAULT_PROFESSION_RULES.spawnTier0),
    spawnTierHigh: Number(
      r['spawnTierHigh'] ?? DEFAULT_PROFESSION_RULES.spawnTierHigh,
    ),
    selfDiscoverChance: Number(
      r['selfDiscoverChance'] ?? DEFAULT_PROFESSION_RULES.selfDiscoverChance,
    ),
    jobDiscoveryChance: Number(r['jobDiscoveryChance'] ?? 0),
    gradeUpChancePerTier: Number(
      r['gradeUpChancePerTier'] ??
        r['gradeUpChance'] ??
        DEFAULT_PROFESSION_RULES.gradeUpChancePerTier,
    ),
    tierUpChancePerTier: Number(
      r['tierUpChancePerTier'] ??
        DEFAULT_PROFESSION_RULES.tierUpChancePerTier,
    ),
    gradeUpChance: Number(
      r['gradeUpChancePerTier'] ??
        r['gradeUpChance'] ??
        DEFAULT_PROFESSION_RULES.gradeUpChance,
    ),
    promoteChance: Number(
      r['promoteChance'] ??
        r['gradeUpChancePerTier'] ??
        r['gradeUpChance'] ??
        DEFAULT_PROFESSION_RULES.promoteChance,
    ),
    tierBaseChance: Number(
      r['tierBaseChance'] ?? DEFAULT_PROFESSION_RULES.tierBaseChance,
    ),
    tierChancePer10Actions: Number(
      r['tierChancePer10Actions'] ??
        DEFAULT_PROFESSION_RULES.tierChancePer10Actions,
    ),
    tierPityCount: Number(
      r['tierPityCount'] ?? DEFAULT_PROFESSION_RULES.tierPityCount,
    ),
    tierPityCounts: Array.isArray(r['tierPityCounts'])
      ? (r['tierPityCounts'] as unknown[]).map((n) => Number(n))
      : DEFAULT_PROFESSION_RULES.tierPityCounts,
    gradePityCounts: Array.isArray(r['gradePityCounts'])
      ? (r['gradePityCounts'] as unknown[]).map((n) => Number(n))
      : DEFAULT_PROFESSION_RULES.gradePityCounts,
    maxTier: Number(r['maxTier'] ?? DEFAULT_PROFESSION_RULES.maxTier),
    protagonistMaxGrade: Number(
      r['protagonistMaxGrade'] ?? DEFAULT_PROFESSION_RULES.protagonistMaxGrade,
    ),
  };
}

export function normalizeSnapshot(raw: Snapshot & Record<string, unknown>): Snapshot {
  const agentsRaw = (raw.agents ?? []) as unknown as Record<string, unknown>[];
  return {
    ...raw,
    agents: agentsRaw.map(normalizeAgent),
    resources: normalizeResources(
      (raw.resources ?? {}) as unknown as Record<string, unknown>,
    ),
    inventory: (() => {
      const inv = raw.inventory ?? {
        herbs: 0,
        hp_potions: 0,
        sp_potions: 0,
        enhancement_potions: 0,
        stability_potions: 0,
        revival_items: 0,
      };
      return {
        ...inv,
        herbs: floorAmt(Number((inv as Inventory).herbs ?? 0)),
      };
    })(),
    facilities: {
      farms: Number((raw.facilities as Facilities | undefined)?.farms ?? 0),
      reservoirs: Number((raw.facilities as Facilities | undefined)?.reservoirs ?? 0),
      sawmills: Number((raw.facilities as Facilities | undefined)?.sawmills ?? 0),
      greenhouses: Number((raw.facilities as Facilities | undefined)?.greenhouses ?? 0),
      food_boosts: Number((raw.facilities as Facilities | undefined)?.food_boosts ?? 0),
      water_boosts: Number((raw.facilities as Facilities | undefined)?.water_boosts ?? 0),
      wood_boosts: Number((raw.facilities as Facilities | undefined)?.wood_boosts ?? 0),
      stone_boosts: Number((raw.facilities as Facilities | undefined)?.stone_boosts ?? 0),
      herb_boosts: Number((raw.facilities as Facilities | undefined)?.herb_boosts ?? 0),
    },
    campUpgrades: normalizeCampUpgrades(raw['campUpgrades']),
    mineShafts: raw.mineShafts ?? [],
    exploration: raw.exploration ?? { rivers_unlocked: 0, mines_unlocked: 0 },
    passiveRates: normalizePassiveRates(
      raw.passiveRates as Record<string, unknown> | undefined,
    ),
    passiveBreakdown: normalizePassiveBreakdown(raw['passiveBreakdown']),
    dailyDelta: normalizePassiveRates(
      (raw.dailyDelta ?? raw.passiveRates) as Record<string, unknown> | undefined,
    ),
    dailyHerbDelta: floorAmt(Number(raw['dailyHerbDelta'] ?? 0)),
    herbHealCost: Number(raw['herbHealCost'] ?? 1),
    herbHealAmount: Number(raw['herbHealAmount'] ?? 25),
    facilityCosts: normalizeFacilityCosts(raw['facilityCosts']),
    facilityBuildable: normalizeFacilityBuildable(raw['facilityBuildable']),
    shopCosts: normalizeShopCosts(raw['shopCosts']),
    weather: (raw['weather'] as WeatherKind | undefined) ?? 'fog',
    professionRules: normalizeProfessionRules(raw['professionRules']),
    maxSurvivors: Number(raw['maxSurvivors'] ?? 36),
    statCap: Number(raw['statCap'] ?? DEFAULT_STAT_CAP),
    statCapsByTier: Array.isArray(raw['statCapsByTier'])
      ? (raw['statCapsByTier'] as number[]).map((n) => Math.floor(Number(n)))
      : [...DEFAULT_STAT_CAPS_BY_TIER],
  };
}
