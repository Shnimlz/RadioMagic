RMAcoustics = {}
local RM = RMAcoustics
RM.fmChannel = 99400

function RM.reach(volume, rangeScale)
    if volume <= 0 then return 0 end
    local scale = rangeScale or 1
    if scale < 0.5 then scale = 0.5 elseif scale > 1.5 then scale = 1.5 end
    return (8 + 27 * math.min(volume, 1)) * scale
end

-- Estimate cabin isolation from actual passenger openings. Ignore hood,
-- trunk and service hatches. One open door vents the cabin completely.
-- Returns (seal, info) where info records door/window state and open areas
-- for directional 3D emitter placement.
local function missing(part)
    local types = part:getItemType()
    return types and not types:isEmpty() and not part:getInventoryItem()
end

local PART_TO_AREA = {
    DoorFrontLeft = "SeatFrontLeft",
    WindowFrontLeft = "SeatFrontLeft",
    DoorFrontRight = "SeatFrontRight",
    WindowFrontRight = "SeatFrontRight",
    DoorRearLeft = "SeatRearLeft",
    WindowRearLeft = "SeatRearLeft",
    DoorRearRight = "SeatRearRight",
    WindowRearRight = "SeatRearRight",
    DoorMiddleLeft = "SeatMiddleLeft",
    WindowMiddleLeft = "SeatMiddleLeft",
    DoorMiddleRight = "SeatMiddleRight",
    WindowMiddleRight = "SeatMiddleRight",
}

local function addUnique(list, value)
    if not value then return end
    for i = 1, #list do
        if list[i] == value then return end
    end
    list[#list + 1] = value
end

function RM.seal(car, profile)
    local openings, total = 0, 0
    local doorOpen, missingDoor, windowOpen = false, false, false
    local openAreas = {}
    for i = 0, car:getPartCount() - 1 do
        local part = car:getPartByIndex(i)
        local window = part:getWindow()
        local door = part:getDoor()
        local id = part:getId()
        if door and id ~= "DoorRear" and string.match(id, "^Door") then
            local gone = missing(part)
            if door:isOpen() or gone then
                doorOpen = true
                if gone then missingDoor = true end
                addUnique(openAreas, PART_TO_AREA[id])
            end
        end
        if window then
            local gap = 0
            if missing(part) or window:isDestroyed() then
                gap = 1
            elseif window:isOpenable() then
                local delta = window:getOpenDelta()
                if delta > 0 and delta < 1 then
                    gap = delta
                elseif window:isOpen() then
                    gap = 1
                end
            else
                gap = nil
            end
            if gap then
                total = total + 1
                openings = openings + gap
                if gap > 0 then
                    windowOpen = true
                    addUnique(openAreas, PART_TO_AREA[id])
                end
            end
        end
    end
    local frac = total > 0 and (openings / total) or 0
    local info = {
        doorOpen = doorOpen,
        missingDoor = missingDoor,
        windowOpen = windowOpen,
        windowFrac = frac,
        openTop = profile and profile.openTop == true or false,
        openAreas = openAreas,
    }
    if doorOpen then
        return 0, info
    end
    if total == 0 then
        return 0, info
    end
    local raw = 1 - math.sqrt(frac)
    if not profile then
        return raw, info
    end
    local baseSeal = profile.seal or 1
    if info.openTop then
        return math.max(0, math.min(0.45, raw * math.min(baseSeal, 0.45))), info
    end
    local scaled = raw
    if windowOpen then
        local bleed = profile.bleed or 0.85
        scaled = math.max(0, 1 - math.sqrt(frac) * (0.75 + 0.35 * bleed))
    end
    scaled = math.max(0, math.min(1, scaled * baseSeal))
    return scaled, info
end

-- Compute the 3D world coordinate where sound radiates from a vehicle.
-- When a passenger door or window is open/broken, bias the emitter toward
-- those actual openings so FMOD left/right/depth panning tracks the opening.
function RM.emitterTarget(car, profile, info)
    local cx, cy, cz = car:getX(), car:getY(), car:getZ()
    local oy = (profile and profile.oy) or 0.5
    if info and info.openAreas and #info.openAreas > 0 and car.getAreaCenter then
        local sx, sy, count = 0, 0, 0
        for i = 1, #info.openAreas do
            local pt = car:getAreaCenter(info.openAreas[i])
            if pt and pt.getX and pt.getY then
                sx = sx + pt:getX()
                sy = sy + pt:getY()
                count = count + 1
            end
        end
        if count > 0 then
            return sx / count, sy / count, cz + oy
        end
    end
    return cx, cy, cz + oy
end

function RM.serverNoise()
    local settings = SandboxVars and SandboxVars.RadioMagic
    return not settings or settings.ZombieAttraction ~= false
end

function RM.serverDestroyVehicles()
    local settings = SandboxVars and SandboxVars.RadioMagic
    return settings ~= nil and settings.ZombieDestroyVehicles == true
end

function RM.serverDestroyRadios()
    local settings = SandboxVars and SandboxVars.RadioMagic
    return settings ~= nil and settings.ZombieDestroyRadios == true
end

function RM.noise(source, volume, seal, maxRange, rangeScale)
    local scale = rangeScale or 1
    if scale < 0.5 then scale = 0.5 elseif scale > 1.5 then scale = 1.5 end
    local strength = volume * (1 - 0.7 * seal)
    local radius = math.floor(maxRange * strength * scale + 0.5)
    if radius < 1 then return end
    addSound(nil, math.floor(source:getX()), math.floor(source:getY()), math.floor(source:getZ()),
        radius, math.max(1, math.floor(100 * strength + 0.5)))
end

local DAMAGE_INTERVAL_MS = 4000
local OUTER_PARTS = {
    "WindowFrontLeft", "WindowFrontRight", "WindowRearLeft", "WindowRearRight",
    "Windshield", "WindshieldRear",
    "DoorFrontLeft", "DoorFrontRight", "DoorRearLeft", "DoorRearRight",
}

local function randRange(lo, hi)
    if ZombRand then
        return lo + ZombRand(hi - lo + 1)
    end
    return math.floor((lo + hi) / 2)
end

local function isLivingZombie(obj)
    if not obj then return false end
    local ok = false
    if obj.isZombie and obj:isZombie() then
        ok = true
    elseif instanceof and instanceof(obj, "IsoZombie") then
        ok = true
    end
    if not ok then return false end
    if obj.isDead and obj:isDead() then return false end
    return true
end

local function countNearbyZombies(cell, x, y, z, radius, maxCount)
    if not cell or not cell.getGridSquare then return 0 end
    local sqRange = math.ceil(radius)
    local cx, cy, cz = math.floor(x), math.floor(y), math.floor(z)
    local r2 = radius * radius
    local count = 0
    for dx = -sqRange, sqRange do
        for dy = -sqRange, sqRange do
            local sq = cell:getGridSquare(cx + dx, cy + dy, cz)
            local list = sq and sq.getMovingObjects and sq:getMovingObjects()
            if list and list.size and list.get then
                for i = 0, list:size() - 1 do
                    local obj = list:get(i)
                    if isLivingZombie(obj) then
                        local ox, oy = obj:getX() - x, obj:getY() - y
                        if ox * ox + oy * oy <= r2 then
                            count = count + 1
                            if count >= maxCount then return count end
                        end
                    end
                end
            end
        end
    end
    return count
end

-- Server-authoritative (or SP local) vehicle damage when ZombieDestroyVehicles is enabled.
-- Vanilla BaseVehicle.Thump() exits early unless the car has a LIGHTBAR, so loud radios on
-- normal cars would never be damaged without explicit nearby-zombie handling.
function RM.damageNearbyVehicle(car, now, lastMap, key, volume)
    if not car or not volume or volume < 0.25 then return false end
    if lastMap[key] and now >= lastMap[key] and now - lastMap[key] < DAMAGE_INTERVAL_MS then
        return false
    end
    local cell = getCell and getCell()
    local hits = countNearbyZombies(cell, car:getX(), car:getY(), car:getZ(), 2.6, 3)
    if hits <= 0 then return false end
    lastMap[key] = now

    local target, anyBreached = nil, false
    for i = 1, #OUTER_PARTS do
        local part = car.getPartById and car:getPartById(OUTER_PARTS[i])
        if part then
            local cond = part.getCondition and part:getCondition() or 0
            local win = part.getWindow and part:getWindow()
            local door = part.getDoor and part:getDoor()
            if cond <= 0 or (win and win.isDestroyed and win:isDestroyed()) or (door and door.isOpen and door:isOpen()) then
                anyBreached = true
            elseif not target then
                target = part
            end
        end
    end

    local radioPart = car.getPartById and car:getPartById("Radio")
    if anyBreached and radioPart and radioPart.getInventoryItem and radioPart:getInventoryItem() then
        if randRange(1, 100) <= 20 or not target then
            target = radioPart
        end
    end
    if not target then return false end

    local dmg = hits * randRange(2, 5)
    local cur = target.getCondition and target:getCondition() or 0
    local nextCond = math.max(0, cur - dmg)
    if target.setCondition then target:setCondition(nextCond) end
    if car.transmitPartCondition then car:transmitPartCondition(target) end

    local win = target.getWindow and target:getWindow()
    if win and nextCond == 0 then
        if win.setIsDestroyed then win:setIsDestroyed(true) end
        if car.transmitPartWindow then car:transmitPartWindow(target) end
    end

    if target == radioPart and nextCond == 0 then
        local dd = radioPart.getDeviceData and radioPart:getDeviceData()
        if dd and dd.setIsTurnedOn then dd:setIsTurnedOn(false) end
    end

    local emitter = car.getEmitter and car:getEmitter()
    if emitter and emitter.playSound then
        emitter:playSound("ZombieThumpVehicle")
    end
    return true
end

-- Damages a loud placed/world radio until its HP hits 0, turning it off and marking it broken.
function RM.damageNearbyWorldRadio(worldObj, item, radio, now, lastMap, key, volume)
    if not worldObj or not volume or volume < 0.25 then return false end
    if lastMap[key] and now >= lastMap[key] and now - lastMap[key] < DAMAGE_INTERVAL_MS then
        return false
    end
    local cell = getCell and getCell()
    local hits = countNearbyZombies(cell, worldObj:getX(), worldObj:getY(), worldObj:getZ(), 1.8, 3)
    if hits <= 0 then return false end
    lastMap[key] = now

    local data = (item and item.getModData and item:getModData())
        or (worldObj.getModData and worldObj:getModData())
    if not data then return false end
    local hp = data.rmDeviceHP
    if type(hp) ~= "number" then hp = 100 end
    local dmg = hits * randRange(6, 12)
    hp = math.max(0, hp - dmg)
    data.rmDeviceHP = hp

    local emitter = worldObj.getEmitter and worldObj:getEmitter()
    if emitter and emitter.playSound then
        emitter:playSound("ZombieThumpGeneric")
    end

    if hp == 0 then
        data.rmBroken = true
        if radio and radio.setIsTurnedOn then
            radio:setIsTurnedOn(false)
        end
        if item and item.setCondition then
            item:setCondition(0)
        end
    end
    return true
end
