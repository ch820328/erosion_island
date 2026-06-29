import { Component, Input, OnChanges, inject, output } from '@angular/core';
import {
  Agent,
  GENDER_LABEL,
  ITEM_LABEL,
  MENTAL_LABEL,
  PlayerAction,
  PROTAGONIST_WORK_ACTIONS,
  actionLabelFor,
  agentCanBenefitFromItem,
  agentJobLine,
  campItemCount,
  canDoAction,
  floorAmt,
  isWorstMentalState,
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
  @Input() gradeUpGlowTier: number | null = null;

  protected readonly game = inject(GameService);

  readonly exile = output<void>();
  readonly command = output<PlayerAction>();

  exileConfirm = false;

  protected readonly floorAmt = floorAmt;

  ngOnChanges(): void {
    this.exileConfirm = false;
  }

  get canExile(): boolean {
    return this.agent.alive && !this.agent.is_protagonist;
  }

  get isDead(): boolean {
    return !this.agent.alive || this.agent.hp <= 0;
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

  get canUseRevival(): boolean {
    return (
      campItemCount(this.game.inventory(), 'revival') > 0 &&
      agentCanBenefitFromItem(this.agent, 'revival', this.game.statCapsByTier())
    );
  }

  get showHeal(): boolean {
    return this.agent.alive && !this.isDead;
  }

  get canHeal(): boolean {
    if (!this.showHeal || this.agent.hp >= this.agent.max_hp) return false;
    return this.game.inventory().herbs >= this.game.herbHealCost();
  }

  get healDisabled(): boolean {
    return !this.canHeal || this.game.commandInProgress();
  }

  get hpLow(): boolean {
    return !this.isDead && this.hpPct <= 50;
  }

  get hpCritical(): boolean {
    return !this.isDead && this.hpPct <= 20;
  }

  onHealClick(ev: Event): void {
    ev.stopPropagation();
    if (!this.canHeal) return;
    this.game.heal(this.agent.id);
  }

  onRevivalClick(ev: Event): void {
    ev.stopPropagation();
    if (!this.canUseRevival) return;
    this.game.useItem('revival', this.agent.id);
  }

  get isItemTarget(): boolean {
    const item = this.game.pendingItemUse();
    if (!item) return false;
    return this.game.itemTargets(item).some((a) => a.id === this.agent.id);
  }

  get pendingItemLabel(): string {
    const item = this.game.pendingItemUse();
    return item ? ITEM_LABEL[item] : '';
  }

  pickForItem(): void {
    this.game.applyItemTo(this.agent.id);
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

  get isWorstMental(): boolean {
    return isWorstMentalState(this.agent.mental_state);
  }

  /** 職業線邊框主題 class（`line-farmer` 等）。 */
  get cardLineClass(): string {
    if (this.agent.is_protagonist) return 'line-protagonist';
    const line = agentJobLine(this.agent);
    return line ? `line-${line}` : 'line-none';
  }

  get cardTier(): number {
    return this.agent.job?.tier ?? 0;
  }

  get cardGrade(): number {
    return this.agent.job?.grade ?? 0;
  }

  get protagonistActions(): PlayerAction[] {
    if (!this.agent.is_protagonist) return [];
    return PROTAGONIST_WORK_ACTIONS.filter((a) => canDoAction(this.agent, a));
  }

  actionLabel(action: PlayerAction): string {
    return actionLabelFor(this.agent, action);
  }

  doAction(action: PlayerAction): void {
    this.command.emit(action);
  }
}
