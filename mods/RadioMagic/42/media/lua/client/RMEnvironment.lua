require "RMAcoustics"
require "PZAPI/ModOptions"

RMEnvironment = {}
local Env = RMEnvironment
local api = PZAPI.ModOptions
local menu = api:getOptions("RadioMagic")
if not menu then
    menu = api:create("RadioMagic", "UI_RadioMagic_Main")
    menu:addTickBox("ZombieAttraction", "UI_RadioMagic_Noise", true, "UI_RadioMagic_NoiseHelp")
    menu:addTickBox("ZombieDestroyVehicles", "UI_RadioMagic_DestroyVehicles", false, "UI_RadioMagic_DestroyVehiclesHelp")
    menu:addTickBox("ZombieDestroyRadios", "UI_RadioMagic_DestroyRadios", false, "UI_RadioMagic_DestroyRadiosHelp")
end

local damageCooldown = setmetatable({}, { __mode = "k" })

function Env.noiseEnabled()
    if isClient() then
        return RMAcoustics.serverNoise()
    end
    local opt = menu:getOption("ZombieAttraction")
    return not opt or opt:getValue() ~= false
end

function Env.destroyVehiclesEnabled()
    if isClient() then
        return RMAcoustics.serverDestroyVehicles()
    end
    local opt = menu:getOption("ZombieDestroyVehicles")
    return opt ~= nil and opt:getValue() == true
end

function Env.destroyRadiosEnabled()
    if isClient() then
        return RMAcoustics.serverDestroyRadios()
    end
    local opt = menu:getOption("ZombieDestroyRadios")
    return opt ~= nil and opt:getValue() == true
end

-- World sound is an AI stimulus, independent of FMOD, the number of
-- render layers, listener distance and the listener's own windows.
function Env.pulse(s, now, volume, seal, rangeScale)
    local d = s.device
    if (isClient() and d.car) or volume <= 0 or not Env.noiseEnabled() then return end
    if s.lastNoise and now >= s.lastNoise and now - s.lastNoise < 4000 then return end
    if d.radio and not d.car and not d.world and d.radio:getHeadphoneType() >= 0 then return end
    local source = d.car or d.world or d.player
    local maxRange = d.car and 60 or (d.world and 40 or 18)
    s.lastNoise = now
    RMAcoustics.noise(source, volume, seal, maxRange, rangeScale)
end

-- In singleplayer, apply optional zombie destruction directly for loud cars/radios.
-- In multiplayer, RMConvoy.lua handles vehicle destruction authoritatively on the server.
function Env.maybeDamage(s, now, volume)
    if isClient() or not volume or volume < 0.25 then return end
    local d = s.device
    if d.car and Env.destroyVehiclesEnabled() then
        RMAcoustics.damageNearbyVehicle(d.car, now, damageCooldown, d.car, volume)
    elseif d.world and Env.destroyRadiosEnabled() then
        RMAcoustics.damageNearbyWorldRadio(d.world, d.item, d.radio, now, damageCooldown, d.world, volume)
    end
end

-- Cache by vehicle so ten radios heard from the same car scan its
-- passenger openings only once per interval.
-- Returns (seal, info).
local cabins = setmetatable({}, { __mode = "k" })
function Env.cabin(car, now, profile)
    if not car then return 0, nil end
    local c = cabins[car]
    if not c or now < c.last then
        local seal, info = RMPlayer.seal(car, profile)
        c = { last = now, check = now + 100, value = seal, target = seal, info = info }
        cabins[car] = c
    elseif now >= c.check then
        c.target, c.info = RMPlayer.seal(car, profile)
        c.check = now + 100
    end
    local step = (now - c.last) / 400
    c.value = math.max(c.value - step, math.min(c.value + step, c.target))
    c.last = now
    return c.value, c.info
end

-- Original edge transmission kept exact for deterministic ray-trace checks.
local function transmission(a, b)
    if not a or not b then return 1 end
    local window = a:getWindowTo(b)
    if window then
        if window:isOpen() or window:isSmashed() or window:isDestroyed() then return 1 end
        return 0.78
    end
    if a:getDoorTo(b) then return a:isDoorBlockedTo(b) and 0.62 or 1 end
    if a:isWallTo(b) then return 0.48 end
    return 1
end

-- Detailed edge transmission classifying windows, doors, walls, and open paths
-- to model house vs outside vs car muffle accurately.
local function transmissionDetailed(a, b)
    if not a or not b then return 1, 0, nil end
    local window = a:getWindowTo(b)
    if window then
        if window:isOpen() or window:isSmashed() or window:isDestroyed() then
            return 0.95, 0.08, "open_window"
        end
        return 0.72, 0.34, "closed_window"
    end
    if a:getDoorTo(b) then
        if a:isDoorBlockedTo(b) then
            return 0.58, 0.48, "closed_door"
        end
        return 0.98, 0.04, "open_door"
    end
    if a:isWallTo(b) then
        return 0.42, 0.66, "wall"
    end
    return 1, 0, nil
end

-- Trace between tile centers on one floor. At exact corners take the
-- less obstructed of the two paths to avoid treating one edge as two.
function Env.trace(cell, x, y, z, tx, ty)
    local dx, dy = math.abs(tx - x), math.abs(ty - y)
    local sx, sy = tx > x and 1 or -1, ty > y and 1 or -1
    local i, j, gain = 0, 0, 1
    local a = cell:getGridSquare(x, y, z)
    while (i < dx or j < dy) and gain > 0.05 do
        local cross = (1 + 2 * i) * dy - (1 + 2 * j) * dx
        local nx, ny = x, y
        if cross <= 0 then nx, i = x + sx, i + 1 end
        if cross >= 0 then ny, j = y + sy, j + 1 end
        local b = cell:getGridSquare(nx, ny, z)
        if cross == 0 then
            local h = cell:getGridSquare(nx, y, z)
            local v = cell:getGridSquare(x, ny, z)
            gain = gain * math.max(transmission(a, h) * transmission(h, b), transmission(a, v) * transmission(v, b))
        else
            gain = gain * transmission(a, b)
        end
        a, x, y = b, nx, ny
    end
    return gain
end

function Env.traceDetailed(cell, x, y, z, tx, ty)
    local dx, dy = math.abs(tx - x), math.abs(ty - y)
    local sx, sy = tx > x and 1 or -1, ty > y and 1 or -1
    local i, j, gain, clear = 0, 0, 1, 1
    local stats = {
        walls = 0,
        closedDoors = 0,
        openDoors = 0,
        closedWindows = 0,
        openWindows = 0,
    }
    local function applyEdge(g, m, kind)
        gain = gain * g
        clear = clear * (1 - m)
        if kind == "wall" then stats.walls = stats.walls + 1
        elseif kind == "closed_door" then stats.closedDoors = stats.closedDoors + 1
        elseif kind == "open_door" then stats.openDoors = stats.openDoors + 1
        elseif kind == "closed_window" then stats.closedWindows = stats.closedWindows + 1
        elseif kind == "open_window" then stats.openWindows = stats.openWindows + 1 end
    end
    local a = cell:getGridSquare(x, y, z)
    while (i < dx or j < dy) and gain > 0.05 do
        local cross = (1 + 2 * i) * dy - (1 + 2 * j) * dx
        local nx, ny = x, y
        if cross <= 0 then nx, i = x + sx, i + 1 end
        if cross >= 0 then ny, j = y + sy, j + 1 end
        local b = cell:getGridSquare(nx, ny, z)
        if cross == 0 then
            local h = cell:getGridSquare(nx, y, z)
            local v = cell:getGridSquare(x, ny, z)
            local g1, m1, k1 = transmissionDetailed(a, h)
            local g2, m2, k2 = transmissionDetailed(h, b)
            local g3, m3, k3 = transmissionDetailed(a, v)
            local g4, m4, k4 = transmissionDetailed(v, b)
            if g1 * g2 >= g3 * g4 then
                applyEdge(g1, m1, k1)
                applyEdge(g2, m2, k2)
            else
                applyEdge(g3, m3, k3)
                applyEdge(g4, m4, k4)
            end
        else
            local g, m, k = transmissionDetailed(a, b)
            applyEdge(g, m, k)
        end
        a, x, y = b, nx, ny
    end
    -- Distinguish closed door + open window nearby from sealed room:
    -- check adjacent window openings when a single door/wall separates source and listener.
    if stats.closedDoors > 0 and stats.openWindows > 0 then
        gain = math.min(1, gain * 1.12)
        clear = math.min(1, clear * 1.25)
    end
    stats.gain = gain
    stats.muffle = 1 - clear
    return stats
end

-- Classify acoustic coupling between source and listener (house vs car vs outside).
function Env.barriers(s, now)
    local d = s.device
    local source = d.car or d.world
    if not source then return 1, 0, "carried" end
    if not s.scan or now >= s.scan or now < s.scan - 250 then
        local cell = getCell()
        local sz = math.floor(source:getZ())
        local lz = math.floor(d.player:getZ())
        local floors = math.abs(sz - lz)
        if floors > 0 then
            s.through = 0.42 ^ floors
            s.barrierMuffle = math.min(1, 1 - (0.45 ^ floors))
            s.acousticZone = "multi_floor"
        else
            local sx, sy = math.floor(source:getX()), math.floor(source:getY())
            local lx, ly = math.floor(d.player:getX()), math.floor(d.player:getY())
            local detail = Env.traceDetailed(cell, sx, sy, sz, lx, ly)
            local sSq = cell and cell.getGridSquare and cell:getGridSquare(sx, sy, sz)
            local lSq = cell and cell.getGridSquare and cell:getGridSquare(lx, ly, lz)
            local sRoom = sSq and sSq.getRoom and sSq:getRoom() or nil
            local lRoom = lSq and lSq.getRoom and lSq:getRoom() or nil
            local sBld = sRoom and sRoom.getBuilding and sRoom:getBuilding() or nil
            local lBld = lRoom and lRoom.getBuilding and lRoom:getBuilding() or nil
            local inCar = d.player.getVehicle and d.player:getVehicle() ~= nil

            local zone = "outside"
            local gain = detail.gain
            local muffle = detail.muffle
            if sRoom and lRoom and sRoom == lRoom and not inCar then
                zone = "same_room"
                gain = 1
                muffle = 0
                local tiles = sRoom.getTileList and sRoom:getTileList()
                local count = tiles and tiles.size and tiles:size() or 0
                if count > 24 then
                    -- Larger halls/warehouses carry a touch more ambient tail.
                    muffle = 0.10
                end
            elseif sRoom and lRoom and sBld and lBld and sBld == lBld then
                zone = "house_inner"
            elseif (sRoom ~= nil) ~= (lRoom ~= nil) then
                zone = inCar and "house_vs_car" or "house_vs_out"
                -- If the player hears a house radio from inside a car (or car from house)
                -- and the doorway/window is sealed, emphasize the air-gap muffling.
                if detail.openDoors == 0 and detail.openWindows == 0 and (detail.walls > 0 or detail.closedDoors > 0 or detail.closedWindows > 0) then
                    muffle = math.min(1, muffle + 0.12)
                end
            elseif inCar and d.car and d.player:getVehicle() ~= d.car then
                zone = "car_vs_car"
            end

            s.through = gain
            s.barrierMuffle = muffle
            s.acousticZone = zone
        end
        s.scan = now + 250
    end
    return s.through, s.barrierMuffle or 0, s.acousticZone or "outside"
end
