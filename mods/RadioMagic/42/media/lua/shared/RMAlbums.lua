require "RMTracks"

-- Register a complete album before loot, UI and convoy read the shared list.
local albums = {}
function RadioMagicRegisterAlbum(key, ids)
    if albums[key] then return end
    local seen = {}
    for _,id in ipairs(RadioMagicTracks) do seen[id] = true end
    for _,id in ipairs(ids) do
        if seen[id] or not string.match(id, "^%w+$") then
            error("Radio Magic: invalid or duplicate track ID " .. tostring(id))
        end
        seen[id] = true
    end
    for _,id in ipairs(ids) do table.insert(RadioMagicTracks, id) end
    albums[key] = true
end
