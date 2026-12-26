import { afterEach, beforeEach, expect, it, vi } from 'vitest';

let nouvelEchap: typeof import('./echap').nouvelEchap;
let clic: () => void;

beforeEach(async () => {
  vi.resetModules();
  clic = () => {};
  vi.stubGlobal('window', { addEventListener: (_: string, suite: () => void) => void (clic = suite) });
  ({ nouvelEchap } = await import('./echap'));
});

afterEach(() => vi.unstubAllGlobals());

const echap = (timeStamp: number, repeat = false) => nouvelEchap({ timeStamp, repeat } as KeyboardEvent);

it('compte une seule fois une touche tenue enfoncée', () => {
  expect(echap(0)).toBe(true);
  // Le premier délai le plus long de Windows, puis des répétitions serrées, aussi longtemps qu'elle est tenue.
  expect(echap(1000, true)).toBe(false);
  for (let t = 1030; t < 4000; t += 30) expect(echap(t, true)).toBe(false);
});

it('compte chaque appui, même très rapproché', () => {
  expect(echap(0)).toBe(true);
  expect(echap(50)).toBe(true);
});

it('reconnaît un nouvel appui dont le précédent n’a pas été vu relâché', () => {
  expect(echap(0)).toBe(true);
  expect(echap(1500, true)).toBe(true);
  // Tenu à son tour, il ne compte qu'une fois.
  expect(echap(2000, true)).toBe(false);
});

it('reconnaît un nouvel appui après un clic, sans attendre', () => {
  expect(echap(0)).toBe(true);
  clic();
  expect(echap(400, true)).toBe(true);
});
