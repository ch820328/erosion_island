import { Component, inject } from '@angular/core';
import {
  ACTION_LABEL,
  Agent,
  agentStatCap,
  formatPercent,
  floorAmt,
  formatWorkOutputRange,
  GENDER_LABEL,
  gradePityThreshold,
  gradeUpDisplayChance,
  jobDisplay,
  pityProgressLabel,
  protagonistNextTitle,
  MENTAL_LABEL,
  nextTierLabel,
  STAT_LABEL,
  tierPityThreshold,
  tierUpDisplayChance,
} from '../models';
import { GameService } from '../game.service';

interface RadarPoint {
  key: keyof Agent['stats'];
  label: string;
  x: number;
  y: number;
  capX: number;
  capY: number;
}

@Component({
  selector: 'app-agent-detail-modal',
  templateUrl: './agent-detail-modal.component.html',
  styleUrl: './agent-detail-modal.component.scss',
})
export class AgentDetailModalComponent {
  protected readonly game = inject(GameService);
  protected readonly formatPct = formatPercent;
  protected readonly formatWorkOutputRange = formatWorkOutputRange;
  protected readonly jobDisplay = jobDisplay;
  protected readonly nextTierLabel = nextTierLabel;
  protected readonly pityProgress = pityProgressLabel;
  protected readonly tierPityThreshold = tierPityThreshold;
  protected readonly gradePityThreshold = gradePityThreshold;
  protected readonly statKeys = ['str', 'agi', 'wis', 'sta', 'luk'] as const;

  readonly agent = this.game.detailAgent;
  readonly rules = this.game.professionRules;

  private readonly cx = 110;
  private readonly cy = 110;
  private readonly maxR = 72;
  private readonly angles = [-90, -18, 54, 126, 198];

  close(): void {
    this.game.closeAgentDetail();
  }

  protagonistNextGrade(grade: number): string {
    const next = protagonistNextTitle(grade, this.rules().protagonistMaxGrade);
    return next ? `升格為${next}` : '—';
  }

  gender(a: Agent): string {
    return GENDER_LABEL[a.gender] ?? '?';
  }

  mental(a: Agent): string {
    return MENTAL_LABEL[a.mental_state] ?? a.mental_state;
  }

  mentalValue(a: Agent): number {
    return floorAmt(a.mental);
  }

  mentalPct(a: Agent): number {
    return Math.max(0, Math.min(100, Math.round(a.mental)));
  }

  tierUpChance(a: Agent): number {
    return tierUpDisplayChance(a.job.tier, this.rules());
  }

  gradeUpChance(a: Agent): number {
    return gradeUpDisplayChance(a.job.tier, this.rules());
  }

  statName(key: (typeof this.statKeys)[number]): string {
    const full: Record<string, string> = {
      str: '力量',
      agi: '敏捷',
      wis: '智慧',
      sta: '體力',
      luk: '運氣',
    };
    return full[key];
  }

  private polar(r: number, deg: number): [number, number] {
    const rad = (deg * Math.PI) / 180;
    return [this.cx + r * Math.cos(rad), this.cy + r * Math.sin(rad)];
  }

  gridPoints(scale: number): string {
    return this.angles
      .map((deg) => this.polar(this.maxR * scale, deg).join(','))
      .join(' ');
  }

  statCap(a: Agent): number {
    return agentStatCap(a, this.game.statCapsByTier());
  }

  capPolygon(): string {
    return this.angles
      .map((deg) => this.polar(this.maxR, deg).join(','))
      .join(' ');
  }

  statPolygon(): string {
    const a = this.agent();
    if (!a) return '';
    const cap = agentStatCap(a, this.game.statCapsByTier());
    const keys = this.statKeys;
    return keys
      .map((key, i) => {
        const r = (a.stats[key] / cap) * this.maxR;
        return this.polar(r, this.angles[i]).join(',');
      })
      .join(' ');
  }

  radarPoints(a: Agent): (RadarPoint & { labelX: number; labelY: number })[] {
    const cap = agentStatCap(a, this.game.statCapsByTier());
    const keys = this.statKeys;
    return keys.map((key, i) => {
      const [x, y] = this.polar((a.stats[key] / cap) * this.maxR, this.angles[i]);
      const [capX, capY] = this.polar(this.maxR, this.angles[i]);
      const [labelX, labelY] = this.polar(this.maxR + 22, this.angles[i]);
      return {
        key,
        label: STAT_LABEL[key],
        x,
        y,
        capX,
        capY,
        labelX,
        labelY,
      };
    });
  }
}
