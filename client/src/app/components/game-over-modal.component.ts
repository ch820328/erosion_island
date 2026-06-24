import { Component, inject } from '@angular/core';
import { GameService } from '../game.service';

@Component({
  selector: 'app-game-over-modal',
  templateUrl: './game-over-modal.component.html',
  styleUrl: './game-over-modal.component.scss',
})
export class GameOverModalComponent {
  protected readonly game = inject(GameService);

  newGame(): void {
    this.game.newGame(Math.floor(Math.random() * 1_000_000));
  }
}
