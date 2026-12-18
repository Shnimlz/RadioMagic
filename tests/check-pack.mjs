import { readFileSync, readdirSync } from 'node:fs'
import assert from 'node:assert/strict'
import { basename } from 'node:path'
const [dir, expected] = process.argv.slice(2)
const media = dir + '/42/media/'
const text = readFileSync(media+'scripts/'+basename(dir)+'.txt','utf8')
const items = [...text.matchAll(/item (RMTape_(\w+))/g)]
assert.equal(items.length,Number(expected))
const translations = ['ES','EN'].map(lang => JSON.parse(readFileSync(media+'lua/shared/Translate/'+lang+'/ItemName.json')))
const files = new Set(readdirSync(media+'sound'))
assert.equal(files.size, items.length*10)
let seconds = 0
for (const [,item,id] of items) {
    for(const lang of translations) assert.ok(lang['Base.'+item])
    const lengths = new Set()
    for(const suffix of ['Clean','Tape','Radio','Stereo'].flatMap(m=>m==='Clean'?[m]:[m,m+'Cabin',m+'Far'])){
        const name='RM_'+id+'_'+suffix
        assert.ok(text.includes('sound '+name+'\n') && text.includes('file = media/sound/'+name+'.ogg,'))
        assert.ok(files.delete(name+'.ogg'))
        const data=readFileSync(media+'sound/'+name+'.ogg')
        assert.equal(data.toString('ascii',0,4),'OggS')
        assert.equal(data.readUInt32LE(data.indexOf('vorbis')+11),48000)
        const tail=data.lastIndexOf('OggS')
        assert.ok(data[tail+5]&4)
        lengths.add(Number(data.readBigUInt64LE(tail+6)))
    }
    assert.equal(lengths.size,1)
    const [samples]=lengths
    assert.ok(samples>0)
    seconds+=samples/48000
}
console.log(items.length,'CDs,',items.length*10,'OGGs,',seconds.toFixed(1),'seconds')
