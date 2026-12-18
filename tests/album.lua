local base, pack, key, count = arg[1], arg[2], arg[3], tonumber(arg[4])
package.path=base.."/42/media/lua/shared/?.lua;"..package.path
require "RMTracks"
local first = #RadioMagicTracks
local file = pack.."/42/media/lua/shared/RMAlbum"..key..".lua"
dofile(file)
dofile(file)
assert(#RadioMagicTracks == first+count)
for i=1,count do assert(RadioMagicTracks[first+i] == key..string.format("%03d",i)) end
assert(not pcall(RadioMagicRegisterAlbum, "Conflict", {"Unique",RadioMagicTracks[first+1]}))
assert(#RadioMagicTracks==first+count)
print("OK",first,"+",count,"tracks and duplicate protection")
