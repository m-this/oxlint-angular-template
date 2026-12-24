import { Component, signal } from '@angular/core';

@Component({
  selector: 'app-counter',
  template: `
    <p title="{{ count() == 1 ? 'one click' : 'clicks' }}">{{ count() }}</p>
    <button type="buton" (click)="increment()">Add</button>
    <!-- eslint-disable-next-line @angular-eslint/template/button-has-type -->
    <button (click)="count.set(0)">Reset</button>
    @if (count() != limit && !(locked | async)) {
      <p>Keep going</p>
    }
  `,
})
export class Counter {
  readonly count = signal(0);
  readonly limit = 10;

  increment(): void {
    this.count.update((count) => count + 1);
  }
}
