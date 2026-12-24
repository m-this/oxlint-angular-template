//! The cases of angular-eslint 22.9.0.

use super::super::tests::{assert_valid, invalid, only};

const VALID_DEFAULT: &[&str] = &[
    "{{ user$ | async }}",
    "{{ user$ | async }} {{ settings$ | async }}",
    r"@let user = user$ | async;
{{ user?.name }}
{{ user?.email }}",
    r"@if (condition) {
  {{ user$ | async }}
} @else {
  {{ user$ | async }}
}",
    r"<ng-template>{{ user$ | async }}</ng-template>
<ng-template>{{ user$ | async }}</ng-template>",
    r"@if (user$ | async; as user) {
  {{ (user$ | async)?.id }}
}",
    r"@for (item of items$ | async; track item) {
  {{ items$ | async }}
}",
    r"@switch (mode) {
  @case ('first') { {{ user$ | async }} }
  @case ('second') { {{ user$ | async }} }
}",
    r"@defer {
  {{ user$ | async }}
} @placeholder {
  {{ user$ | async }}
} @loading {
  {{ user$ | async }}
} @error {
  {{ user$ | async }}
}",
    r"@defer (when ready$ | async) {
  {{ ready$ | async }}
}",
    r#"<div *ngIf="user$ | async">{{ user$ | async }}</div>"#,
    r#"<div *ngFor="let user of users$ | async">{{ users$ | async }}</div>"#,
    r"@let user = user$ | async;
@if (condition) { {{ user$ | async }} }",
    r"@switch (state$ | async) {
  @case ('ready') { {{ state$ | async }} }
}",
    r"@let user$ = selectedUser$;
{{ user$ | async }} {{ this.user$ | async }}",
    r"@let user$ = selectedUser$;
@if (condition) {
  {{ user$ | async }} {{ this.user$ | async }}
}",
    r"@for (user$ of streams; track $index) {
  {{ user$ | async }} {{ this.user$ | async }}
}",
    r"@for (stream of streams; track $index; let user$ = $index) {
  @if (condition) {
    {{ user$ | async }} {{ this.user$ | async }}
  }
}",
    r"<ng-template let-user$>
  {{ user$ | async }} {{ this.user$ | async }}
</ng-template>",
    r"<ng-template let-user$>
  @if (condition) {
    {{ user$ | async }} {{ this.user$ | async }}
  }
</ng-template>",
    r#"<div *ngFor="let user$ of streams">
  {{ user$ | async }} {{ this.user$ | async }}
</div>"#,
    r"@if (selectedUser$; as user$) {
  {{ user$ | async }} {{ this.user$ | async }}
}",
    r"<user-card #card />
{{ card.user$ | async }} {{ this.card.user$ | async }}",
    r#"<section *ngIf="visible" [title]="user$ | async"></section>"#,
    r#"<section *ngIf="visible" [title]="user$ | async"></section>
<section *ngIf="visible" [title]="user$ | async"></section>"#,
    r#"<section *ngIf="user$ | async" [title]="user$ | async"></section>"#,
    r"@boundary {
  {{ user$ | async }}
} @error {
  {{ user$ | async }}
}
{{ user$ | async }}",
    r"@boundary {
  <p>Loaded</p>
} @error (let user$ = $error) {
  {{ user$ | async }} {{ this.user$ | async }}
}",
    "{{ getStream$(0) | async }} {{ getStream$(1) | async }}",
    r"<user-card>
  @content(header) { {{ user$ | async }} }
</user-card>
{{ user$ | async }}",
    r"<user-list>
  @content(row; let user$) {
    {{ user$ | async }} {{ this.user$ | async }}
  }
</user-list>",
    r"{{ user$ | async }}
<ng-content>{{ user$ | async }}</ng-content>",
    r"<ng-content>
  @let user$ = selectedUser$;
  {{ user$ | async }} {{ this.user$ | async }}
</ng-content>",
    r"{{ $error.user$ | async }}
@boundary {
  <p>Loaded</p>
} @error (when $error.user$ | async) {
  <p>Failed</p>
}",
    r"@boundary {
  <p>Loaded</p>
} @error (when user$.retryable$ | async; let user$ = $error) {
  <p>Failed</p>
}
{{ user$.retryable$ | async }}",
    r"@boundary {
  <p>Loaded</p>
} @error (when $error.retryable$ | async) {
  {{ $error.retryable$ | async }}
}",
    r"{{ (user?.profile).stream$ | async }}
{{ user?.profile.stream$ | async }}",
    r"{{ get$(`users/${id}`) | async }}
{{ get$(`posts/${id}`) | async }}",
    r"@let user$ = other$;
{{ (this).user$ | async }}
{{ user$ | async }}",
    r"{{ get$({ id: 1 }) | async }}
{{ get$({ id: 2 }) | async }}
{{ get$({ key: 1 }) | async }}
{{ get$({ ...a }) | async }}
{{ get$({ ...b }) | async }}",
    r"{{ (user?.profile!).stream$ | async }}
{{ user?.profile!.stream$ | async }}",
    r"{{ get$(/users/) | async }}
{{ get$(/posts/) | async }}",
    r"{{ $error?.user$ | async }}
@boundary {
  <p>Loaded</p>
} @error (when $error?.user$ | async) {
  <p>Failed</p>
}",
];

#[test]
fn accepts_default() {
    assert_valid(&only("prefer-let-for-async-pipe", ""), VALID_DEFAULT);
}

const INVALID_DEFAULT: &[&str] = &[
    r"{{ user$ | async }}
{{ user$ | async }}",
    r"{{ user$ | async }}
{{ this.user$ | async }}",
    r"@if (condition) {
  {{ user$ | async }}
  {{ user$ | async }}
}",
    r"@for (item of items; track item) {
  {{ user$ | async }}
  {{ user$ | async }}
}",
    r"{{ user$ | async }}
{{ user$ | async }}
{{ user$ | async }}",
    r"{{ getUser$() | async }}
{{ getUser$() | async }}",
    r#"<div *ngIf="user$ | async"></div>
<div *ngIf="user$ | async"></div>"#,
    r#"<li *ngFor="let user of users$ | async"></li>
<li *ngFor="let user of users$ | async"></li>"#,
    r"@if (user$ | async) {}
@if (user$ | async) {}",
    r"{{ (items$ | async)?.length }}
@for (item of items$ | async; track item) {}",
    r"{{ state$ | async }}
@switch (state$ | async) {
  @case ('ready') { <p>Ready</p> }
}",
    r"@switch (mode) {
  @case ('first') {
    {{ user$ | async }}
    {{ user$ | async }}
  }
}",
    r"{{ ready$ | async }}
@defer (when ready$ | async) { <p>Ready</p> }",
    r"@defer {
  {{ user$ | async }}
  {{ user$ | async }}
}",
    r"@defer { <p>Loaded</p> } @placeholder {
  {{ user$ | async }}
  {{ user$ | async }}
}",
    r"@let first = user$ | async;
@let second = user$ | async;",
    r#"<div [title]="user$ | async"></div>
<div [title]="user$ | async"></div>"#,
    r#"<div [title]="user$ | async" [attr.aria-label]="user$ | async"></div>"#,
    r"@if (condition) {
  @let user$ = selectedUser$;
}
{{ user$ | async }}
{{ this.user$ | async }}",
    r"@let user$ = selectedUser$;
{{ user$ | async }}
{{ this.user$ | async }}
{{ user$ | async }}
{{ this.user$ | async }}",
    r#"<section *ngIf="visible" [title]="user$ | async" [attr.aria-label]="user$ | async"></section>"#,
    r"@boundary { <p>Loaded</p> } @error {
  {{ user$ | async }}
  {{ user$ | async }}
}",
    r"<ng-content>
  {{ user$ | async }}
  {{ user$ | async }}
</ng-content>",
    r"<ng-content>@let user$ = selectedUser$;</ng-content>
{{ user$ | async }}
{{ this.user$ | async }}",
    r"{{ retryable$ | async }}
@boundary { <p>Loaded</p> } @error (when retryable$ | async) { <p>Failed</p> }",
    r"{{ $error.user$ | async }}
@boundary { <p>Loaded</p> } @error (when this.$error.user$ | async) { <p>Failed</p> }",
    "@boundary { <p>Loaded</p> } @error (when ($error.a$ | async) || ($error.a$ | async)) { <p>Failed</p> }",
    r"{{ (user$) | async }}
{{ (user$) | async }}
{{ user$ | async }}",
    r"{{ (enabled ? first$ : second$) | async }}
{{ (enabled ? first$ : second$) | async }}",
    r"{{ (user?.profile).stream$ | async }}
{{ ((user?.profile)).stream$ | async }}",
    r"{{ get$(`users/${id}`) | async }}
{{ get$(`users/${id}`) | async }}",
    r"{{ stream`users/${id}` | async }}
{{ stream`users/${id}` | async }}",
    r"<user-card>
  @content(header) {
    {{ user$ | async }}
    {{ user$ | async }}
  }
</user-card>",
    r"@let user$ = other$;
{{ this.user$ | async }}
{{ (this).user$ | async }}",
    r"{{ streams[id] | async }}
{{ streams[id] | async }}",
    r"{{ user!.stream$ | async }}
{{ user!.stream$ | async }}",
    r"{{ get$(!a) | async }}
{{ get$(!a) | async }}",
    r"{{ get$(-a) | async }}
{{ get$(-a) | async }}",
    r"{{ get$(a + b) | async }}
{{ get$(a + b) | async }}",
    r"{{ get$([a, b]) | async }}
{{ get$([a, b]) | async }}",
    r"{{ get$(typeof a) | async }}
{{ get$(typeof a) | async }}",
    r"{{ get$({ id: 1, ...rest }) | async }}
{{ get$({ 'id': 1, ...rest }) | async }}",
];

#[test]
fn reports_default() {
    insta::assert_snapshot!(invalid(&only("prefer-let-for-async-pipe", ""), INVALID_DEFAULT));
}
