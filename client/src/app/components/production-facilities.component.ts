import { Component, inject } from '@angular/core';
import { DecimalPipe } from '@angular/common';
import { GameService } from '../game.service';

@Component({
  selector: 'app-production-facilities',
  imports: [DecimalPipe],
  templateUrl: './production-facilities.component.html',
  styleUrl: './production-facilities.component.scss',
})
export class ProductionFacilitiesComponent {
  protected readonly game = inject(GameService);

  get tcm() {
    return this.game.passiveBreakdown().tcm;
  }

  fmtDelta(n: number): string {
    const r = Math.round(n);
    if (r > 0) return `+${r}`;
    if (r < 0) return `${r}`;
    return '0';
  }
}
