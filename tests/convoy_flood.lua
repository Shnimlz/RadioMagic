local base = "mods/RadioMagic/42/media/lua/"
local hooks = {}
local clock = 1000000

function getTimestampMs() return clock end
function isServer() return true end
function isClient() return false end

SandboxVars = { RadioMagic = { ZombieAttraction = true, LowCPU = true } }
Events = setmetatable({}, {
    __index = function(_, event)
        return { Add = function(callback) hooks[event] = callback end }
    end
})

dofile(base .. "shared/RMTracks.lua")
dofile(base .. "shared/RMAcoustics.lua")
package.loaded.RMAcoustics = true

local noises = 0
function addSound() noises = noises + 1 end

local playersById = {}
local playerList = {}
local onlineCalls = 0

local onlinePlayersProxy = {}
function onlinePlayersProxy:size() return #playerList end
function onlinePlayersProxy:get(i) return playerList[i + 1] end

function getOnlinePlayers()
    onlineCalls = onlineCalls + 1
    return onlinePlayersProxy
end

function getPlayerByOnlineID(id)
    return playersById[id]
end

local sentByCmd = { start = 0, stop = 0, alive = 0, reject = 0, idle = 0, takeover = 0 }
local sentTotal = 0
local lastSentTo = {}
function sendServerCommand(to, mod, cmd, args)
    assert(mod == "RadioMagic")
    sentTotal = sentTotal + 1
    sentByCmd[cmd] = (sentByCmd[cmd] or 0) + 1
    local id = to:getOnlineID()
    lastSentTo[id] = cmd
end

local vehicles = {}
function getVehicleById(id)
    return vehicles[id]
end

local function makeRadio(channel, volume)
    return {
        on = true,
        volume = volume or 1.0,
        channel = channel or RMAcoustics.fmChannel,
        media = false,
        getIsTurnedOn = function(self) return self.on end,
        hasMedia = function(self) return self.media end,
        getChannel = function(self) return self.channel end,
        getDeviceVolume = function(self) return self.volume end,
    }
end

local function makeCar(id, x, radio)
    local unit = { id = id }
    local part = {
        getInventoryItem = function() return unit end,
        getDeviceData = function() return radio end,
    }
    local car = {
        x = x or 0,
        getId = function() return id end,
        getX = function(self) return self.x end,
        getY = function() return 0 end,
        getZ = function() return 0 end,
        getSquare = function() return true end,
        getPartCount = function() return 0 end,
        getPartById = function(_, name)
            if name == "Radio" then return part end
            return nil
        end,
    }
    vehicles[id] = car
    return car, unit
end

local function makePlayer(id, x, car)
    local inv = {
        getFirstTypeRecurse = function() return true end,
    }
    local p = {
        id = id,
        x = x or 0,
        car = car,
        getOnlineID = function(self) return self.id end,
        getX = function(self) return self.x end,
        getY = function() return 0 end,
        getZ = function() return 0 end,
        getVehicle = function(self) return self.car end,
        getInventory = function() return inv end,
        isDead = function() return false end,
    }
    playersById[id] = p
    table.insert(playerList, p)
    return p
end

dofile(base .. "server/RMConvoy.lua")

local baseline = (arg[1] == "--baseline")

local function resetCounters()
    sentTotal = 0
    for k in pairs(sentByCmd) do sentByCmd[k] = 0 end
    onlineCalls = 0
    noises = 0
    lastSentTo = {}
end

local function cmd(name, p, args)
    hooks.OnClientCommand("RadioMagic", name, p, args)
end

-- World setup: 100 players, 30 listeners near vehicle 1000, 19 other convoy cars, 5 attackers
local attackerCar = makeCar(1000, 0, makeRadio(RMAcoustics.fmChannel, 1.0))
local attacker = makePlayer(1, 0, attackerCar)
for i = 2, 31 do
    makePlayer(i, 5, nil) -- 30 nearby listeners
end
local legitDrivers = {}
local legitCars = {}
for i = 1, 19 do
    local cid = 2000 + i
    local c = makeCar(cid, 500 + i * 100, makeRadio(RMAcoustics.fmChannel, 1.0))
    local d = makePlayer(100 + i, 500 + i * 100, c)
    -- Give each convoy 1 nearby listener
    makePlayer(200 + i, 500 + i * 100 + 3, nil)
    table.insert(legitDrivers, d)
    table.insert(legitCars, c)
end
local extraAttackers = {}
for i = 1, 4 do
    local c = makeCar(3000 + i, 5000 + i * 100, makeRadio(RMAcoustics.fmChannel, 1.0))
    local a = makePlayer(500 + i, 5000 + i * 100, c)
    makePlayer(600 + i, 5000 + i * 100 + 2, nil)
    makePlayer(610 + i, 5000 + i * 100 + 3, nil)
    table.insert(extraAttackers, { player = a, car = c, vehicle = 3000 + i })
end
while #playerList < 100 do
    makePlayer(1000 + #playerList, 9000, nil)
end

-- 1. Unauthenticated alive flood (reject amplification)
resetCounters()
local t0 = os.clock()
for i = 1, 10000 do
    cmd("alive", attacker, { vehicle = 999999, token = i })
end
local dt1 = (os.clock() - t0) * 1000
print(string.format("[1] Unauth alive x10000: rejects=%d total_sent=%d cpu=%.2fms",
    sentByCmd.reject, sentTotal, dt1))
if not baseline then
    assert(sentByCmd.reject <= 5, "reject flood not throttled: " .. sentByCmd.reject)
end

-- 2. Authenticated start+stop cycling flood with 30 listeners (1->N amplification)
clock = clock + 10000
hooks.OnTick()
resetCounters()
local t1 = os.clock()
for i = 1, 500 do
    cmd("start", attacker, { vehicle = 1000, track = RadioMagicTracks[1], token = i, fm = true })
    cmd("stop", attacker, { vehicle = 1000, token = i })
end
local dt2 = (os.clock() - t1) * 1000
print(string.format("[2] Auth start+stop x500 (30 listeners): starts=%d stops=%d total_sent=%d online_scans=%d cpu=%.2fms",
    sentByCmd.start, sentByCmd.stop, sentTotal, onlineCalls, dt2))
if not baseline then
    assert(sentByCmd.start <= 300 and onlineCalls <= 10,
        string.format("start+stop amplification not throttled: starts=%d scans=%d", sentByCmd.start, onlineCalls))
end

-- 3. Invalid start flood (reject + track validation)
clock = clock + 10000
hooks.OnTick()
resetCounters()
local t2 = os.clock()
for i = 1, 10000 do
    cmd("start", attacker, { vehicle = 1000, track = "nonexistent_" .. (i % 10), token = 50000 + i })
end
local dt3 = (os.clock() - t2) * 1000
print(string.format("[3] Invalid start x10000: rejects=%d total_sent=%d cpu=%.2fms",
    sentByCmd.reject, sentTotal, dt3))
if not baseline then
    assert(sentByCmd.reject <= 5, "invalid start reject flood not throttled: " .. sentByCmd.reject)
end

-- 4. Malformed / NaN / Inf arguments
clock = clock + 10000
hooks.OnTick()
resetCounters()
local malformed = {
    { "start", { vehicle = 0/0, token = 1, track = RadioMagicTracks[1] } },
    { "start", { vehicle = 1000, token = 0/0, track = RadioMagicTracks[1] } },
    { "start", { vehicle = math.huge, token = 1, track = RadioMagicTracks[1] } },
    { "start", { vehicle = 1e15, token = 1, track = RadioMagicTracks[1] } },
    { "start", { vehicle = 1000, token = 1e16, track = RadioMagicTracks[1] } },
    { "start", { vehicle = 1000.5, token = 1, track = RadioMagicTracks[1] } },
    { "start", { vehicle = 1000, token = 1, track = 12345 } },
    { "start", { vehicle = 1000, token = 1, track = {} } },
    { "start", { vehicle = 1000, token = 1, track = RadioMagicTracks[1], fm = true, clip = 0/0 } },
    { "start", { vehicle = 1000, token = 1, track = RadioMagicTracks[1], fm = "yes" } },
    { "start", { vehicle = 1000, token = 1, track = RadioMagicTracks[1], previous = 0/0, fadeMs = 1000 } },
    { "start", { vehicle = 1000, token = 1, track = RadioMagicTracks[1], previous = 1, fadeMs = 0/0 } },
    { "alive", { vehicle = 0/0, token = 1 } },
    { "stop",  { vehicle = 1000, token = 0/0 } },
    { "evil",  { vehicle = 1000, token = 1 } },
    { "start", "not_a_table" },
}
local errors = 0
for _, case in ipairs(malformed) do
    local ok, err = pcall(cmd, case[1], attacker, case[2])
    if not ok then
        errors = errors + 1
        print("  MALFORMED ERROR (" .. case[1] .. "): " .. tostring(err))
    end
end
print(string.format("[4] Malformed fuzz (%d cases): errors=%d total_sent=%d", #malformed, errors, sentTotal))
if not baseline then
    assert(errors == 0 and sentTotal == 0, "malformed input caused error or response")
end

-- 5. High-concurrency fairness: 19 legit convoys active while 5 attackers flood 40000 cmds over 4s
clock = clock + 15000
hooks.OnTick()
resetCounters()
for i, d in ipairs(legitDrivers) do
    cmd("start", d, { vehicle = 2000 + i, track = RadioMagicTracks[1], token = 70000 + i, fm = true })
end
assert(sentByCmd.start == 19, "legit convoy starts failed: " .. sentByCmd.start)
resetCounters()
local legitAlives = 0
for sec = 1, 4 do
    clock = clock + 1000
    -- 5 attackers blast 2000 cmds each per second (40,000 total)
    for j = 1, 2000 do
        cmd("alive", attacker, { vehicle = 999999, token = sec * 10000 + j })
        for _, a in ipairs(extraAttackers) do
            cmd("start", a.player, { vehicle = a.vehicle, track = RadioMagicTracks[1], token = sec * 10000 + j, fm = true })
            cmd("stop", a.player, { vehicle = a.vehicle, token = sec * 10000 + j })
        end
    end
    -- Every 4s (or every 1s staggered), legit drivers send heartbeats
    for i, d in ipairs(legitDrivers) do
        if (i + sec) % 2 == 0 then
            cmd("alive", d, { vehicle = 2000 + i, token = 70000 + i })
            legitAlives = legitAlives + 1
        end
    end
    hooks.OnTick()
end
print(string.format("[5] Mixed load (40k flood + %d legit alives): sent_alive=%d sent_start=%d sent_reject=%d",
    legitAlives, sentByCmd.alive, sentByCmd.start, sentByCmd.reject))
if not baseline then
    assert(sentByCmd.alive == legitAlives,
        string.format("legit alives dropped under flood! expected=%d got=%d", legitAlives, sentByCmd.alive))
end
for i, d in ipairs(legitDrivers) do
    cmd("stop", d, { vehicle = 2000 + i, token = 70000 + i })
end

-- 6. Global circuit breaker under 50-bot distributed flood, then recovery
clock = clock + 15000
hooks.OnTick()
local bots = {}
for i = 1, 50 do
    local c = makeCar(4000 + i, 8000 + i * 100, makeRadio(RMAcoustics.fmChannel, 1.0))
    local b = makePlayer(2000 + i, 8000 + i * 100, c)
    makePlayer(3000 + i, 8000 + i * 100 + 2, nil)
    table.insert(bots, { player = b, vehicle = 4000 + i })
end
resetCounters()
for round = 1, 5 do
    for _, b in ipairs(bots) do
        cmd("start", b.player, { vehicle = b.vehicle, track = RadioMagicTracks[1], token = 80000 + round, fm = true })
        cmd("stop", b.player, { vehicle = b.vehicle, token = 80000 + round })
    end
end
print(string.format("[6] Distributed 50-bot burst (500 cmds): starts=%d stops=%d total_sent=%d",
    sentByCmd.start, sentByCmd.stop, sentTotal))
if not baseline then
    assert(sentByCmd.start < 250, "global circuit breaker did not cap distributed burst: " .. sentByCmd.start)
end
-- Recovery after cooldown & remote vehicle bucket isolation
clock = clock + 10000
hooks.OnTick()
resetCounters()
for i = 1, 20 do
    cmd("start", attacker, { vehicle = 2001, track = RadioMagicTracks[1], token = 89000 + i, fm = true })
end
resetCounters()
cmd("start", legitDrivers[1], { vehicle = 2001, track = RadioMagicTracks[1], token = 90001, fm = true })
print(string.format("[6b] Post-burst recovery + vehicle bucket isolation: legit_start=%d", sentByCmd.start))
if not baseline then
    assert(sentByCmd.start == 1, "legit convoy blocked or starved by remote attacker: " .. sentByCmd.start)
end
cmd("stop", legitDrivers[1], { vehicle = 2001, token = 90001 })

-- 7. Memory / TTL pruning check for 2000 transient players & vehicles
local memBefore = collectgarbage("count")
for i = 1, 2000 do
    local tp = {
        getOnlineID = function() return 50000 + i end,
        getVehicle = function() return nil end,
        isDead = function() return false end,
    }
    playersById[50000 + i] = tp
    cmd("alive", tp, { vehicle = 60000 + i, token = 1 })
    playersById[50000 + i] = nil
end
clock = clock + 70000
hooks.OnTick()
collectgarbage("collect")
local memAfter = collectgarbage("count")
print(string.format("[7] Transient 2000 IDs + TTL prune: mem_before=%.1fKB mem_after=%.1fKB", memBefore, memAfter))
if not baseline then
    assert(memAfter - memBefore < 250, "rate limiter state leaked memory: " .. (memAfter - memBefore))
end
print("DONE convoy_flood.lua" .. (baseline and " (baseline)" or " (verified)"))
