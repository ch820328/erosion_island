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

  get canUseHpPotion(): boolean {
    return (
      campItemCount(this.game.inventory(), 'hp_potion') > 0 &&
      agentCanBenefitFromItem(this.agent, 'hp_potion', this.game.statCapsByTier())
    );
  }

  get canUseSpPotion(): boolean {
    return (
      campItemCount(this.game.inventory(), 'sp_potion') > 0 &&
      agentCanBenefitFromItem(this.agent, 'sp_potion', this.game.statCapsByTier())
    );
  }

  onHpPotionClick(ev: Event): void {
    ev.stopPropagation();
    if (!this.canUseHpPotion) return;
    this.game.useItem('hp_potion', this.agent.id);
  }

  onSpPotionClick(ev: Event): void {
    ev.stopPropagation();
    if (!this.canUseSpPotion) return;
    this.game.useItem('sp_potion', this.agent.id);
  }

  get canUseStability(): boolean {
    return (
      campItemCount(this.game.inventory(), 'stability_potion') > 0 &&
      agentCanBenefitFromItem(
        this.agent,
        'stability_potion',
        this.game.statCapsByTier(),
      )
    );
  }

  get canUseEnhancement(): boolean {
    return (
      campItemCount(this.game.inventory(), 'enhancement') > 0 &&
      agentCanBenefitFromItem(this.agent, 'enhancement', this.game.statCapsByTier())
    );
  }

  get canUseRevival(): boolean {
    return (
      campItemCount(this.game.inventory(), 'revival') > 0 &&
      agentCanBenefitFromItem(this.agent, 'revival', this.game.statCapsByTier())
    );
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
