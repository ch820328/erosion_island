import {
  AfterViewChecked,
  Component,
  ElementRef,
  Input,
  OnChanges,
  ViewChild,
} from '@angular/core';
import { ChatMessage } from '../models';

@Component({
  selector: 'app-log-console',
  templateUrl: './log-console.component.html',
  styleUrl: './log-console.component.scss',
})
export class LogConsoleComponent implements OnChanges, AfterViewChecked {
  @Input() messages: ChatMessage[] = [];
  @ViewChild('body') private bodyEl?: ElementRef<HTMLDivElement>;

  private stickToBottom = true;
  private lastSig = '';
  private pendingScroll = false;

  trackMsg(m: ChatMessage, i: number): string {
    return m.id ?? `i${i}-${m.banner ?? ''}-${m.name}-${m.jobLabel ?? ''}-${m.text.length}`;
  }

  onScroll(): void {
    const el = this.bodyEl?.nativeElement;
    if (!el) return;
    const dist = el.scrollHeight - el.scrollTop - el.clientHeight;
    this.stickToBottom = dist < 48;
  }

  ngOnChanges(): void {
    const sig = this.messages
      .map((m) => `${m.id ?? ''}:${m.text.length}:${m.streaming ? 1 : 0}`)
      .join('|');
    if (sig === this.lastSig) return;
    this.lastSig = sig;
    this.pendingScroll = true;
  }

  ngAfterViewChecked(): void {
    if (!this.pendingScroll) return;
    this.pendingScroll = false;
    if (!this.stickToBottom) return;
    this.scrollToBottom();
  }

  private scrollToBottom(): void {
    const body = this.bodyEl?.nativeElement;
    if (!body) return;
    body.scrollTop = body.scrollHeight;
  }
}
