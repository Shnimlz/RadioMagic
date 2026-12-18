import { writeDurations } from "./durations.mjs"
import { execFileSync } from 'node:child_process'
import { copyFileSync, existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, renameSync, writeFileSync } from 'node:fs'
import { dirname, join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'

const [config, library, output, rendered] = process.argv.slice(2)
if (!output) throw Error('node tools/album.mjs album.json music/ output/ [rendered/]')
const manifest = JSON.parse(readFileSync(config, 'utf8'))
const { id, title, description, count } = manifest
const valid = value => typeof value === 'string' && value.trim() && !/[\u0000-\u001f]/u.test(value)
if (!/^[A-Za-z][A-Za-z0-9]{1,23}$/.test(id ?? '') ||
    ![title, description?.ES, description?.EN].every(valid)) throw Error('Invalid album metadata / Metadatos inválidos')
const root = resolve(dirname(fileURLToPath(import.meta.url)), '..')
const mod = 'RMAlbum' + id
const tracks = readdirSync(library).filter(f => /\.(flac|wav|ogg|mp3|m4a|opus|webm)$/i.test(f)).sort().map(file => {
    const match = /^(\d{3}) - (.+)\.[^.]+$/.exec(file)
    if (!match || !valid(match[2])) throw Error('Expected / Se espera 001 - Title.flac: ' + file)
    return { key: id + match[1], name: match[2], src: resolve(library, file) }
})
if (!tracks.length || new Set(tracks.map(t => t.key)).size !== tracks.length ||
    (count != null && count !== tracks.length)) throw Error('Missing or duplicate tracks / Faltan temas o hay duplicados')
const dest = resolve(output, mod)
if (existsSync(dest)) throw Error('Output exists / Destino existente: ' + dest)
mkdirSync(output, {recursive:true})
const stage = mkdtempSync(join(resolve(output), '.album-'))
const base = join(stage, 'Contents/mods', mod, '42')
const media = join(base, 'media')
const sound = join(media, 'sound')
const shared = join(media, 'lua/shared')
for (const dir of [sound, join(media, 'scripts'), ...['ES','EN'].map(lang => join(shared, 'Translate', lang))])
    mkdirSync(dir, {recursive:true})
const cover = join(dirname(config), 'cover.png')
copyFileSync(cover, join(base, 'poster.png'))
execFileSync('ffmpeg', ['-v','error','-i',cover,'-vf','scale=256:256:flags=lanczos','-frames:v','1',join(stage,'preview.png')])
const write = (path, lines) => writeFileSync(path, lines.join('\n') + '\n')
const name = 'Radio Magic - ' + title
write(join(base, 'mod.info'), ['name='+name, 'id='+mod, 'require=RadioMagic', 'versionMin=42.23', 'poster=poster.png',
    'description='+description.ES+' / '+description.EN])
write(join(stage,'workshop.txt'), [
    'version=1',
    'title='+name,
    'description='+description.EN,
    'description=',
    'description=[b]Requires Radio Magic for Project Zomboid 42.23+.[/b] Enable the core mod first, then this pack. Analog Acoustics is optional.',
    'description=Adds '+tracks.length+' collectible CD'+(tracks.length === 1 ? '' : 's')+' to the loot tables and the 99.4 FM playlist. Play a disc in a portable deck, car or compatible radio.',
    'description=Use the same pack version on the server and every client. Late listeners join at the next segment. Eject discs before removing the pack.',
    'description=Avoid enabling duplicate local and Workshop copies. Restart the game after updating the catalog.',
    'description=Mod ID — '+mod,
    'tags=',
    'visibility=private'
])
if (!rendered && existsSync(join(root, 'Cargo.toml'))) execFileSync('cargo',['+stable','build','--locked','--release'],{cwd:root,stdio:'inherit'})
const scripts = ['module Base','{']
const modes = ['Clean', 'Radio', 'Tape', 'Stereo', 'Bass', 'Far']
const reverbFor = mode => mode === 'Clean' ? [0.55, 24] : mode === 'Bass' ? [0.72, 32] : mode === 'Far' ? [0.88, 45] : [0.68, 28]
for (const {key,src} of tracks) {
    const stem = 'RM_' + key
    if (!rendered) execFileSync(join(root,'tools/render-track.sh'),[src,join(sound,stem)],{cwd:root,stdio:'inherit'})
    scripts.push('    item RMTape_'+key,'    {','        DisplayCategory = Entertainment,','        ItemType = base:normal,',
        '        Weight = 0.1,','        Icon = Disc,','        WorldStaticModel = Disk,','    }')
    for (const mode of modes) {
        const clip = stem + '_' + mode
        const file = clip + '.ogg'
        const [reverb, rmax] = reverbFor(mode)
        if (rendered) copyFileSync(join(rendered,file), join(sound,file))
        scripts.push('    sound '+clip,'    {','        category = RadioMagic,','        is3D = true,','        clip',
            '        {','            file = media/sound/'+file+',','            distanceMin = 8,','            distanceMax = 45,',
            '            reverbFactor = '+reverb+',','            reverbMaxRange = '+rmax+',','        }','    }')
    }
}
write(join(media,'scripts',mod+'.txt'), [...scripts,'}'])
write(join(shared,mod+'.lua'), ['require "RMAlbums"','RadioMagicRegisterAlbum("'+id+'", {',
    ...tracks.map(t => '    "'+t.key+'",'), '})'])
for (const lang of ['ES','EN']) {
    const names = Object.fromEntries(tracks.map(t => ['Base.RMTape_'+t.key, 'Radio Magic CD - '+(manifest.translations?.[t.key.slice(-3)]?.[lang] ?? t.name)]))
    write(join(shared,'Translate',lang,'ItemName.json'),[JSON.stringify(names,null,2)])
}
writeDurations(media,mod)
renameSync(stage,dest)
console.log(dest)
