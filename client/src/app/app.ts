import { Component, OnInit, inject } from '@angular/core';
import { AgentDetailModalComponent } from './components/agent-detail-modal.component';
import { GameOverModalComponent } from './components/game-over-modal.component';
import { AgentCardComponent } from './components/agent-card.component';
import { CampPanelComponent } from './components/camp-panel.component';
import { LogConsoleComponent } from './components/log-console.component';
import { ProductionFacilitiesComponent } from './components/production-facilities.component';
import { MapPanelComponent } from './components/map-panel.component';
import { GameService } from './game.service';
import {
  CAMP_ITEM_DEFS,
  ITEM_LABEL,
  campItemCount,
  formatAmt,
  formatDailyDelta,
  formatPair,
  roundedDelta,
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
    ProductionFacilitiesComponent,
  ],
  templateUrl: './app.html',
  styleUrl: './app.scss',
})
export class App implements OnInit {
  protected readonly game = inject(GameService);
  protected readonly campItemDefs = CAMP_ITEM_DEFS;
  protected readonly campItemCount = campItemCount;
  protected readonly itemLabels = ITEM_LABEL;
  protected readonly fmtDelta = formatDailyDelta;
  protected readonly fmtAmt = formatAmt;
  protected readonly fmtPair = formatPair;
  protected readonly d = roundedDelta;

  randomSeed(): number {
    return Math.floor(Math.random() * 1_000_000);
  }

  ngOnInit(): void {
    this.game.connect();
  }

  fortPct(): number {
    const f = this.game.resources().fortification;
    if (f.max <= 0) return 0;
    return Math.min(100, (f.current / f.max) * 100);
  }

  /** 培養間被動產藥（不含中醫診所消耗）。 */
  herbProd(): number {
    return this.game.passiveBreakdown().herbs.total;
  }

}
