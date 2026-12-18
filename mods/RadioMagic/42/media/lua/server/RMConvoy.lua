if not isServer() then return end
require "RMAcoustics"

-- One active owner per radio. Do not accept positions, loudness, sound
-- paths or recipient lists from clients.
local active = {}
local lastPulse = {}
local lastDamage = {}
local graceMs = 3000
local continuation = {}

local STATE_TTL_MS = 60000
local PLAYER_CMD_BURST, PLAYER_CMD_RATE = 12, 3 / 1000
local PLAYER_START_BURST, PLAYER_START_RATE = 6, 1 / 1000
local PLAYER_REJECT_BURST, PLAYER_REJECT_RATE = 4, 1 / 1000
local VEHICLE_START_BURST, VEHICLE_START_RATE = 6, 1 / 1000
local GLOBAL_CMD_BURST, GLOBAL_CMD_RATE = 300, 150 / 1000
local GLOBAL_START_BURST, GLOBAL_START_RATE = 60, 25 / 1000
local GLOBAL_REJECT_BURST, GLOBAL_REJECT_RATE = 40, 15 / 1000

local playerState = {}
local vehicleState = {}
local globalState = {
    cmd = GLOBAL_CMD_BURST, cmdAt = 0,
    start = GLOBAL_START_BURST, startAt = 0,
    reject = GLOBAL_REJECT_BURST, rejectAt = 0,
}

local knownTracks, knownSource, knownCount = {}, nil, -1

local srvDbg = {
    winStart = 0,
    winWorkMs = 0,
    winCmds = 0,
    rateMsPerSec = 0,
    cmdsPerMin = 0,
    peakMs = 0,
    peakAt = 0,
    lastLog = 0,
}

local function debugEnabled()
    if getDebug then return getDebug() == true end
    if isDebugEnabled then return isDebugEnabled() == true end
    return false
end

local function recordServerWork(dt, now, isCmd)
    if dt < 0 then dt = 0 end
    if isCmd then srvDbg.winCmds = srvDbg.winCmds + 1 end
    if srvDbg.winStart == 0 or now < srvDbg.winStart then
        srvDbg.winStart = now
        srvDbg.winWorkMs = dt
    else
        srvDbg.winWorkMs = srvDbg.winWorkMs + dt
        local span = now - srvDbg.winStart
        if span >= 10000 then
            srvDbg.rateMsPerSec = srvDbg.winWorkMs * 1000 / span
            srvDbg.cmdsPerMin = srvDbg.winCmds * 60000 / span
            srvDbg.winStart = now
            srvDbg.winWorkMs = 0
            srvDbg.winCmds = 0
        end
    end
    if dt >= srvDbg.peakMs or now - srvDbg.peakAt >= 30000 or now < srvDbg.peakAt then
        srvDbg.peakMs = dt
        srvDbg.peakAt = now
    end
end

function RadioMagicServerStats()
    local sessions, listeners, pBuckets, vBuckets = 0, 0, 0, 0
    for _, entry in pairs(active) do
        sessions = sessions + 1
        listeners = listeners + #entry.listeners
    end
    for _ in pairs(playerState) do pBuckets = pBuckets + 1 end
    for _ in pairs(vehicleState) do vBuckets = vBuckets + 1 end
    return {
        luaMsPerSec = srvDbg.rateMsPerSec,
        luaCpuPct = srvDbg.rateMsPerSec / 10,
        peakMs = srvDbg.peakMs,
        cmdsPerMin = srvDbg.cmdsPerMin,
        sessions = sessions,
        listeners = listeners,
        playerBuckets = pBuckets,
        vehicleBuckets = vBuckets,
    }
end

local function finiteNumber(v)
    return type(v) == "number" and v == v and v ~= math.huge and v ~= -math.huge
end

local function finiteInt(v)
    return finiteNumber(v) and math.floor(v) == v and v >= -9007199254740991 and v <= 9007199254740991
end

local function finiteInt32(v)
    return finiteNumber(v) and math.floor(v) == v and v >= -2147483648 and v <= 2147483647
end

local function isKnownTrack(track)
    if type(track) ~= "string" then return false end
    local total = #RadioMagicTracks
    if knownSource ~= RadioMagicTracks or total ~= knownCount then
        knownTracks = {}
        for _, key in ipairs(RadioMagicTracks) do
            knownTracks[key] = true
        end
        knownSource = RadioMagicTracks
        knownCount = total
    end
    return knownTracks[track] == true
end

local function takeToken(state, tokensKey, updatedKey, cap, ratePerMs, now)
    local elapsed = now - state[updatedKey]
    local tokens = state[tokensKey]
    if elapsed > 0 then
        tokens = math.min(cap, tokens + elapsed * ratePerMs)
    end
    state[updatedKey] = now
    if tokens < 1 then
        state[tokensKey] = tokens
        return false
    end
    state[tokensKey] = tokens - 1
    return true
end

local function playerBucket(pid, now)
    local ps = playerState[pid]
    if not ps then
        ps = {
            cmd = PLAYER_CMD_BURST, cmdAt = now,
            start = PLAYER_START_BURST, startAt = now,
            reject = PLAYER_REJECT_BURST, rejectAt = now,
            seen = now,
        }
        playerState[pid] = ps
    else
        ps.seen = now
    end
    return ps
end

local function vehicleBucket(vid, now)
    local vs = vehicleState[vid]
    if not vs then
        vs = { start = VEHICLE_START_BURST, startAt = now, seen = now }
        vehicleState[vid] = vs
    else
        vs.seen = now
    end
    return vs
end

local function hasCarPermit(p, id, fm, now)
    local car = getVehicleById(id)
    if not car then return false end
    local entry = active[id]
    if entry and entry.player ~= p then return false end
    if p:getVehicle() == car then
        if fm and not entry and not continuation[id] and car.getDriver then
            local driver = car:getDriver()
            if driver and driver ~= p then return false end
        end
        return true
    end
    local permit = entry or continuation[id]
    return fm and permit ~= nil and permit.player == p and permit.msg.fm
        and (entry ~= nil or now <= permit.expires)
end

local function sendReject(p, ps, module, id, token, now)
    if not takeToken(ps, "reject", "rejectAt", PLAYER_REJECT_BURST, PLAYER_REJECT_RATE, now) then return end
    if not takeToken(globalState, "reject", "rejectAt", GLOBAL_REJECT_BURST, GLOBAL_REJECT_RATE, now) then return end
    sendServerCommand(p, module, "reject", {vehicle=id, token=token})
end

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
                local msg = entry.msg
                sendServerCommand(p, "RadioMagic", "takeover", {
                    vehicle=msg.vehicle, token=msg.token, owner=msg.owner, fm=true,
                    track=msg.track, clip=msg.clip, seed=entry.seed, avoid=entry.avoid,
                    left=entry.left, played=entry.played
                })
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

local function start(p, id, track, token, now, fm, clip, previous, fadeMs, cursor)
    if clip ~= nil and (not fm or not clips[clip]) then return false end
    if not isKnownTrack(track) then return false end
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
    elseif fm and not old and not continuation[id] and car.getDriver then
        local driver = car:getDriver()
        if driver and driver ~= p then return false end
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
    local entry = {car=car, unit=unit, player=p, last=now, listeners={}, away={},
        msg={vehicle=id, track=track, fm=fm, clip=clip, owner=p:getOnlineID(), token=token}}
    local data = valid(entry)
    if not data then return false end
    -- Keep validated numbers server-side. Only the next owner needs them.
    if fm and finiteInt(cursor.seed) and cursor.seed >= 1 and cursor.seed <= 1000000000
        and finiteInt(cursor.left) and cursor.left >= 0 and cursor.left <= #RadioMagicTracks
        and finiteInt32(cursor.played) and cursor.played >= 0
        and (cursor.avoid == nil or (finiteInt(cursor.avoid) and cursor.avoid >= 1
            and cursor.avoid <= #RadioMagicTracks)) then
        entry.seed, entry.avoid = cursor.seed, cursor.avoid
        entry.left, entry.played = cursor.left, cursor.played
    end
    entry.fadeUntil = now
    if old then
        entry.msg.previous, entry.msg.fadeMs = previous, fadeMs
        entry.msg.previousOwner = old.msg.owner
        entry.fadeUntil = now + fadeMs
    end
    local volume = data:getDeviceVolume()
    local radius = RMAcoustics.reach(volume)
    local players = getOnlinePlayers()
    if players then
        for i=0,players:size()-1 do
            local other = players:get(i)
            if other ~= p and audible(other, car, radius) then
                table.insert(entry.listeners, other)
            end
        end
    end
    continuation[id] = nil
    active[id] = entry
    announce(entry, "start")
    if old then announce(old, "stop") end
    pulse(entry, now, volume)
    return true
end

local function handleClientCommand(cmd, p, args)
    if not p or type(cmd) ~= "string" or type(args) ~= "table" then return end
    if cmd ~= "start" and cmd ~= "stop" and cmd ~= "alive" then return end
    local id, token = args.vehicle, args.token
    if not finiteInt32(id) or not finiteInt(token) then return end
    local pid = p:getOnlineID()
    if not finiteInt32(pid) or getPlayerByOnlineID(pid) ~= p then return end
    if cmd == "start" then
        if type(args.track) ~= "string" or #args.track == 0 or #args.track > 128 then return end
        if args.fm ~= nil and type(args.fm) ~= "boolean" then return end
        if args.clip ~= nil and (type(args.clip) ~= "string" or #args.clip > 64) then return end
        if args.previous ~= nil and not finiteInt(args.previous) then return end
        if args.fadeMs ~= nil and not finiteNumber(args.fadeMs) then return end
    end
    local now = getTimestampMs()
    local ps = playerBucket(pid, now)
    if not takeToken(ps, "cmd", "cmdAt", PLAYER_CMD_BURST, PLAYER_CMD_RATE, now) then return end
    local entry = active[id]
    if cmd == "start" then
        if entry and entry.player == p and entry.msg.token == token then return end
        if not takeToken(ps, "start", "startAt", PLAYER_START_BURST, PLAYER_START_RATE, now) then return end
        if not takeToken(globalState, "cmd", "cmdAt", GLOBAL_CMD_BURST, GLOBAL_CMD_RATE, now) then return end
        if not hasCarPermit(p, id, args.fm == true, now) then
            sendReject(p, ps, "RadioMagic", id, token, now)
            return
        end
        local vs = vehicleBucket(id, now)
        if not takeToken(vs, "start", "startAt", VEHICLE_START_BURST, VEHICLE_START_RATE, now) then return end
        if not takeToken(globalState, "start", "startAt", GLOBAL_START_BURST, GLOBAL_START_RATE, now) then return end
        if not start(p, id, args.track, token, now, args.fm == true, args.clip, args.previous, args.fadeMs, args) then
            sendReject(p, ps, "RadioMagic", id, token, now)
        end
    elseif entry and entry.player == p and entry.msg.token == token then
        if cmd == "stop" then
            if entry.msg.fm and valid(entry) then
                entry.expires = now + 6000
                continuation[id] = entry
            end
            finish(id)
        elseif cmd == "alive" and now-entry.last >= 1000 then
            if not takeToken(globalState, "cmd", "cmdAt", GLOBAL_CMD_BURST, GLOBAL_CMD_RATE, now) then return end
            entry.last = now
            announce(entry, "alive")
        end
    elseif cmd == "alive" then
        if not takeToken(globalState, "cmd", "cmdAt", GLOBAL_CMD_BURST, GLOBAL_CMD_RATE, now) then return end
        sendReject(p, ps, "RadioMagic", id, token, now)
    end
end

Events.OnClientCommand.Add(function(module, cmd, p, args)
    if module ~= "RadioMagic" then return end
    if not debugEnabled() then
        handleClientCommand(cmd, p, args)
        return
    end
    local t0 = getTimestampMs()
    handleClientCommand(cmd, p, args)
    local t1 = getTimestampMs()
    recordServerWork(t1 - t0, t1, true)
end)

local nextCheck = 0
Events.OnTick.Add(function()
    local now = getTimestampMs()
    if now < nextCheck then return end
    nextCheck = now+1000
    local isDbg = debugEnabled()
    local t0 = isDbg and now or nil
    for id,entry in pairs(continuation) do
        if now > entry.expires then continuation[id] = nil end
    end
    for id,at in pairs(lastPulse) do if now >= at then lastPulse[id] = nil end end
    for id,at in pairs(lastDamage) do if now - at >= 60000 then lastDamage[id] = nil end end
    for pid,ps in pairs(playerState) do
        if now - ps.seen >= STATE_TTL_MS then playerState[pid] = nil end
    end
    for vid,vs in pairs(vehicleState) do
        if now - vs.seen >= STATE_TTL_MS then vehicleState[vid] = nil end
    end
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
            if RMAcoustics.serverDestroyVehicles() then
                RMAcoustics.damageNearbyVehicle(entry.car, now, lastDamage, id, volume)
            end
        end
    end
    if t0 then
        local t1 = getTimestampMs()
        recordServerWork(t1 - t0, t1, false)
        if t1 - srvDbg.lastLog >= 30000 or t1 < srvDbg.lastLog then
            local st = RadioMagicServerStats()
            if st.sessions > 0 or st.cmdsPerMin > 0 or srvDbg.winCmds > 0 then
                srvDbg.lastLog = t1
                print(string.format(
                    "[RadioMagic DBG] Server Lua: %.1fms/s (%.2f%%) pk %dms | sess=%d listeners=%d buckets=%d+%d",
                    st.luaMsPerSec, st.luaCpuPct, st.peakMs, st.sessions, st.listeners, st.playerBuckets, st.vehicleBuckets
                ))
            end
        end
    end
end)
