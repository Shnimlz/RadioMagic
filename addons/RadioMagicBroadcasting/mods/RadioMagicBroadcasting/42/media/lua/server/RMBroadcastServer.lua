if not isServer() then return end
require "RMBroadcast"

local B = RMBroadcast
local live, hosts, limits = {}, {}, {}
local reservations
local function loadReservations()
    reservations = ModData.getOrCreate(B.module .. ".Permanent")
end
Events.OnInitGlobalModData.Add(loadReservations)

local function reply(player, channel, code)
    sendServerCommand(player, B.module, "reply", {channel=channel, code=code})
end

local function publish(channel)
    local session = live[channel]
    sendServerCommand(B.module, "station", {
        channel=channel, owner=session and session.id or -1, permanent=reservations[channel] == true
    })
end

-- A joining listener needs a snapshot. All later changes are single-channel deltas.
local function snapshot(player)
    local rows, count, first = {}, 0, true
    local function flush(last)
        sendServerCommand(player, B.module, "snapshot", {first=first, last=last, rows=rows})
        rows, count, first = {}, 0, false
    end
    local function add(channel, permanent)
        -- 24 rows fit in 1,115 bytes with the 42.23 table serializer, before
        -- command/transport headers. Avoid an empty final packet for exact multiples.
        if count == 24 then flush(false) end
        local session = live[channel]
        rows[channel] = {owner=session and session.id or -1, permanent=permanent}
        count = count + 1
    end
    for channel, reserved in pairs(reservations) do
        if reserved == true and B.channel(channel) and not B.protected(channel) then add(channel, true) end
    end
    for channel in pairs(live) do
        if not reservations[channel] then add(channel, false) end
    end
    flush(true)
end

local function release(session)
    live[session.channel] = nil
    hosts[session.player] = nil
    publish(session.channel)
end

local function equipped(player, id)
    if not B.integer(id, -2147483648, 2147483647) then return end
    local item = player:getInventory():getItemById(id)
    if item and item:getContainer() == player:getInventory()
        and item:getEquipWornOrHotbarParent() == player then return item end
end

-- Only use coordinates after checking them against the actual sender.
local function locate(player, args)
    if args.item ~= nil then return equipped(player, args.item) end
    if not B.integer(args.x, -2147483648, 2147483647) or not B.integer(args.y, -2147483648, 2147483647)
        or not B.integer(args.z, -32, 32) or not B.integer(args.index, 0, 65535)
        or not B.near(player, args.x, args.y, args.z) then return end
    local square = getCell():getGridSquare(args.x, args.y, args.z)
    local objects = square and square:getObjects()
    if objects and args.index < objects:size() then
        local obj = objects:get(args.index)
        if instanceof(obj, "IsoRadio") then return obj end
    end
end

local function valid(session)
    local player, device = session.player, session.device
    if getPlayerByOnlineID(session.id) ~= player or player:isDead()
        or (reservations[session.channel] and not B.admin(player)) then return false end
    if session.item then
        if equipped(player, session.item) ~= device then return false end
    else
        local square = device:getSquare()
        if not square or device:getObjectIndex() < 0
            or not B.near(player, square:getX(), square:getY(), square:getZ()) then return false end
    end
    return B.model(device) == session.model and B.ready(device:getDeviceData(), session.channel) == nil
        and getServerOptions():getBoolean("VoiceEnable")
end

local function check(channel)
    local session = live[channel]
    if session and not valid(session) then release(session) end
    return live[channel]
end

local function handle(player, id, command, args)
    local channel = args.channel
    if not B.channel(channel) then return end
    local current = check(channel)

    local admin = B.admin(player)
    if command ~= "start" and not admin then return reply(player, channel, "Denied") end
    if current then return reply(player, channel, "Busy") end
    if reservations[channel] and not admin then return reply(player, channel, "Reserved") end
    local device = locate(player, args)
    local model = device and B.model(device)
    if not model then return reply(player, channel, "Invalid") end
    local problem = B.ready(device:getDeviceData(), channel)
    if problem then return reply(player, channel, problem) end
    if command == "reserve" or command == "unreserve" then
        if (reservations[channel] == true) == (command == "reserve") then return end
        reservations[channel] = command == "reserve" or nil
        publish(channel)
        return
    end
    if not getServerOptions():getBoolean("VoiceEnable") then return reply(player, channel, "Disabled") end
    if hosts[player] and check(hosts[player].channel) then return reply(player, channel, "Hosting") end
    local session = {id=id, player=player, channel=channel, device=device, model=model, item=args.item}
    live[channel], hosts[player] = session, session
    publish(channel)
end

local commands = {start=true, stop=true, reserve=true, unreserve=true, sync=true}
Events.OnClientCommand.Add(function(module, command, player, args)
    if module ~= B.module or not commands[command] or not player or player:isDead() then return end
    local id = player:getOnlineID()
    if not B.integer(id, 0, 32767) or getPlayerByOnlineID(id) ~= player then return end
    local now = getTimestampMs()
    local limit = limits[player]
    if not limit then limit = {nextCommand=0, nextSync=0} limits[player] = limit end
    if not reservations then loadReservations() end
    if command == "sync" then
        if now < limit.nextSync then return end
        limit.nextSync = now + 4000
        return snapshot(player)
    end
    if type(args) ~= "table" then return end
    if command == "stop" then
        local session = hosts[player]
        if session and session.channel == args.channel then release(session) end
        return
    end
    if now < limit.nextCommand then return end
    limit.nextCommand = now + 250
    handle(player, id, command, args)
end)

-- Connection, device and role are authoritative. No heartbeat or per-listener polling.
local nextCheck, nextCleanup = 0, 0
Events.OnTick.Add(function()
    local now = getTimestampMs()
    if now < nextCheck then return end
    nextCheck = now + 1000
    for channel in pairs(live) do check(channel) end
    if now < nextCleanup then return end
    nextCleanup = now + 30000
    for player, state in pairs(limits) do
        if now >= state.nextCommand and now >= state.nextSync then limits[player] = nil end
    end
end)
