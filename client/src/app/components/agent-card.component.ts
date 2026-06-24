import { Component, Input, OnChanges, inject, output } from '@angular/core';
import {
  Agent,
  GENDER_LABEL,
  ITEM_LABEL,
  MENTAL_LABEL,
  PlayerAction,
  actionLabelFor,
  cardGlobalActions,
  cardWorkActions,
  campItemCount,
  floorAmt,
  isMedicalHealer,
  jobDisplay,
} from '../models';
import { GameService } from '../game.service';

@Component({
  selector: 'app-agent-card',
  templateUrl: './agent-card.component.html',
  styleUrl: './agent-card.component.scss',
})
export class AgentCardComponent implements OnChanges {
  @Input({ required: true }) agent!: Agent;

  protected readonly game = inject(GameService);

  readonly exile = output<void>();
  readonly command = output<PlayerAction>();

  exileConfirm = false;

  protected readonly floorAmt = floorAmt;

  readonly statKeys = ['str', 'agi', 'wis', 'sta', 'luk'] as const;

  ngOnChanges(): void {
    this.exileConfirm = false;
  }

  get canExile(): boolean {
    return this.agent.alive && !this.agent.is_protagonist;
  }

  onExileClick(ev: Event): void {
    ev.stopPropagation();
    if (!this.exileConfirm) {
      this.exileConfirm = true;
      return;
    }
    this.exileConfirm = false;
    this.exile.emit();
  }

  get canHeal(): boolean {
    return isMedicalHealer(this.agent) && this.agent.alive;
  }

  get canStartHeal(): boolean {
    return this.game.canStartHeal(this.agent.id);
  }

  onHealClick(ev: Event): void {
    ev.stopPropagation();
    this.game.startHeal(this.agent.id);
  }

  get canUseHpPotion(): boolean {
    return (
      this.agent.alive &&
      this.agent.hp < this.agent.max_hp &&
      campItemCount(this.game.inventory(), 'hp_potion') > 0
    );
  }

  get canUseSpPotion(): boolean {
    return (
      this.agent.alive &&
      this.agent.sp < this.agent.sp_max &&
      campItemCount(this.game.inventory(), 'sp_potion') > 0
    );
  }

  onHpPotionClick(ev: Event): void {
    ev.stopPropagation();
    this.game.useItem('hp_potion', this.agent.id);
  }

  onSpPotionClick(ev: Event): void {
    ev.stopPropagation();
    this.game.useItem('sp_potion', this.agent.id);
  }

  get hasStabilityItem(): boolean {
    return campItemCount(this.game.inventory(), 'stability_potion') > 0;
  }

  get hasEnhancementItem(): boolean {
    return campItemCount(this.game.inventory(), 'enhancement') > 0;
  }

  get hasRevivalItem(): boolean {
    return campItemCount(this.game.inventory(), 'revival') > 0;
  }

  get showItemIcons(): boolean {
    return this.hasStabilityItem || this.hasEnhancementItem || this.hasRevivalItem;
  }

  get canUseStability(): boolean {
    return this.agent.alive && this.hasStabilityItem;
  }

  get canUseEnhancement(): boolean {
    return this.agent.alive && this.hasEnhancementItem;
  }

  get canUseRevival(): boolean {
    return !this.agent.alive && this.hasRevivalItem;
  }

  onStabilityClick(ev: Event): void {
    ev.stopPropagation();
    if (!this.canUseStability) return;
    this.game.useItem('stability_potion', this.agent.id);
  }

  onEnhancementClick(ev: Event): void {
    ev.stopPropagation();
    if (!this.canUseEnhancement) return;
    this.game.useItem('enhancement', this.agent.id);
  }

  onRevivalClick(ev: Event): void {
    ev.stopPropagation();
    if (!this.canUseRevival) return;
    this.game.useItem('revival', this.agent.id);
  }

  get workActions(): PlayerAction[] {
    return cardWorkActions(this.agent);
  }

  get globalActions(): PlayerAction[] {
    return cardGlobalActions(this.agent);
  }

  get isItemTarget(): boolean {
    const item = this.game.pendingItemUse();
    if (!item) return false;
    return this.game.itemTargets(item).some((a) => a.id === this.agent.id);
  }

  get isHealTarget(): boolean {
    const doctorId = this.game.pendingHealDoctorId();
    if (!doctorId) return false;
    return this.game.healTargets(doctorId).some((a) => a.id === this.agent.id);
  }

  get pendingItemLabel(): string {
    const item = this.game.pendingItemUse();
    return item ? ITEM_LABEL[item] : '';
  }

  pickForItem(): void {
    this.game.applyItemTo(this.agent.id);
  }

  pickForHeal(): void {
    this.game.applyHealTo(this.agent.id);
  }

  openDetail(ev: Event): void {
    ev.stopPropagation();
    this.game.openAgentDetail(this.agent.id);
  }

  get hpPct(): number {
    const max = this.agent.max_hp || 1;
    return Math.max(0, Math.round((this.agent.hp / max) * 100));
  }

  get spPct(): number {
    const max = this.agent.sp_max || 1;
    return Math.max(0, Math.round((this.agent.sp / max) * 100));
  }

  get jobLabel(): string {
    return jobDisplay(
      this.agent.job,
      this.agent.is_protagonist,
      this.agent.job_display,
    );
  }

  get genderLabel(): string {
    return GENDER_LABEL[this.agent.gender] ?? '?';
  }

  get mentalLabel(): string {
    return MENTAL_LABEL[this.agent.mental_state] ?? this.agent.mental_state;
  }

  get mentalClass(): string {
    return this.agent.mental_state;
  }

  actionLabel(action: PlayerAction): string {
    return actionLabelFor(this.agent, action);
  }

  doAction(action: PlayerAction): void {
    this.command.emit(action);
  }

  statShort(key: (typeof this.statKeys)[number]): string {
    const full: Record<string, string> = {
      str: '力',
      agi: '敏',
      wis: '智',
      sta: '體',
      luk: '運',
    };
    return full[key];
  }

  statVal(key: (typeof this.statKeys)[number]): number {
    return this.agent.stats?.[key] ?? 0;
  }

  statFull(key: (typeof this.statKeys)[number]): string {
    const labels: Record<string, string> = {
      str: '力量',
      agi: '敏捷',
      wis: '智慧',
      sta: '體力',
      luk: '運氣',
    };
    const cur = this.statVal(key);
    const max = this.agent.max_stats?.[key] ?? cur;
    return `${labels[key]} ${cur}/${max}`;
  }
}
