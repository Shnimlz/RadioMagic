if not isClient() then return end
require "RMBroadcast"
local B = RMBroadcast

local stations = {}
local pending, host, notice
local nextCheck, nextSync = 0, 0
B.revision = 0
B.synced = false

-- The Java receiver is optional. It only sees frequency and public online ID.
local function clear()
    stations = {}
    if RMBroadcastReset then RMBroadcastReset() end
    B.revision = B.revision + 1
end

local function reset()
    clear()
    pending, host, notice = nil, nil, nil
    nextCheck, nextSync, B.synced = 0, 0, false
end

local function update(channel, row)
    if not B.channel(channel) or type(row) ~= "table" or not B.integer(row.owner, -1, 32767) then return end
    local occupied = row.owner >= 0 or row.permanent == true
    stations[channel] = occupied and row or nil
    if RMBroadcastStation then RMBroadcastStation(channel, occupied and row.owner or -2) end
    if host and host.channel == channel and row.owner ~= host.player:getOnlineID() then host = nil end
    if pending and pending.channel == channel and row.owner == pending.player:getOnlineID() then
        host, pending = pending, nil
    end
    B.revision = B.revision + 1
end

function B.station(channel)
    return stations[channel]
end

function B.message(channel)
    if pending and pending.channel == channel then return "Requesting" end
    if notice and notice.channel == channel and getTimestampMs() < notice.untilTime then return notice.code end
end

local function sendStop(session, mute)
    local data = session.device:getDeviceData()
    if mute and data and data:getChannel() == session.channel then data:setMicIsMuted(true) end
    sendClientCommand(session.player, B.module, "stop", {channel=session.channel})
    host = nil
end

function B.request(player, device, command)
    local channel = device:getDeviceData():getChannel()
    notice = nil
    if command == "stop" then
        sendStop(host or {player=player, device=device, channel=channel}, true)
        return
    end
    if pending then return end
    local args = {channel=channel}
    if instanceof(device, "Radio") then
        args.item = device:getID()
    else
        local square = device:getSquare()
        if not square then return end
        args.x, args.y, args.z = square:getX(), square:getY(), square:getZ()
        args.index = device:getObjectIndex()
    end
    if command == "start" then
        if B.ready(device:getDeviceData(), channel, true) then return end
        pending = {player=player, device=device, channel=channel, sent=getTimestampMs()}
    end
    sendClientCommand(player, B.module, command, args)
end

Events.OnServerCommand.Add(function(module, command, args)
    if module ~= B.module or type(args) ~= "table" then return end
    if command == "snapshot" and type(args.rows) == "table" then
        if args.first then clear() end
        for channel, row in pairs(args.rows) do update(channel, row) end
        B.synced = args.last == true
        if B.synced and pending and pending.reconciling then pending = nil end
    elseif command == "station" then
        update(args.channel, args)
    elseif command == "reply" then
        if pending and pending.channel == args.channel then pending = nil end
        notice = {channel=args.channel, code=args.code, untilTime=getTimestampMs() + 3500}
    end
end)

Events.OnDisconnect.Add(reset)
Events.OnGameStart.Add(reset)
Events.OnTick.Add(function()
    if B.synced and not host and not pending then return end
    local now = getTimestampMs()
    if now < nextCheck then return end
    nextCheck = now + 500
    local player = getSpecificPlayer(0)
    if not player or player:getOnlineID() < 0 then return end
    if pending and not pending.reconciling and now - pending.sent > 5000 then
        -- Keep the device reference until the snapshot confirms or rejects our claim.
        pending.reconciling, B.synced = true, false
    end
    if not B.synced and now >= nextSync then
        nextSync = now + 5000
        sendClientCommand(player, B.module, "sync", {})
    end
    -- Mute is a local preference and is not reliably replicated to the server.
    if host and (host.player ~= player or player:isDead()
        or B.ready(host.device:getDeviceData(), host.channel, true)) then sendStop(host, false) end
end)
