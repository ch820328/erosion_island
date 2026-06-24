import { Component, inject } from '@angular/core';
import { floorAmt } from '../models';
import { GameService } from '../game.service';

@Component({
  selector: 'app-production-facilities',
  imports: [],
  templateUrl: './production-facilities.component.html',
  styleUrl: './production-facilities.component.scss',
})
export class ProductionFacilitiesComponent {
  protected readonly game = inject(GameService);
  protected readonly floorAmt = floorAmt;

  get tcm() {
    return this.game.passiveBreakdown().tcm;
  }

  fmtDelta(n: number): string {
    const r = floorAmt(n);
    if (r > 0) return `+${r}`;
    if (r < 0) return `${r}`;
    return '0';
  }
}
