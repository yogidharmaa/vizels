// Resting notch while a song plays without a lyric line: the song, then other widgets in turn.
import type { AmbientId } from './types';

/**
 * Which widget is up `elapsedMs` after the rotation started. `song` stays `songMs`, every other widget
 * `holdMs`; the list repeats. Fewer than two widgets = always the song.
 */
export function ambientAt(slots: AmbientId[], songMs: number, holdMs: number, elapsedMs: number): AmbientId {
  if (slots.length < 2) return 'song';
  const dur = (id: AmbientId) => (id === 'song' ? songMs : holdMs);
  const cycle = slots.reduce((n, id) => n + dur(id), 0);
  if (cycle <= 0) return 'song';
  let t = ((elapsedMs % cycle) + cycle) % cycle;
  for (const id of slots) {
    if (t < dur(id)) return id;
    t -= dur(id);
  }
  return 'song';
}
