import { Component, inject, signal } from '@angular/core';
import {
  BuildCost,
  FACILITY_KINDS,
  FACILITY_LABEL,
  FacilityKind,
  floorAmt,
  jobDisplay,
} from '../models';
import { GameService } from '../game.service';

@Component({
  selector: 'app-camp-panel',
  templateUrl: './camp-panel.component.html',
  styleUrl: './camp-panel.component.scss',
})
export class CampPanelComponent {
  protected readonly game = inject(GameService);
  protected readonly jobDisplay = jobDisplay;
  protected readonly floorAmt = floorAmt;
  protected readonly facilityKinds = FACILITY_KINDS;
  protected readonly facilityLabels = FACILITY_LABEL;
  protected readonly selectedBuild = signal<FacilityKind | null>(null);

  get facilityLines(): { key: string; label: string; meta: string }[] {
    const f = this.game.facilities();
    const ex = this.game.exploration();
    const mines = this.game.mineShafts().length;
    return [
      { key: 'farm', label: '農田', meta: `×${f.farms}  耗水/座` },
      {
        key: 'reservoir',
        label: '水庫',
        meta:
          ex.rivers_unlocked > 0
            ? `×${f.reservoirs}  河流 ${ex.rivers_unlocked}`
            : `×${f.reservoirs}`,
      },
      { key: 'sawmill', label: '伐木機', meta: `×${f.sawmills}` },
      {
        key: 'mine',
        label: '礦井',
        meta:
          ex.mines_unlocked > 0
            ? `×${mines}  礦坑 ${ex.mines_unlocked}`
            : `×${mines}`,
      },
      { key: 'greenhouse', label: '培養間', meta: `×${f.greenhouses}` },
      { key: 'tcm', label: '中醫診所', meta: `×${f.tcm_clinics}` },
    ];
  }

  buildCost(kind: FacilityKind): BuildCost {
    return this.game.facilityCosts()[kind];
  }

  canBuild(kind: FacilityKind): boolean {
    return this.game.facilityBuildable()[kind];
  }

  canAfford(cost: BuildCost): boolean {
    const r = this.game.resources();
    return floorAmt(r.wood) >= cost.wood && floorAmt(r.stone) >= cost.stone;
  }

  toggleBuild(kind: FacilityKind): void {
    this.selectedBuild.update((cur) => (cur === kind ? null : kind));
  }

  confirmBuild(kind: FacilityKind): void {
    this.game.buildFacility(kind);
    this.selectedBuild.set(null);
  }
}
