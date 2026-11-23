import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { type PronounceRow, PronounceTablePlayer } from './pronounce-table-player';

/** `data/pronounce.json`, written with the sounds by `scripts/audio_examples.py --pronounce`. */
type Data = { voice: string; rows: PronounceRow[] };

/**
 * Words learned from a recording, one row each: the voice reading a sample sentence with its default pronunciation
 * (Before, with the phonemes), a person saying the word (Recording), and the same sentence after the word was
 * learned from that recording (After). The sounds are `public/media/pronounce/<key>/{before,recording,after}.m4a`.
 */
export function PronounceTable() {
  const data = JSON.parse(readFileSync(join(process.cwd(), 'data', 'pronounce.json'), 'utf8')) as Data;
  return <PronounceTablePlayer rows={data.rows} voice={data.voice} />;
}
