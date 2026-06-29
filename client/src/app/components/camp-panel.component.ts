import { Component, inject } from '@angular/core';
import {
  BuildCost,
  CampUpgrades,
  FACILITY_BOOST_DEFS,
  FACILITY_RESOURCE_DEFS,
  FacilityDef,
  FacilityKind,
  SHOP_ORB_DEFS,
  SHOP_STAT_CRYSTAL_DEFS,
  ShopCost,
  ShopItemDef,
  ShopItemKind,
  floorAmt,
} from '../models';
import { GameService } from '../game.service';

interface FacilityCard {
  kind: FacilityKind;
  label: string;
  icon: string;
  hint: string;
  count: number;
  cost: BuildCost;
  shortWood: boolean;
  shortStone: boolean;
  enabled: boolean;
  isBoost: boolean;
}

interface ShopCard {
  id: ShopItemKind;
  label: string;
  hint: string;
  icon: string;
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

  get resourceFacilityCards(): FacilityCard[] {
    return this.buildFacilityCards(FACILITY_RESOURCE_DEFS, false);
  }

  get boostFacilityCards(): FacilityCard[] {
    return this.buildFacilityCards(FACILITY_BOOST_DEFS, true);
  }

  get orbShopCards(): ShopCard[] {
    return this.buildShopCards(SHOP_ORB_DEFS);
  }

  get crystalShopCards(): ShopCard[] {
    return this.buildShopCards(SHOP_STAT_CRYSTAL_DEFS);
  }

  private buildFacilityCards(
    defs: readonly FacilityDef[],
    isBoost: boolean,
  ): FacilityCard[] {
    const res = this.game.resources();
    const wood = floorAmt(res.wood);
    const stone = floorAmt(res.stone);
    const costs = this.game.facilityCosts();
    const buildable = this.game.facilityBuildable();

    return defs.map((def) => {
      const cost = costs[def.kind];
      const shortWood = wood < cost.wood;
      const shortStone = stone < cost.stone;
      const canBuild = buildable[def.kind];
      return {
        kind: def.kind,
        label: def.label,
        icon: def.icon,
        hint: def.hint,
        count: this.facilityCount(def),
        cost,
        shortWood,
        shortStone,
        enabled: canBuild && !shortWood && !shortStone && !this.game.gameOver(),
        isBoost,
      };
    });
  }

  private buildShopCards(defs: readonly ShopItemDef[]): ShopCard[] {
    const res = this.game.resources();
    const inv = this.game.inventory();
    const food = floorAmt(res.food);
    const water = floorAmt(res.water);
    const wood = floorAmt(res.wood);
    const stone = floorAmt(res.stone);
    const herbs = floorAmt(inv.herbs);
    const costs = this.game.shopCosts();
    const upgrades = this.game.campUpgrades();

    return defs.map((def) => {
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
        icon: def.icon,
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

  facilityCount(def: FacilityDef): number {
    const f = this.game.facilities();
    if (def.countKey === 'mine_shafts') {
      return this.game.mineShafts().length;
    }
    return Number(f[def.countKey] ?? 0);
  }

  facilityTooltip(card: FacilityCard): string {
    const c = card.cost;
    const owned =
      card.count > 0
        ? card.isBoost
          ? `\n強化 Lv.${card.count}（+${card.count * 5}%）`
          : `\n已建 ×${card.count}`
        : '';
    return `${card.label}：${card.hint}\n需要 木 ${c.wood} · 石 ${c.stone}${owned}`;
  }

  shopTooltip(card: ShopCard): string {
    const c = card.cost;
    const parts = [
      `糧 ${c.food}`,
      `水 ${c.water}`,
      `木 ${c.wood}`,
      `石 ${c.stone}`,
      `藥 ${c.herbs}`,
    ];
    const owned = card.count > 0 ? `\n已購 ×${card.count}` : '';
    return `${card.label}：${card.hint}\n需要 ${parts.join(' · ')}${owned}`;
  }

  build(kind: FacilityKind): void {
    this.game.buildFacility(kind);
  }

  purchase(item: ShopItemKind): void {
    this.game.purchaseShop(item);
  }
}
