// 前後端共用契約（對應 docs/03_api_schema.md、docs/05_stats_economy.md）。

export const PROTAGONIST_ID = 'player';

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
  /** @deprecated 舊欄位 */
  kind?: BaseLine | null;
}

export interface Agent {
  id: string;
  name: string;
  gender: Gender;
  job: ProfessionSlot;
  /** 後端計算：依 0～5 階解鎖 3～6 項工作（不含探索／休整）。 */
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
}

export interface Fortification {
  current: number;
  max: number;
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
  tcm_clinics: number;
}

export interface MineShaft {
  id: string;
}

export interface ExplorationState {
  rivers_unlocked: number;
  mines_unlocked: number;
}

export interface LifeSkillsView {
  medicalUpgrade: number;
  medicalMax: number;
  medicalEffective: number;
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
  total: number;
  profession?: string | null;
}

export interface TcmPassiveLine {
  clinics: number;
  doctors: number;
  daily_slots: number;
  herb_per_hp: number;
  enabled: boolean;
}

export interface PassiveBreakdown {
  food: ResourcePassiveLine;
  water: ResourcePassiveLine;
  wood: ResourcePassiveLine;
  stone: ResourcePassiveLine;
  herbs: ResourcePassiveLine;
  tcm: TcmPassiveLine;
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
  jobDiscoveryChance: number;
  promoteChance: number;
  tierBaseChance: number;
  tierChancePer10Actions: number;
  tierPityCount: number;
  maxTier: number;
  protagonistMaxGrade: number;
}

export const DEFAULT_PROFESSION_RULES: ProfessionRules = {
  jobDiscoveryChance: 0.01,
  promoteChance: 0.001,
  tierBaseChance: 0.0001,
  tierChancePer10Actions: 0.0001,
  tierPityCount: 500,
  maxTier: 5,
  protagonistMaxGrade: 4,
};

export interface Snapshot {
  currentDay: number;
  totalDays: number;
  loopIndex: number;
  gameOver?: boolean;
  livingCount: number;
  maxSurvivors?: number;
  resources: Resources;
  inventory?: Inventory;
  facilities?: Facilities;
  mineShafts?: MineShaft[];
  exploration?: ExplorationState;
  lifeSkills?: LifeSkillsView;
  passiveRates?: PassiveRates;
  passiveBreakdown?: PassiveBreakdown;
  dailyDelta?: DailyDelta;
  dailyHerbDelta?: number;
  facilityCosts?: FacilityCosts;
  facilityBuildable?: FacilityBuildable;
  weather?: WeatherKind;
  professionRules?: ProfessionRules;
  omens: string[];
  agents: Agent[];
}

export type PlayerAction =
  | 'gather'
  | 'hunt'
  | 'chop_wood'
  | 'build'
  | 'rest'
  | 'explore'
  | 'mine'
  | 'carry_water'
  | 'draw_water'
  | 'intel'
  | 'repair';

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
  | 'reservoir'
  | 'mine_shaft'
  | 'sawmill'
  | 'farm'
  | 'greenhouse'
  | 'tcm_clinic';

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
  hunt: '狩獵',
  chop_wood: '伐木',
  build: '建造',
  rest: '休整',
  explore: '探索',
  mine: '挖礦',
  carry_water: '採水',
  draw_water: '引水',
  intel: '情報',
  repair: '修繕',
};

export const FACILITY_LABEL: Record<FacilityKind, string> = {
  reservoir: '水庫',
  mine_shaft: '礦井',
  sawmill: '伐木機',
  farm: '農田',
  greenhouse: '培養間',
  tcm_clinic: '中醫診所',
};

export const FACILITY_KINDS: FacilityKind[] = [
  'reservoir',
  'mine_shaft',
  'sawmill',
  'farm',
  'greenhouse',
  'tcm_clinic',
];

export interface BuildCost {
  wood: number;
  stone: number;
}

export type FacilityCosts = Record<FacilityKind, BuildCost>;

export type FacilityBuildable = Record<FacilityKind, boolean>;

export const DEFAULT_BUILD_COST: BuildCost = { wood: 0, stone: 0 };

export const DEFAULT_FACILITY_COSTS: FacilityCosts = {
  reservoir: { wood: 12, stone: 3 },
  mine_shaft: { wood: 6, stone: 9 },
  sawmill: { wood: 15, stone: 0 },
  farm: { wood: 10, stone: 5 },
  greenhouse: { wood: 10, stone: 5 },
  tcm_clinic: { wood: 8, stone: 7 },
};

export interface CommandResult {
  ok: boolean;
  message: string;
  log_lines?: string[];
  recruited?: Agent;
  tier_up?: string;
  job_discovered?: string;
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

/** 舊版 13 職業 → 新體系 line / grade / branch */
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
  };
}

export function professionTitle(
  line: BaseLine,
  grade: number,
  branch: number,
): string {
  const g = grade;
  const b = branch;
  switch (line) {
    case 'farmer':
      if (g === 0) return '農民';
      if (g === 1) return ['獵人', '農師', '藥農'][b] ?? '農民';
      return ['神獵', '豐收使', '藥王'][b] ?? '農民';
    case 'lumberjack':
      if (g === 0) return '樵夫';
      if (g === 1) return b === 0 ? '木匠' : '守林人';
      return b === 0 ? '大匠' : '森守';
    case 'miner':
      if (g === 0) return '礦工';
      if (g === 1) return ['石匠', '地質師', '工頭'][b] ?? '礦工';
      return ['築基師', '地脈者', '礦山主'][b] ?? '礦工';
    case 'water':
      if (g === 0) return '担水人';
      if (g === 1) return ['引水师', '水夫', '尋泉人'][b] ?? '担水人';
      return ['泉誓者', '載泉使', '開渠者'][b] ?? '担水人';
    case 'wanderer':
      if (g === 0) return '流浪者';
      if (g === 1) return ['探險家', '博物學家', '斥候'][b] ?? '流浪者';
      return ['開拓者', '野外專家', '尋路者'][b] ?? '流浪者';
    case 'apprentice':
      if (g === 0) return '學徒';
      if (g === 1) return ['學者', '士兵', '工程學徒'][b] ?? '學徒';
      return ['賢者', '守城將', '築城師'][b] ?? '學徒';
    case 'medical':
      if (g === 0) return '药童';
      if (g === 1) return ['護工', '調劑師', '行脚医'][b] ?? '药童';
      return ['神職者', '藥聖', '華陀使'][b] ?? '药童';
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
  return `${Math.min(tier, 5)}階${protagonistTitle(grade)}`;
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

export function isMedicalHealer(agent: Agent): boolean {
  if (agent.is_protagonist) return true;
  const line = agent.job?.line ?? agent.job?.kind;
  return (
    line === 'medical' &&
    (agent.job.grade ?? 0) >= 2 &&
    (agent.job.branch ?? 0) === 0
  );
}

export function tierChanceAt(_count: number, rules: ProfessionRules): number {
  return rules.promoteChance;
}

export function formatPercent(rate: number): string {
  if (rate >= 0.01) return `${(rate * 100).toFixed(2)}%`;
  if (rate >= 0.0001) return `${(rate * 100).toFixed(4)}%`;
  return `${(rate * 100).toFixed(6)}%`;
}

export function nextTierLabel(tier: number, grade?: number): string {
  if (tier < 5) return `${tier + 1}階`;
  if ((grade ?? 0) < 2) return '升等';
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

/** 是否可執行探索（一次耗盡 SP）。 */
export function canExplore(agent: Agent): boolean {
  if (!agent.alive) return false;
  if (agent.mental_state === 'broken') return false;
  if (agent.rested_today) return false;
  if ((agent.sp ?? 0) <= 0) return false;
  return canDoAction(agent, 'explore');
}

/** 與後端 `Agent::can_do_action` 對齊。 */
export function canDoAction(agent: Agent, action: PlayerAction): boolean {
  if (!agent.alive) return false;
  if (agent.mental_state === 'broken') return action === 'rest';
  if (action === 'rest' || action === 'explore') return true;
  if (
    action === 'intel' &&
    (agent.mental_state === 'paranoid' || agent.mental_state === 'dementia')
  ) {
    return false;
  }

  if (agent.is_protagonist) {
    const work =
      agent.work_actions ??
      ([
        'gather',
        'hunt',
        'chop_wood',
        'build',
        'mine',
        'carry_water',
        'draw_water',
        'intel',
        'repair',
      ] as PlayerAction[]);
    return work.includes(action);
  }

  const line = agent.job?.line ?? agent.job?.kind ?? null;
  if (line === null) {
    return action === 'gather' || action === 'carry_water';
  }
  if (agent.work_actions?.length) {
    return agent.work_actions.includes(action);
  }
  return false;
}

export function allowedActions(agent: Agent): PlayerAction[] {
  const all: PlayerAction[] = [
    'gather',
    'hunt',
    'chop_wood',
    'build',
    'repair',
    'explore',
    'mine',
    'carry_water',
    'draw_water',
    'intel',
    'rest',
  ];
  return all.filter((a) => canDoAction(agent, a));
}

/** 人物卡左側工作按鈕（不含探索／休整；依 0～5 階 3～6 項）。 */
export function cardWorkActions(agent: Agent): PlayerAction[] {
  if (agent.work_actions?.length) {
    return agent.work_actions.filter((a) => canDoAction(agent, a));
  }
  const line = agent.job?.line ?? agent.job?.kind ?? null;
  if (line === null) {
    return (['gather', 'carry_water'] as PlayerAction[]).filter((a) =>
      canDoAction(agent, a),
    );
  }
  return [];
}

/** 探索／休整：全員常駐；崩潰僅休整。 */
export function cardGlobalActions(agent: Agent): PlayerAction[] {
  if (!agent.alive) return [];
  if (agent.mental_state === 'broken') return ['rest'];
  return ['explore', 'rest'];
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
    tcm_clinic: pick('tcm_clinic'),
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
    tcm_clinic: pick('tcm_clinic', true),
  };
}

function normalizeResourcePassiveLine(raw: unknown): ResourcePassiveLine {
  const r = (raw ?? {}) as Record<string, unknown>;
  return {
    facility: floorAmt(Number(r['facility'] ?? 0)),
    direct: floorAmt(Number(r['direct'] ?? 0)),
    bonus_pct: floorAmt(Number(r['bonus_pct'] ?? 0)),
    total: floorAmt(Number(r['total'] ?? 0)),
    profession: (r['profession'] as string | null | undefined) ?? null,
  };
}

function normalizePassiveBreakdown(raw: unknown): PassiveBreakdown {
  const r = (raw ?? {}) as Record<string, unknown>;
  const tcm = (r['tcm'] ?? {}) as Record<string, unknown>;
  return {
    food: normalizeResourcePassiveLine(r['food']),
    water: normalizeResourcePassiveLine(r['water']),
    wood: normalizeResourcePassiveLine(r['wood']),
    stone: normalizeResourcePassiveLine(r['stone']),
    herbs: normalizeResourcePassiveLine(r['herbs']),
    tcm: {
      clinics: Number(tcm['clinics'] ?? 0),
      doctors: Number(tcm['doctors'] ?? 0),
      daily_slots: Number(tcm['daily_slots'] ?? 0),
      herb_per_hp: Number(tcm['herb_per_hp'] ?? 1),
      enabled: Boolean(tcm['enabled']),
    },
  };
}

function normalizeProfessionRules(raw: unknown): ProfessionRules {
  const r = (raw ?? {}) as Record<string, unknown>;
  return {
    jobDiscoveryChance: Number(
      r['jobDiscoveryChance'] ?? DEFAULT_PROFESSION_RULES.jobDiscoveryChance,
    ),
    promoteChance: Number(
      r['promoteChance'] ?? DEFAULT_PROFESSION_RULES.promoteChance,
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
      tcm_clinics: Number(
        (raw.facilities as Facilities & { tcm_clinics?: number } | undefined)
          ?.tcm_clinics ?? 0,
      ),
    },
    mineShafts: raw.mineShafts ?? [],
    exploration: raw.exploration ?? { rivers_unlocked: 0, mines_unlocked: 0 },
    lifeSkills: raw.lifeSkills ?? {
      medicalUpgrade: 0,
      medicalMax: 0,
      medicalEffective: 0,
    },
    passiveRates: normalizePassiveRates(
      raw.passiveRates as Record<string, unknown> | undefined,
    ),
    passiveBreakdown: normalizePassiveBreakdown(raw['passiveBreakdown']),
    dailyDelta: normalizePassiveRates(
      (raw.dailyDelta ?? raw.passiveRates) as Record<string, unknown> | undefined,
    ),
    dailyHerbDelta: floorAmt(Number(raw['dailyHerbDelta'] ?? 0)),
    facilityCosts: normalizeFacilityCosts(raw['facilityCosts']),
    facilityBuildable: normalizeFacilityBuildable(raw['facilityBuildable']),
    weather: (raw['weather'] as WeatherKind | undefined) ?? 'fog',
    professionRules: normalizeProfessionRules(raw['professionRules']),
    maxSurvivors: Number(raw['maxSurvivors'] ?? 16),
  };
}
