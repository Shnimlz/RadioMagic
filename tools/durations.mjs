import { mkdirSync, readFileSync, readdirSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { pathToFileURL } from 'node:url'

function inspectAudio(path, ext) {
    const buf = readFileSync(path)
    if (ext === 'wav') {
        const chunk = buf.indexOf('data', 36)
        if (buf.toString('ascii', 0, 4) !== 'RIFF' || buf.readUInt16LE(20) !== 1 ||
            chunk < 36 || chunk + 8 + buf.readUInt32LE(chunk + 4) !== buf.length) throw Error(path)
        const bytes = buf.readUInt32LE(chunk + 4)
        const ms = Math.round(1000 * bytes / buf.readUInt32LE(28))
        if (!Number.isSafeInteger(ms) || ms <= 0 || !Number.isSafeInteger(bytes) || bytes <= 0) throw Error(path)
        return { ms, bytes }
    }
    const header = buf.indexOf('vorbis')
    const end = buf.lastIndexOf('OggS')
    if (header < 0 || end < 0 || !(buf[end + 5] & 4)) throw Error(path)
    const channels = buf[header + 10]
    const rate = buf.readUInt32LE(header + 11)
    const samples = Number(buf.readBigUInt64LE(end + 6))
    const ms = Math.round(samples * 1000 / rate)
    const bytes = samples * channels * 2
    if (!Number.isSafeInteger(ms) || ms <= 0 || !Number.isSafeInteger(bytes) || bytes <= 0) throw Error(path)
    return { ms, bytes }
}

export function writeDurations(media, moduleName, options = {}) {
    const bytesOnly = options.bytesOnly === true
    const lines = bytesOnly
        ? ['RadioMagicAudioBytes = RadioMagicAudioBytes or {}']
        : ['RadioMagicDurations = RadioMagicDurations or {}', 'RadioMagicAudioBytes = RadioMagicAudioBytes or {}']
    const sound = join(media, 'sound')
    for (const file of readdirSync(sound).sort()) {
        const audioMatch = /^((?:RM|FM)_[A-Za-z0-9_]+)\.(ogg|wav)$/.exec(file)
        if (!audioMatch) continue
        const [, clip, ext] = audioMatch
        const info = inspectAudio(join(sound, file), ext)
        if (!bytesOnly) {
            const clean = /^RM_([A-Za-z0-9]+)_Clean$/.exec(clip)
            if (clean) lines.push('RadioMagicDurations["' + clean[1] + '"] = ' + info.ms)
        }
        lines.push('RadioMagicAudioBytes["' + clip + '"] = ' + info.bytes)
    }
    const shared = join(media, 'lua/shared')
    mkdirSync(shared, { recursive: true })
    const outName = bytesOnly ? moduleName + 'Audio.lua' : moduleName + 'Durations.lua'
    writeFileSync(join(shared, outName), lines.join('\n') + '\n')
}

if (import.meta.url === pathToFileURL(process.argv[1]).href) {
    writeDurations(process.argv[2], process.argv[3], { bytesOnly: process.argv[4] === '--bytes-only' })
}
