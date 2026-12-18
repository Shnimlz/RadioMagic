if not isServer() then return end
require "RMAcoustics"

-- One active owner per radio. Do not accept positions, loudness, sound
-- paths or recipient lists from clients.
local active = {}
local lastPulse = {}
local graceMs = 3000
local continuation = {}

local function audible(player, car, radius)
    if radius <= 0 or player:isDead() then return false end
    if player:getVehicle() == car then return true end
    local dx = player:getX() - car:getX()
    local dy = player:getY() - car:getY()
    local dz = (player:getZ() - car:getZ()) * 3
    return dx*dx + dy*dy + dz*dz < radius*radius
end

-- Only check the audience that received this track. Late arrivals join the next one.
local function hasAudience(entry, now, volume)
    local car = entry.car
    local radius = RMAcoustics.reach(volume)
    for i=#entry.listeners,1,-1 do
        local p = entry.listeners[i]
        if getPlayerByOnlineID(p:getOnlineID()) ~= p then
            table.remove(entry.listeners, i)
            entry.away[p] = nil
        elseif audible(p, car, radius) then
            entry.away[p] = nil
        else
            entry.away[p] = entry.away[p] or now
            if now-entry.away[p] >= graceMs then
                sendServerCommand(p, "RadioMagic", "stop", entry.msg)
                table.remove(entry.listeners, i)
                entry.away[p] = nil
            end
        end
    end
    if audible(entry.player, car, radius) then
        entry.away[entry.player] = nil
    else
        entry.away[entry.player] = entry.away[entry.player] or now
    end
    local since = entry.away[entry.player]
    if not since or now-since < graceMs then return true end
    if entry.msg.fm then
        for i,p in ipairs(entry.listeners) do
            if not entry.away[p] then
                -- Keep the original token until this segment finishes.
                sendServerCommand(entry.player, "RadioMagic", "idle", entry.msg)
                entry.away[entry.player] = nil
                entry.player, entry.last = p, now
                table.remove(entry.listeners, i)
                sendServerCommand(p, "RadioMagic", "takeover", entry.msg)
                return true
            end
        end
    end
    return #entry.listeners > 0
end

local function announce(entry, cmd)
    for _,p in ipairs(entry.listeners) do
        if getPlayerByOnlineID(p:getOnlineID()) == p then
            sendServerCommand(p, "RadioMagic", cmd, entry.msg)
        end
    end
end

local function finish(id)
    local entry = active[id]
    active[id] = nil
    announce(entry, "stop")
end

local function valid(entry)
    local p, car = entry.player, entry.car
    if not p or p:isDead() or getPlayerByOnlineID(p:getOnlineID()) ~= p then return false end
    if getVehicleById(entry.msg.vehicle) ~= car or not car:getSquare() then return false end
    local part = car:getPartById("Radio")
    if not part or part:getInventoryItem() ~= entry.unit then return false end
    local data = part:getDeviceData()
    if not data or not data:getIsTurnedOn() or data:hasMedia() then return false end
    if entry.msg.fm then
        if data:getChannel() ~= RMAcoustics.fmChannel then return false end
    elseif not p:getInventory():getFirstTypeRecurse("Base.RMTape_" .. entry.msg.track) then
        return false
    end
    return data
end

local function pulse(entry, now, volume)
    if not RMAcoustics.serverNoise() then return end
    local id = entry.msg.vehicle
    if lastPulse[id] and now < lastPulse[id] then return end
    lastPulse[id] = now+4000
    if volume <= 0 then return end
    RMAcoustics.noise(entry.car, volume, RMAcoustics.seal(entry.car), 60)
end

local clips = {}
for _,part in ipairs({"Morning", "Noon", "Afternoon", "Night", "Break"}) do
    clips["FM_" .. part .. "1"] = true
    clips["FM_" .. part .. "2"] = true
end

local function start(p, id, track, token, now, fm, clip, previous, fadeMs)
    if clip ~= nil and (not fm or not clips[clip]) then return false end
    local old = active[id]
    local car = p:getVehicle()
    if not car or id ~= car:getId() then
        local permit = old or continuation[id]
        if not fm or not permit or permit.player ~= p or not permit.msg.fm
            or (not old and now > permit.expires) then return false end
        car = permit.car
        if getVehicleById(id) ~= car then return false end
        local part = car:getPartById("Radio")
        local radio = part and part:getDeviceData()
        if not radio or part:getInventoryItem() ~= permit.unit
            or not audible(p, car, RMAcoustics.reach(radio:getDeviceVolume())) then return false end
    end
    if old then
        if not fm or clip or not old.msg.fm or old.msg.clip or old.player ~= p
            or old.msg.token ~= previous or old.msg.track == track
            or type(fadeMs) ~= "number" or not (fadeMs >= 150 and fadeMs <= 10000)
            or now < old.fadeUntil or not valid(old) then return false end
    elseif previous then return false end
    local part = car:getPartById("Radio")
    local unit = part and part:getInventoryItem()
    if not unit then return false end
    local known = false
    for _,key in ipairs(RadioMagicTracks) do if key == track then known = true break end end
    if not known then return false end
    local entry = {car=car, unit=unit, player=p, last=now, listeners={}, away={},
        msg={vehicle=id, track=track, fm=fm, clip=clip, owner=p:getOnlineID(), token=token}}
    local data = valid(entry)
    if not data then return false end
    entry.fadeUntil = now
    if old then
        entry.msg.previous, entry.msg.fadeMs = previous, fadeMs
        entry.msg.previousOwner = old.msg.owner
        entry.fadeUntil = now + fadeMs
    end
    local volume = data:getDeviceVolume()
    local radius = RMAcoustics.reach(volume)
    local players = getOnlinePlayers()
    for i=0,players:size()-1 do
        local other = players:get(i)
        if other ~= p and audible(other, car, radius) then
            table.insert(entry.listeners, other)
        end
    end
    continuation[id] = nil
    active[id] = entry
    announce(entry, "start")
    if old then announce(old, "stop") end
    pulse(entry, now, volume)
    return true
end

Events.OnClientCommand.Add(function(module, cmd, p, args)
    if module ~= "RadioMagic" or not p or type(args) ~= "table" then return end
    local id, token = args.vehicle, args.token
    if type(id) ~= "number" or type(token) ~= "number" then return end
    local now = getTimestampMs()
    local entry = active[id]
    if cmd == "start" then
        if entry and entry.player == p and entry.msg.token == token then return end
        if not start(p, id, args.track, token, now, args.fm == true, args.clip, args.previous, args.fadeMs) then
            sendServerCommand(p, module, "reject", {vehicle=id, token=token})
        end
    elseif entry and entry.player == p and entry.msg.token == token then
        if cmd == "stop" then
            if entry.msg.fm and valid(entry) then
                entry.expires = now + 6000
                continuation[id] = entry
            end
            finish(id)
        elseif cmd == "alive" and now-entry.last >= 1000 then
            entry.last = now
            announce(entry, "alive")
        end
    elseif cmd == "alive" then
        sendServerCommand(p, module, "reject", {vehicle=id, token=token})
    end
end)

local nextCheck = 0
Events.OnTick.Add(function()
    local now = getTimestampMs()
    if now < nextCheck then return end
    nextCheck = now+1000
    for id,entry in pairs(continuation) do
        if now > entry.expires then continuation[id] = nil end
    end
    for id,at in pairs(lastPulse) do if now >= at then lastPulse[id] = nil end end
    for id,entry in pairs(active) do
        local data = now-entry.last <= 12000 and valid(entry)
        local volume = data and data:getDeviceVolume()
        if not data then
            finish(id)
        elseif not hasAudience(entry, now, volume) then
            sendServerCommand(entry.player, "RadioMagic", "idle", entry.msg)
            finish(id)
        else
            pulse(entry, now, volume)
        end
    end
end)
