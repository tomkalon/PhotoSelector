// Typy dla sprawdzania interfejsu (`check.ps1`). Program tego pliku nie wczytuje.

interface Window {
  __TAURI__: { core: { invoke(command: string, args?: Record<string, unknown>): Promise<any> } };
}

/** Elementy szukamy po klasie albo atrybucie, więc przeglądarka zna je tylko jako `Element`. */
interface Element {
  dataset: any; style: any; hidden: any; disabled: any; value: any; checked: any; src: any; title: any;
  offsetTop: any; offsetWidth: any; offsetHeight: any; naturalWidth: any; naturalHeight: any; complete: any;
  focus(options?: any): void; blur(): void; click(): void;
  onload: any; onerror: any;
  /** Przeglądarka sama zamienia wartość na tekst, na przykład `aria-pressed`. */
  setAttribute(name: string, value: any): void;
  /** Treść wstawiona ostatnio przez `put`. */
  _html?: string;
}
interface EventTarget {
  closest: any; value: any; id: any; blur: any; dataset: any; checked: any; tagName: any; isConnected: any; parentNode: any;
  naturalWidth: any; naturalHeight: any; matches: any; classList: any; type: any; src: any; open: any; setPointerCapture: any;
}
interface ParentNode { style: any; hidden: any; dataset: any; clientWidth: any; clientHeight: any }
interface Event { shiftKey: any; deltaY: any; deltaX: any }

/** Stan selekcji, `S`. Literówka w nazwie pola albo pole spoza listy to błąd. */
type SelectionState = Partial<Record<
  'act' | 'asked' | 'author' | 'back' | 'caps' | 'from' | 'holes' | 'recipes' | 'share' | 'work' | 'charts' | 'cur' | 'dirty' | 'edits' | 'failed' | 'fileKind' | 'fileSide' | 'films' | 'folders' | 'front' | 'full' | 'gone' | 'grouped' | 'groups' | 'help' | 'hist' | 'kind' | 'menu' |
  'info' | 'keyNote' | 'keys' | 'legacy' | 'level' | 'lib' | 'low' | 'marks' | 'more' | 'note' | 'only' | 'order' | 'other' | 'over' | 'mug' | 'hop' | 'pairs' | 'pattern' | 'people' | 'pre' |
  'rack' | 'ratio' | 'restorable' | 'root' | 'series' | 'session' | 'shelf' | 'shop' | 'side' | 'shots' | 'show' | 'skip' | 'solo' | 'sort' | 'strips' | 'tones' | 'tucked' | 'turn' | 'updates' | 'use' |
  'version' | 'view' | 'win' | 'zoom', any>>;

/** Stan biblioteki, `B`. */
type LibraryState = Partial<Record<
  'all' | 'at' | 'busy' | 'byId' | 'cams' | 'down' | 'drops' | 'errors' | 'f' | 'focus' | 'groups' | 'hero' | 'hidden' | 'homes' | 'into' | 'job' |
  'kin' | 'landed' | 'last' | 'lastPlace' | 'later' | 'layout' | 'lenses' | 'line' | 'list' | 'look' | 'main' | 'menu' | 'moved' | 'photos' |
  'picked' | 'places' | 'rail' | 'ready' | 'restorable' | 'rev' | 'scan' | 'sel' | 'sent' | 'sessions' | 'shown' | 'shut' | 'sort' | 'stamp' |
  'stars' | 'touched' | 'view', any>>;
