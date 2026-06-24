import { HttpClient } from '@angular/common/http';
import { Injectable, computed, signal } from '@angular/core';
import {
  Agent,
  CampItem,
  ChatMessage,
  CommandResult,
  DayReport,
  DEFAULT_PROFESSION_RULES,
  Facilities,
  FacilityBuildable,
  FacilityCosts,
  FacilityKind,
  WeatherKind,
  LifeSkillsView,
  MineShaft,
  normalizeSnapshot,
  campItemCount,
  canExplore,
  isMedicalHealer,
  PassiveBreakdown,
  PlayerAction,
  ProfessionRules,
  PROTAGONIST_ID,
  Resources,
  Snapshot,
} from './models';

@Injectable({ providedIn: 'root' })
export class GameService {
  readonly day = signal(1);
  readonly totalDays = signal(365);
  readonly loopIndex = signal(0);
  readonly maxSurvivors = signal(16);
  readonly agents = signal<Agent[]>([]);
  readonly resources = signal<Resources>({
    food: 0,
    water: 0,
    wood: 0,
    stone: 0,
    fortification: { current: 0, max: 200 },
  });
  readonly passiveRates = signal({ food: 0, water: 0, wood: 0, stone: 0 });
  readonly passiveBreakdown = signal<PassiveBreakdown>({
    food: { facility: 0, direct: 0, bonus_pct: 0, total: 0 },
    water: { facility: 0, direct: 0, bonus_pct: 0, total: 0 },
    wood: { facility: 0, direct: 0, bonus_pct: 0, total: 0 },
    stone: { facility: 0, direct: 0, bonus_pct: 0, total: 0 },
    herbs: { facility: 0, direct: 0, bonus_pct: 0, total: 0 },
    tcm: { clinics: 0, doctors: 0, daily_slots: 0, herb_per_hp: 1, enabled: false },
  });
  readonly dailyDelta = signal({ food: 0, water: 0, wood: 0, stone: 0 });
  readonly dailyHerbDelta = signal(0);
  readonly facilityCosts = signal<FacilityCosts>({
    reservoir: { wood: 12, stone: 3 },
    mine_shaft: { wood: 6, stone: 9 },
    sawmill: { wood: 15, stone: 0 },
    farm: { wood: 10, stone: 5 },
    greenhouse: { wood: 10, stone: 5 },
    tcm_clinic: { wood: 8, stone: 7 },
  });
  readonly facilityBuildable = signal<FacilityBuildable>({
    reservoir: false,
    mine_shaft: false,
    sawmill: true,
    farm: true,
    greenhouse: true,
    tcm_clinic: true,
  });
  readonly weather = signal<WeatherKind>('fog');
  readonly professionRules = signal<ProfessionRules>({ ...DEFAULT_PROFESSION_RULES });
  readonly detailAgentId = signal<string | null>(null);
  readonly detailAgent = computed(() => {
    const id = this.detailAgentId();
    if (!id) return null;
    return this.agents().find((a) => a.id === id) ?? null;
  });
  /** 倖存者名冊（不含主角）。 */
  readonly companions = computed(() =>
    this.agents().filter((a) => !a.is_protagonist),
  );
  readonly protagonistAgent = computed(() =>
    this.agents().find(
      (a) => a.is_protagonist || a.id === PROTAGONIST_ID,
    ),
  );
  readonly exploration = signal({ rivers_unlocked: 0, mines_unlocked: 0 });
  readonly inventory = signal({
    herbs: 0,
    hp_potions: 0,
    sp_potions: 0,
    enhancement_potions: 0,
    stability_potions: 0,
    revival_items: 0,
  });
  readonly facilities = signal<Facilities>({
    farms: 0,
    reservoirs: 0,
    sawmills: 0,
    greenhouses: 0,
    tcm_clinics: 0,
  });
  readonly mineShafts = signal<MineShaft[]>([]);
  readonly lifeSkills = signal<LifeSkillsView>({
    medicalUpgrade: 0,
    medicalMax: 0,
    medicalEffective: 0,
  });
  readonly omens = signal<string[]>([]);
  readonly messages = signal<ChatMessage[]>([]);
  readonly connected = signal(false);
  /** 推進一天處理中（等 day:report 回來才可再按）。 */
  readonly tickInProgress = signal(false);
  /** 主角陣亡，本局結束。 */
  readonly gameOver = signal(false);
  /** 點選道具後，等待選擇使用對象（左側人物卡或 modal）。 */
  readonly pendingItemUse = signal<CampItem | null>(null);
  /** 點選治療後，等待選擇受傷夥伴（左側人物卡）。 */
  readonly pendingHealDoctorId = signal<string | null>(null);
  readonly pendingHealDoctor = computed(() => {
    const id = this.pendingHealDoctorId();
    return id ? this.agents().find((a) => a.id === id) : undefined;
  });

  private ws?: WebSocket;
  private reconnectTimer?: ReturnType<typeof setTimeout>;
  private reconnectDelayMs = 3000;
  private pollTimer?: ReturnType<typeof setInterval>;
  private apiErrorShown = false;

  constructor(private http: HttpClient) {}

  get cycle(): number {
    return Math.floor((this.day() - 1) / 28) + 1;
  }

  connect(): void {
    this.refreshState();
    this.openWebSocket();
    if (!this.pollTimer) {
      this.pollTimer = setInterval(() => {
        if (!this.connected()) this.refreshState();
      }, 5000);
    }
  }

  private openWebSocket(): void {
    if (this.ws?.readyState === WebSocket.OPEN) return;
    this.ws?.close();

    const proto = location.protocol === 'https:' ? 'wss' : 'ws';
    const ws = new WebSocket(`${proto}://${location.host}/ws`);
    this.ws = ws;

    ws.onopen = () => {
      this.connected.set(true);
      this.reconnectDelayMs = 3000;
      if (this.reconnectTimer) {
        clearTimeout(this.reconnectTimer);
        this.reconnectTimer = undefined;
      }
    };
    ws.onclose = () => {
      this.connected.set(false);
      if (!this.reconnectTimer) {
        const delay = this.reconnectDelayMs;
        this.reconnectDelayMs = Math.min(this.reconnectDelayMs * 2, 30000);
        this.reconnectTimer = setTimeout(() => {
          this.reconnectTimer = undefined;
          this.openWebSocket();
        }, delay);
      }
    };
    ws.onerror = () => ws.close();
    ws.onmessage = (ev) => this.onMessage(ev.data);
  }

  private onMessage(raw: string): void {
    try {
      const msg = JSON.parse(raw) as { type: string; data: any };
      switch (msg.type) {
        case 'snapshot':
          this.applySnapshot(msg.data as Snapshot);
          break;
        case 'day:report':
          this.tickInProgress.set(false);
          this.applyReport(msg.data as DayReport);
          this.refreshState();
          break;
        case 'chat:message':
          this.messages.update((arr) => [...arr, msg.data as ChatMessage]);
          break;
        case 'chat:start':
          this.messages.update((arr) => [
            ...arr,
            { id: msg.data.id, name: msg.data.name, text: '', streaming: true },
          ]);
          break;
        case 'chat:token':
          this.messages.update((arr) =>
            arr.map((m) =>
              m.id === msg.data.id ? { ...m, text: m.text + msg.data.token } : m,
            ),
          );
          break;
        case 'chat:end':
          this.messages.update((arr) =>
            arr.map((m) =>
              m.id === msg.data.id ? { ...m, streaming: false } : m,
            ),
          );
          break;
        case 'command:result':
          this.applyCommandResult(msg.data as CommandResult);
          break;
      }
    } catch {
      /* ignore */
    }
  }

  private applySnapshot(s: Snapshot): void {
    const snap = normalizeSnapshot(s as Snapshot & Record<string, unknown>);
    this.day.set(snap.currentDay);
    this.totalDays.set(snap.totalDays);
    this.loopIndex.set(snap.loopIndex);
    if (snap.gameOver != null) this.gameOver.set(snap.gameOver);
    if (snap.maxSurvivors != null) this.maxSurvivors.set(snap.maxSurvivors);
    this.agents.set(snap.agents);
    this.resources.set(snap.resources);
    this.omens.set(snap.omens);
    if (snap.passiveRates) this.passiveRates.set(snap.passiveRates);
    if (snap.passiveBreakdown) this.passiveBreakdown.set(snap.passiveBreakdown);
    if (snap.dailyDelta) this.dailyDelta.set(snap.dailyDelta);
    if (snap.dailyHerbDelta != null) this.dailyHerbDelta.set(snap.dailyHerbDelta);
    if (snap.facilityCosts) this.facilityCosts.set(snap.facilityCosts);
    if (snap.facilityBuildable) this.facilityBuildable.set(snap.facilityBuildable);
    if (snap.weather) this.weather.set(snap.weather);
    if (snap.professionRules) this.professionRules.set(snap.professionRules);
    if (snap.exploration) this.exploration.set(snap.exploration);
    if (snap.inventory) this.inventory.set(snap.inventory);
    if (snap.facilities) this.facilities.set(snap.facilities);
    if (snap.mineShafts) this.mineShafts.set(snap.mineShafts);
    if (snap.lifeSkills) this.lifeSkills.set(snap.lifeSkills);
  }

  private applyReport(r: DayReport): void {
    this.omens.set(r.omens);
    const batch: ChatMessage[] = [];

    if (r.disaster_effects?.length) {
      const kind = r.volcano ? 'volcano' : 'disaster';
      for (const line of r.disaster_effects) {
        batch.push({ name: '', text: line, banner: kind });
      }
    } else if (r.volcano) {
      batch.push({
        name: '',
        text: `🌋🌋🌋 第 ${r.day} 天　終焉火山爆發！本局結束 🌋🌋🌋`,
        banner: 'volcano',
      });
    }

    if (r.game_over) {
      this.gameOver.set(true);
      batch.push({
        name: '',
        text: '💀 主角陣亡。遊戲結束——若有復活道具，可復活主角繼續。',
        banner: 'disaster',
      });
    }

    const dayLines: string[] = [];
    if (r.events?.length) dayLines.push(...r.events);
    if (dayLines.length) {
      batch.push({
        name: `[Day ${r.day}]`,
        text: dayLines.join('\n'),
        banner: 'day',
      });
    }

    if (batch.length) {
      this.messages.update((arr) => [...arr, ...batch]);
    }
  }

  private applyCommandResult(r: CommandResult): void {
    const label = r.ok ? '行動' : '行動失敗';
    const lines =
      r.log_lines && r.log_lines.length > 0 ? r.log_lines : [r.message];
    this.messages.update((arr) => [
      ...arr,
      ...lines.map((text) => ({ name: label, text })),
    ]);
    if (r.recruited) {
      this.messages.update((arr) => [
        ...arr,
        { name: '徵召', text: `新夥伴加入：${r.recruited!.name}` },
      ]);
    }
  }

  refreshState(): void {
    this.http.get<Snapshot>('/api/state').subscribe({
      next: (s) => {
        this.apiErrorShown = false;
        this.applySnapshot(s);
      },
      error: () => {
        if (this.apiErrorShown) return;
        this.apiErrorShown = true;
        this.messages.update((arr) => [
          ...arr,
          {
            name: '系統',
            text: '無法連到後端 API。請確認 Rust 後端在跑（./run.sh 會一併啟動）。',
          },
        ]);
      },
    });
  }

  tick(): void {
    if (this.tickInProgress() || this.gameOver()) return;
    this.tickInProgress.set(true);
    this.http.post<{ ok: boolean }>('/api/tick', {}).subscribe({
      error: () => this.tickInProgress.set(false),
    });
  }

  newGame(seed: number): void {
    this.tickInProgress.set(false);
    this.gameOver.set(false);
    this.http.post<Snapshot>('/api/new', { seed }).subscribe((s) => {
      this.messages.set([]);
      this.applySnapshot(s);
    });
  }

  talk(agentId: string, prompt: string): void {
    this.http.post('/api/talk', { agentId, prompt }).subscribe();
  }

  exile(agentId: string): void {
    if (this.gameOver()) return;
    this.http.post<CommandResult>('/api/exile', { agentId }).subscribe();
  }

  command(agentId: string, action: PlayerAction): void {
    if (this.gameOver()) return;
    this.http.post<CommandResult>('/api/command', { agentId, action }).subscribe();
  }

  canExploreAll(): boolean {
    return this.companions().some((a) => canExplore(a));
  }

  exploreAll(): void {
    if (this.gameOver()) return;
    const ids = this.companions().filter((a) => canExplore(a)).map((a) => a.id);
    if (!ids.length) {
      alert('沒有可探索的夥伴（需存活、有 SP、未休整、非崩潰）。');
      return;
    }
    this.commandSequence(ids, 'explore');
  }

  private commandSequence(agentIds: string[], action: PlayerAction, index = 0): void {
    if (index >= agentIds.length) return;
    this.http
      .post<CommandResult>('/api/command', { agentId: agentIds[index], action })
      .subscribe({
        next: () => this.commandSequence(agentIds, action, index + 1),
        error: () => this.commandSequence(agentIds, action, index + 1),
      });
  }

  healTargets(doctorId: string): Agent[] {
    return this.agents().filter(
      (a) => a.alive && a.hp < a.max_hp && a.id !== doctorId,
    );
  }

  canStartHeal(doctorId: string): boolean {
    const doc = this.agents().find((a) => a.id === doctorId);
    if (!doc?.alive || !isMedicalHealer(doc)) return false;
    if ((doc.heals_used_today ?? 0) >= 1) return false;
    return this.healTargets(doctorId).length > 0;
  }

  startHeal(doctorId: string): void {
    if (this.gameOver()) return;
    if (!this.canStartHeal(doctorId)) return;
    if (this.pendingHealDoctorId() === doctorId) {
      this.pendingHealDoctorId.set(null);
      return;
    }
    this.cancelItemUse();
    this.pendingHealDoctorId.set(doctorId);
  }

  cancelHeal(): void {
    this.pendingHealDoctorId.set(null);
  }

  applyHealTo(targetId: string): void {
    const doctorId = this.pendingHealDoctorId();
    if (!doctorId) return;
    this.pendingHealDoctorId.set(null);
    this.heal(doctorId, targetId);
  }

  heal(doctorId: string, targetId: string): void {
    if (this.gameOver()) return;
    this.http.post<CommandResult>('/api/heal', { doctorId, targetId }).subscribe();
  }

  buildFacility(facility: FacilityKind): void {
    if (this.gameOver()) return;
    const p = this.protagonist();
    if (!p) {
      alert('找不到主角。');
      return;
    }
    this.http
      .post<CommandResult>('/api/build-facility', { agentId: p.id, facility })
      .subscribe();
  }

  protagonistDead(): boolean {
    const p = this.protagonist();
    return !!p && !p.alive;
  }

  canReviveProtagonist(): boolean {
    return (
      this.gameOver() &&
      this.protagonistDead() &&
      campItemCount(this.inventory(), 'revival') > 0
    );
  }

  reviveProtagonist(): void {
    const p = this.protagonist();
    if (!p || !this.canReviveProtagonist()) return;
    this.http
      .post<CommandResult>('/api/use-item', { item: 'revival', targetId: p.id })
      .subscribe({
        next: (r) => {
          if (r.ok) {
            this.gameOver.set(false);
            this.refreshState();
          }
        },
      });
  }

  protagonist(): Agent | undefined {
    return this.agents().find(
      (a) => a.is_protagonist || a.id === PROTAGONIST_ID,
    );
  }

  itemTargets(item: CampItem): Agent[] {
    const agents = this.agents();
    if (item === 'revival') return agents.filter((a) => !a.alive);
    return agents.filter((a) => a.alive);
  }

  startItemUse(item: CampItem): void {
    if (this.gameOver() && item !== 'revival') return;
    if (!campItemCount(this.inventory(), item)) return;

    if (this.pendingItemUse() === item) {
      this.pendingItemUse.set(null);
      return;
    }
    this.cancelHeal();

    const targets = this.itemTargets(item);
    if (!targets.length) {
      alert(item === 'revival' ? '沒有陣亡者。' : '沒有可用的對象。');
      return;
    }
    this.pendingItemUse.set(item);
  }

  cancelItemUse(): void {
    this.pendingItemUse.set(null);
  }

  applyItemTo(agentId: string): void {
    const item = this.pendingItemUse();
    if (!item) return;
    this.pendingItemUse.set(null);
    this.http
      .post<CommandResult>('/api/use-item', { item, targetId: agentId })
      .subscribe({ next: () => this.refreshState() });
  }

  useItem(item: CampItem, targetId?: string): void {
    this.http
      .post<CommandResult>('/api/use-item', { item, targetId })
      .subscribe({ next: () => this.refreshState() });
  }

  upgradeMedical(): void {
    if (this.gameOver()) return;
    this.http.post<CommandResult>('/api/life-skill/upgrade', {}).subscribe();
  }

  openAgentDetail(agentId: string): void {
    this.detailAgentId.set(agentId);
  }

  closeAgentDetail(): void {
    this.detailAgentId.set(null);
  }
}
