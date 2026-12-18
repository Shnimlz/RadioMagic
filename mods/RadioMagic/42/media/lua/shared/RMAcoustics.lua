RMAcoustics = {}
local RM = RMAcoustics
RM.fmChannel = 99400

function RM.reach(volume)
    if volume <= 0 then return 0 end
    return 8 + 27 * math.min(volume, 1)
end

-- Estimate cabin isolation from actual passenger openings. Ignore hood,
-- trunk and service hatches. One open door vents the cabin completely.
local function missing(part)
    local types = part:getItemType()
    return types and not types:isEmpty() and not part:getInventoryItem()
end

function RM.seal(car)
    local openings, total = 0, 0
    for i=0,car:getPartCount()-1 do
        local part = car:getPartByIndex(i)
        local window = part:getWindow()
        local door = part:getDoor()
        local id = part:getId()
        if door and id ~= "DoorRear" and string.match(id, "^Door") and (door:isOpen() or missing(part)) then
            return 0
        end
        if window then
            local gap = 0
            if missing(part) or window:isDestroyed() then
                gap = 1
            elseif window:isOpenable() then
                local delta = window:getOpenDelta()
                if delta > 0 and delta < 1 then gap = delta
                elseif window:isOpen() then gap = 1 end
            else
                gap = nil
            end
            if gap then
                total = total + 1
                openings = openings + gap
            end
        end
    end
    if total == 0 then return 0 end
    return 1 - math.sqrt(openings / total)
end

function RM.serverNoise()
    local settings = SandboxVars and SandboxVars.RadioMagic
    return not settings or settings.ZombieAttraction ~= false
end

function RM.noise(source, volume, seal, maxRange)
    local strength = volume * (1 - 0.7*seal)
    local radius = math.floor(maxRange*strength + 0.5)
    if radius < 1 then return end
    addSound(nil, math.floor(source:getX()), math.floor(source:getY()), math.floor(source:getZ()),
        radius, math.max(1, math.floor(100*strength + 0.5)))
end
