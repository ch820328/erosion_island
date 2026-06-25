import { Component, inject } from '@angular/core';
import {
  BuildCost,
  CampUpgrades,
  FACILITY_KINDS,
  FACILITY_LABEL,
  FacilityKind,
  SHOP_ITEM_DEFS,
  ShopCost,
  ShopItemKind,
  floorAmt,
  jobDisplay,
} from '../models';
import { GameService } from '../game.service';

interface FacilityCard {
  kind: FacilityKind;
  label: string;
  count: number;
  cost: BuildCost;
  shortWood: boolean;
  shortStone: boolean;
  enabled: boolean;
}

interface ShopCard {
  id: ShopItemKind;
  label: string;
  hint: string;
  count: number;
  cost: ShopCost;
  shortFood: boolean;
  shortWater: boolean;
  shortWood: boolean;
  shortStone: boolean;
  shortHerbs: boolean;
  enabled: boolean;
}

@Component({
  selector: 'app-camp-panel',
  templateUrl: './camp-panel.component.html',
  styleUrl: './camp-panel.component.scss',
})
export class CampPanelComponent {
  protected readonly game = inject(GameService);
  protected readonly jobDisplay = jobDisplay;
  protected readonly shopItems = SHOP_ITEM_DEFS;

  get facilityCards(): FacilityCard[] {
    const res = this.game.resources();
    const wood = floorAmt(res.wood);
    const stone = floorAmt(res.stone);
    const buildable = this.game.facilityBuildable();
    const costs = this.game.facilityCosts();

    return FACILITY_KINDS.map((kind) => {
      const cost = costs[kind];
      const shortWood = wood < cost.wood;
      const shortStone = stone < cost.stone;
      const canBuild = buildable[kind];
      return {
        kind,
        label: FACILITY_LABEL[kind],
        count: this.facilityCount(kind),
        cost,
        shortWood,
        shortStone,
        enabled: canBuild && !shortWood && !shortStone,
      };
    });
  }

  get shopCards(): ShopCard[] {
    const res = this.game.resources();
    const inv = this.game.inventory();
    const food = floorAmt(res.food);
    const water = floorAmt(res.water);
    const wood = floorAmt(res.wood);
    const stone = floorAmt(res.stone);
    const herbs = floorAmt(inv.herbs);
    const costs = this.game.shopCosts();
    const upgrades = this.game.campUpgrades();

    return SHOP_ITEM_DEFS.map((def) => {
      const cost = costs[def.id];
      const shortFood = food < cost.food;
      const shortWater = water < cost.water;
      const shortWood = wood < cost.wood;
      const shortStone = stone < cost.stone;
      const shortHerbs = herbs < cost.herbs;
      const enabled =
        !shortFood &&
        !shortWater &&
        !shortWood &&
        !shortStone &&
        !shortHerbs &&
        !this.game.gameOver();
      return {
        id: def.id,
        label: def.label,
        hint: def.hint,
        count: upgrades[def.upgradeKey],
        cost,
        shortFood,
        shortWater,
        shortWood,
        shortStone,
        shortHerbs,
        enabled,
      };
    });
  }

  facilityCount(kind: FacilityKind): number {
    const f = this.game.facilities();
    switch (kind) {
      case 'reservoir':
        return f.reservoirs;
      case 'mine_shaft':
        return this.game.mineShafts().length;
      case 'sawmill':
        return f.sawmills;
      case 'farm':
        return f.farms;
      case 'greenhouse':
        return f.greenhouses;
      case 'tcm_clinic':
        return f.tcm_clinics;
      case 'game_room':
        return f.game_rooms;
    }
  }

  build(kind: FacilityKind): void {
    this.game.buildFacility(kind);
  }

  purchase(item: ShopItemKind): void {
    this.game.purchaseShop(item);
  }
}
