import { Component, OnDestroy, OnInit, inject } from '@angular/core';
import { AgentDetailModalComponent } from './components/agent-detail-modal.component';
import { GameOverModalComponent } from './components/game-over-modal.component';
import { AgentCardComponent } from './components/agent-card.component';
import { CampPanelComponent } from './components/camp-panel.component';
import { LogConsoleComponent } from './components/log-console.component';
import { MapPanelComponent } from './components/map-panel.component';
import { GameService } from './game.service';
import {
  CAMP_ITEM_DEFS,
  ITEM_LABEL,
  campItemCount,
  formatAmt,
  formatDailyDelta,
  formatPair,
  flooredDelta,
} from './models';

@Component({
  selector: 'app-root',
  imports: [
    AgentDetailModalComponent,
    GameOverModalComponent,
    AgentCardComponent,
    CampPanelComponent,
    LogConsoleComponent,
    MapPanelComponent,
  ],
  templateUrl: './app.html',
  styleUrl: './app.scss',
})
export class App implements OnInit, OnDestroy {
  protected readonly game = inject(GameService);
  protected readonly campItemDefs = CAMP_ITEM_DEFS;
  protected readonly campItemCount = campItemCount;
  protected readonly itemLabels = ITEM_LABEL;
  protected readonly fmtDelta = formatDailyDelta;
  protected readonly fmtAmt = formatAmt;
  protected readonly fmtPair = formatPair;
  protected readonly d = flooredDelta;

  newGameConfirm = false;
  private newGameConfirmTimer?: ReturnType<typeof setTimeout>;

  randomSeed(): number {
    return Math.floor(Math.random() * 1_000_000);
  }

  ngOnInit(): void {
    this.game.connect();
  }

  ngOnDestroy(): void {
    this.clearNewGameConfirm();
  }

  onNewGameClick(): void {
    if (!this.newGameConfirm) {
      this.newGameConfirm = true;
      this.clearNewGameConfirmTimer();
      this.newGameConfirmTimer = setTimeout(() => {
        this.newGameConfirm = false;
        this.newGameConfirmTimer = undefined;
      }, 4000);
      return;
    }
    this.clearNewGameConfirm();
    this.game.newGame(this.randomSeed());
  }

  private clearNewGameConfirmTimer(): void {
    if (this.newGameConfirmTimer) {
      clearTimeout(this.newGameConfirmTimer);
      this.newGameConfirmTimer = undefined;
    }
  }

  private clearNewGameConfirm(): void {
    this.clearNewGameConfirmTimer();
    this.newGameConfirm = false;
  }

  fortPct(): number {
    const f = this.game.resources().fortification;
    if (f.max <= 0) return 0;
    return Math.min(100, (f.current / f.max) * 100);
  }

  fortLevel(): number {
    return this.game.resources().fortification.level ?? 0;
  }

  canUpgradeFort(): boolean {
    const c = this.game.fortUpgradeCost();
    const r = this.game.resources();
    return (
      r.food >= c.food &&
      r.water >= c.water &&
      r.wood >= c.wood &&
      r.stone >= c.stone
    );
  }

  fortUpgradeTooltip(): string {
    const c = this.game.fortUpgradeCost();
    const next = this.fortLevel() + 1;
    return (
      `升級至 Lv.${next}：糧 ${formatAmt(c.food)}、水 ${formatAmt(c.water)}、` +
      `木 ${formatAmt(c.wood)}、石 ${formatAmt(c.stone)}（上限與當前血量 ×2）`
    );
  }

  upgradeFort(): void {
    this.game.upgradeFort();
  }

  canRepairFort(): boolean {
    return this.game.canRepairFort();
  }

  fortRepairTooltip(): string {
    const c = this.game.fortRepairCost();
    return (
      `主角修繕：每次 SP 耗木 ${formatAmt(c.wood)}、石 ${formatAmt(c.stone)}，` +
      `恢復 ${formatAmt(c.gain)} 工事（工事等級每升一級 ×2）`
    );
  }

  repairFort(): void {
    this.game.repairFort();
  }

  /** 培養間被動產藥（不含外科診所消耗）。 */
  herbProd(): number {
    return this.game.passiveBreakdown().herbs.total;
  }

}
