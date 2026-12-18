require "RMAcoustics"
require "PZAPI/ModOptions"

RMEnvironment = {}
local Env = RMEnvironment
local api = PZAPI.ModOptions
local menu = api:getOptions("RadioMagic")
if not menu then
    menu = api:create("RadioMagic", "UI_RadioMagic_Main")
    menu:addTickBox("ZombieAttraction", "UI_RadioMagic_Noise", true, "UI_RadioMagic_NoiseHelp")
end

function Env.noiseEnabled()
    if isClient() then
        return RMAcoustics.serverNoise()
    end
    return menu:getOption("ZombieAttraction"):getValue() ~= false
end

-- World sound is an AI stimulus, independent of FMOD, the number of
-- render layers, listener distance and the listener's own windows.
function Env.pulse(s, now, volume, seal)
    local d = s.device
    if (isClient() and d.car) or volume <= 0 or not Env.noiseEnabled() then return end
    if s.lastNoise and now >= s.lastNoise and now-s.lastNoise < 4000 then return end
    if d.radio and not d.car and not d.world and d.radio:getHeadphoneType() >= 0 then return end
    local source = d.car or d.world or d.player
    local maxRange = d.car and 60 or (d.world and 40 or 18)
    s.lastNoise = now
    RMAcoustics.noise(source, volume, seal, maxRange)
end

-- Cache by vehicle so ten radios heard from the same car scan its
-- passenger openings only once per interval.
local cabins = setmetatable({}, {__mode="k"})
function Env.cabin(car, now)
    if not car then return 0 end
    local c = cabins[car]
    if not c or now < c.last then
        local seal = RMPlayer.seal(car)
        c = {last=now, check=now+100, value=seal, target=seal}
        cabins[car] = c
    elseif now >= c.check then
        c.target = RMPlayer.seal(car)
        c.check = now+100
    end
    local step = (now-c.last)/400
    c.value = math.max(c.value-step, math.min(c.value+step, c.target))
    c.last = now
    return c.value
end

local function transmission(a,b)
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

-- Trace between tile centers on one floor. At exact corners take the
-- less obstructed of the two paths to avoid treating one edge as two.
function Env.trace(cell,x,y,z,tx,ty)
    local dx,dy = math.abs(tx-x), math.abs(ty-y)
    local sx,sy = tx>x and 1 or -1, ty>y and 1 or -1
    local i,j,gain = 0,0,1
    local a = cell:getGridSquare(x,y,z)
    while (i<dx or j<dy) and gain>0.05 do
        local cross = (1+2*i)*dy - (1+2*j)*dx
        local nx,ny = x,y
        if cross<=0 then nx,i = x+sx,i+1 end
        if cross>=0 then ny,j = y+sy,j+1 end
        local b = cell:getGridSquare(nx,ny,z)
        if cross==0 then
            local h = cell:getGridSquare(nx,y,z)
            local v = cell:getGridSquare(x,ny,z)
            gain = gain * math.max(transmission(a,h)*transmission(h,b), transmission(a,v)*transmission(v,b))
        else
            gain = gain * transmission(a,b)
        end
        a,x,y = b,nx,ny
    end
    return gain
end

function Env.barriers(s, now)
    local d = s.device
    local source = d.car or d.world
    if not source then return 1 end
    if not s.scan or now >= s.scan or now < s.scan-250 then
        local z = math.floor(source:getZ())
        local floors = math.abs(z-math.floor(d.player:getZ()))
        if floors > 0 then
            s.through = 0.42 ^ floors
        else
            s.through = Env.trace(getCell(), math.floor(source:getX()), math.floor(source:getY()), z,
                math.floor(d.player:getX()), math.floor(d.player:getY()))
        end
        s.scan = now+250
    end
    return s.through
end
