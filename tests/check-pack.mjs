import { readFileSync, readdirSync } from 'node:fs'
import assert from 'node:assert/strict'
import { basename } from 'node:path'
const [dir, expected, profile] = process.argv.slice(2)
const media = dir + '/42/media/'
const modName = basename(dir)
const text = readFileSync(media + 'scripts/' + modName + '.txt', 'utf8')
const durations = readFileSync(media + 'lua/shared/' + modName + 'Durations.lua', 'utf8')
const items = [...text.matchAll(/item (RMTape_(\w+))/g)]
assert.equal(items.length, Number(expected))
const translations = ['ES', 'EN'].map(lang => JSON.parse(readFileSync(media + 'lua/shared/Translate/' + lang + '/ItemName.json')))
const files = new Set(readdirSync(media + 'sound'))
const suffixes = ['Clean', 'Radio', 'Tape', 'Stereo', 'Bass', 'Far']
const reverbFor = s => s === 'Clean' ? ['0.55', '24'] : s === 'Bass' ? ['0.72', '32'] : s === 'Far' ? ['0.88', '45'] : ['0.68', '28']
assert.equal(files.size, items.length * suffixes.length)
let seconds = 0
for (const [, item, id] of items) {
    for (const lang of translations) assert.ok(lang['Base.' + item])
    assert.ok(durations.includes('RadioMagicDurations["' + id + '"] = '))
    const lengths = new Set()
    for (const suffix of suffixes) {
        const name = 'RM_' + id + '_' + suffix
        const [reverb, rmax] = reverbFor(suffix)
        assert.ok(text.includes('sound ' + name + '\n') && text.includes('file = media/sound/' + name + '.ogg,'))
        const blockStart = text.indexOf('sound ' + name + '\n')
        const blockEnd = text.indexOf('\n    }', blockStart)
        const block = text.slice(blockStart, blockEnd)
        assert.ok(block.includes('reverbFactor = ' + reverb + ',') && block.includes('reverbMaxRange = ' + rmax + ','))
        assert.ok(durations.includes('RadioMagicAudioBytes["' + name + '"] = '))
        assert.ok(files.delete(name + '.ogg'))
        const data = readFileSync(media + 'sound/' + name + '.ogg')
        assert.equal(data.toString('ascii', 0, 4), 'OggS')
        const header = data.indexOf('vorbis')
        const rate = data.readUInt32LE(header + 11)
        const compact = profile === 'compact'
        const mono = suffix === 'Radio' || suffix === 'Far'
        assert.equal(data[header + 10], mono ? 1 : 2)
        if (mono) assert.equal(rate, 16000)
        else if (compact && suffix === 'Clean') assert.ok(rate > 0 && rate <= 48000)
        else assert.equal(rate, !compact ? 48000 : suffix === 'Tape' ? 24000 : (suffix === 'Stereo' || suffix === 'Bass') ? 32000 : 48000)
        const tail = data.lastIndexOf('OggS')
        assert.ok(data[tail + 5] & 4)
        lengths.add(Number(data.readBigUInt64LE(tail + 6)) * 48000 / rate)
    }
    assert.ok(Math.max(...lengths) - Math.min(...lengths) <= 4)
    const [samples] = lengths
    assert.ok(samples > 0)
    seconds += samples / 48000
}
console.log(items.length, 'CDs,', items.length * suffixes.length, 'OGGs,', seconds.toFixed(1), 'seconds')
