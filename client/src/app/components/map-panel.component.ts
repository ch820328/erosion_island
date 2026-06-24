import { Component, Input } from '@angular/core';
import { WEATHER_DESC, WEATHER_LABEL, WeatherKind } from '../models';

@Component({
  selector: 'app-map-panel',
  templateUrl: './map-panel.component.html',
  styleUrl: './map-panel.component.scss',
})
export class MapPanelComponent {
  @Input() day = 1;
  @Input() totalDays = 365;
  @Input() cycle = 1;
  @Input() omens: string[] = [];
  @Input() weather: WeatherKind = 'fog';

  get weatherLabel(): string {
    return WEATHER_LABEL[this.weather] ?? this.weather;
  }

  get weatherDesc(): string {
    return WEATHER_DESC[this.weather] ?? '';
  }

  get progress(): number {
    return (this.day / this.totalDays) * 100;
  }
}
