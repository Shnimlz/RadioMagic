import { readFileSync, readdirSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { pathToFileURL } from 'node:url'

export function writeDurations(media, moduleName) {
    const lines = ['RadioMagicDurations = RadioMagicDurations or {}']
    const sound = join(media, 'sound')
    for (const file of readdirSync(sound).sort()) {
        const match = /^RM_([A-Za-z0-9]+)_Clean\.ogg$/.exec(file)
        if (!match) continue
        const audio = readFileSync(join(sound, file))
        const header = audio.indexOf('vorbis')
        const end = audio.lastIndexOf('OggS')
        if (header < 0 || end < 0 || !(audio[end+5] & 4)) throw Error(file)
        const samples = audio.readBigUInt64LE(end+6)
        const rate = audio.readUInt32LE(header+11)
        const ms = Math.round(Number(samples)*1000/rate)
        if (!Number.isSafeInteger(ms) || ms <= 0) throw Error(file)
        lines.push('RadioMagicDurations["'+match[1]+'"] = '+ms)
    }
    writeFileSync(join(media,'lua/shared',moduleName+'Durations.lua'), lines.join('\n')+'\n')
}

if (import.meta.url === pathToFileURL(process.argv[1]).href) {
    writeDurations(process.argv[2], process.argv[3])
}
