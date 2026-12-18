require "RMAcoustics"
require "RMEnvironment"
local Env = RMEnvironment
-- Playback belongs to the device, not to the character who pressed Play.
RMPlayer = {}
local RM = RMPlayer
local sessions = {}
local original = {label="Original", suffix="Clean"}
local trays = {}

-- Process-lifetime mirror of PZ's FMODManager.fileToSoundMap for Radio Magic
-- handles only. PZ never releases cached FileSound entries until process exit.
local audioCache = { loaded = {}, bytes = 0, count = 0, estimated = 0 }
local dbg = {
    winStart = 0,
    winWorkMs = 0,
    rateMsPerSec = 0,
    peakMs = 0,
    peakAt = 0,
    lastLoadMs = 0,
    lastLoadName = nil,
}
local nextPreloadAt = 0

local function debugEnabled()
    if getDebug then return getDebug() == true end
    if isDebugEnabled then return isDebugEnabled() == true end
    return false
end

local function hasSound(name)
    if GameSounds and GameSounds.isKnownSound then
        return GameSounds.isKnownSound(name)
    end
    return nil
end

local function stopHandle(emitter, handle)
    if not handle or handle == 0 then return end
    if emitter.stopSoundLocal then
        emitter:stopSoundLocal(handle)
    else
        emitter:stopSound(handle)
    end
end

local function estimateAudioBytes(name)
    if RadioMagicAudioBytes and RadioMagicAudioBytes[name] then
        return RadioMagicAudioBytes[name], false
    end
    local trackId = string.match(name, "^RM_(%w+)_")
    local durMs = trackId and RadioMagicDurations and RadioMagicDurations[trackId]
    if durMs and durMs > 0 then
        local mono = string.match(name, "Far$") ~= nil
        local rate = string.match(name, "_RadioFar$") and 16000 or 48000
        local ch = mono and 1 or 2
        return math.floor((durMs / 1000) * rate * ch * 2 + 0.5), true
    end
    if string.match(name, "^FM_") then
        return 96000, true
    end
    return 0, true
end

local function recordLoaded(name)
    if not name or audioCache.loaded[name] then return false end
    local bytes, est = estimateAudioBytes(name)
    audioCache.loaded[name] = { bytes = bytes, estimated = est }
    audioCache.bytes = audioCache.bytes + bytes
    audioCache.count = audioCache.count + 1
    if est then audioCache.estimated = audioCache.estimated + 1 end
    return true
end

local function recordWork(dt, now)
    if dt < 0 then dt = 0 end
    if dbg.winStart == 0 or now < dbg.winStart then
        dbg.winStart = now
        dbg.winWorkMs = dt
    else
        dbg.winWorkMs = dbg.winWorkMs + dt
        local span = now - dbg.winStart
        if span >= 2000 then
            dbg.rateMsPerSec = dbg.winWorkMs * 1000 / span
            dbg.winStart = now
            dbg.winWorkMs = 0
        end
    end
    if dt >= dbg.peakMs or now - dbg.peakAt >= 10000 or now < dbg.peakAt then
        dbg.peakMs = dt
        dbg.peakAt = now
    end
end

local function recordLoadTime(dt, name)
    if dt < 0 then dt = 0 end
    dbg.lastLoadMs = dt
    dbg.lastLoadName = name
end

local function resolveFar(clipBase, track, mode, sound)
    if not mode.distanceEQ then return nil end
    local shared = clipBase and (clipBase .. "_Far") or ("RM_" .. track .. "_Far")
    local legacy = sound .. "Far"
    local knownShared = hasSound(shared)
    if knownShared == true then return shared end
    local knownLegacy = hasSound(legacy)
    if knownLegacy == true then return legacy end
    if knownShared == nil then
        if RadioMagicAudioBytes and RadioMagicAudioBytes[shared] then return shared end
        return legacy
    end
    return nil
end

local function resolveLayerSound(clipBase, track, mode)
    local suffix = mode.suffix
    local name
    if clipBase then
        name = suffix ~= "Clean" and (clipBase .. "_" .. suffix) or clipBase
    else
        name = "RM_" .. track .. "_" .. suffix
    end
    if mode.fallback then
        local known = hasSound(name)
        local missingBytes = known == nil and RadioMagicAudioBytes and not RadioMagicAudioBytes[name]
        if known == false or missingBytes then
            if clipBase then
                name = clipBase .. "_" .. mode.fallback
            else
                name = "RM_" .. track .. "_" .. mode.fallback
            end
        end
    end
    return name
end

local DEFAULT_PROFILE = {
    preset = "Radio",
    gain = 1,
    seal = 1,
    bleed = 0.85,
    glass = 0.75,
    door = 0.60,
    range = 1,
    openTop = false,
    reverb = "medium",
    ox = 0,
    oy = 0.5,
    oz = 0.5,
}

function RM.profile(car)
    if car and RadioMagicVehicleProfile then
        return RadioMagicVehicleProfile(car) or DEFAULT_PROFILE
    end
    return DEFAULT_PROFILE
end

local function isPortableDeck(d)
    return d and not d.car and not d.world and d.item and d.item.getFullType and d.item:getFullType() == "Base.RMDeck"
end

function RM.initDeckBattery(d)
    if not isPortableDeck(d) then return end
    if d.data.rmHasBattery == nil then
        -- Existing/newly spawned portable decks start with a partial AA battery
        -- so legacy saves do not break while draining normally during playback.
        d.data.rmHasBattery = true
        d.data.rmBattery = 0.75
    end
end

function RM.deckHasPower(d)
    if not isPortableDeck(d) then return true end
    RM.initDeckBattery(d)
    return d.data.rmHasBattery == true and (d.data.rmBattery or 0) > 0
end

local function readBatteryCharge(item)
    if item.getCurrentUsesFloat then return item:getCurrentUsesFloat() end
    if item.getUsedDelta then return item:getUsedDelta() end
    return 1
end

local function writeBatteryCharge(item, charge)
    if item.setUsedDelta then item:setUsedDelta(charge) end
end

function RM.insertBattery(d, batteryItem)
    if not isPortableDeck(d) or not RM.access(d) or not batteryItem then return false end
    RM.initDeckBattery(d)
    if d.data.rmHasBattery then return false end
    if not RM.carried(d.player, batteryItem) then return false end
    local charge = math.max(0, math.min(1, readBatteryCharge(batteryItem)))
    local bag = batteryItem:getContainer()
    bag:Remove(batteryItem)
    if bag:contains(batteryItem) then return false end
    d.data.rmHasBattery = true
    d.data.rmBattery = charge
    return true
end

function RM.ejectBattery(d)
    if not isPortableDeck(d) or not RM.access(d) then return false end
    RM.initDeckBattery(d)
    if not d.data.rmHasBattery then return false end
    local item = d.player:getInventory():AddItem("Base.Battery")
    if not item then return false end
    RM.stop(d)
    writeBatteryCharge(item, math.max(0, math.min(1, d.data.rmBattery or 0)))
    d.data.rmHasBattery = false
    d.data.rmBattery = 0
    return true
end

local function isBrokenRadio(d)
    if d and d.data and d.data.rmBroken then return true end
    if d and d.world and d.world.getModData then
        local md = d.world:getModData()
        if md and md.rmBroken then return true end
    end
    return false
end

local function updateEmitterPos(s, tx, ty, tz, snap)
    if not s.emitter or not s.emitter.setPos then return end
    if snap or not s.posX then
        s.posX, s.posY, s.posZ = tx, ty, tz
    else
        -- Smooth 3D tracking so opening a door/window or passing a car pans naturally.
        local alpha = 0.25
        s.posX = s.posX + (tx - s.posX) * alpha
        s.posY = s.posY + (ty - s.posY) * alpha
        s.posZ = s.posZ + (tz - s.posZ) * alpha
    end
    s.emitter:setPos(s.posX, s.posY, s.posZ)
end

-- In MP the disc remains in the authoritative inventory. A local tray is
-- valid only while its owner carries the selected disc.
function RM.data(player, item)
    if not isClient() then
        local data = item:getModData()
        if data.rmCD and RadioMagicRetired and RadioMagicRetired[data.rmCD] then
            data.rmCD, data.rmFavorite, data.rmCondition = nil, nil, nil
        end
        return data
    end
    local data = trays[item]
    if not data then
        data = {}
        trays[item] = data
    end
    if data.disc and not RM.carried(player, data.disc) then
        data.disc, data.rmCD = nil, nil
    end
    return data
end

function RM.typeOf(id)
    -- Keep existing save and loot identifiers despite the change to CDs.
    return "Base.RMTape_" .. id
end

function RM.hasTrack(id)
    for _, key in ipairs(RadioMagicTracks) do
        if key == id then return true end
    end
    return false
end

function RM.track(item)
    if not item then return nil end
    local id = string.match(item:getFullType(), "^Base%.RMTape_(%w+)$")
    if id and RM.hasTrack(id) then return id end
end

function RM.carried(player, item)
    local bag = item:getContainer()
    return bag and bag:getOutermostContainer() == player:getInventory()
end

function RM.device(player, item, part)
    local data = RM.data(player, item)
    data.rmVolume = data.rmVolume or 7
    local d = {player=player, item=item, data=data, part=part}
    if part then
        d.car = part:getVehicle()
        d.radio = part:getDeviceData()
    end
    return d
end

-- Native CD readers can be held, installed or placed on the ground.
local function receiverDevice(player, device, radio, kind)
    if kind == "VehiclePart" then
        local unit = device:getInventoryItem()
        return unit and RM.device(player, unit, device)
    end
    local item = device
    if kind == "IsoObject" then
        local id = device:getModData().RadioItemID
        if id then
            local objects = device:getSquare():getWorldObjects()
            for i=0,objects:size()-1 do
                local candidate = objects:get(i):getItem()
                if candidate and candidate:getID() == id then item = candidate break end
            end
            if item == device then return nil end
        end
    elseif kind ~= "InventoryItem" then
        return nil
    end
    local d = RM.device(player, item)
    d.radio = radio
    if kind == "IsoObject" then d.world = device end
    return d
end

function RM.reader(player, device, radio, kind)
    if not radio or radio:getMediaType() ~= 0 then return nil end
    return receiverDevice(player, device, radio, kind)
end

local function distance(d)
    local source = d.car or d.world
    if not source or (d.car and d.player:getVehicle() == d.car) then return 0 end
    local x = source:getX() - d.player:getX()
    local y = source:getY() - d.player:getY()
    local z = (source:getZ() - d.player:getZ()) * 3
    return math.sqrt(x*x + y*y + z*z)
end

function RM.access(d)
    if sessions[d.item] and sessions[d.item].remote then return false end
    if d.player:isDead() then return false end
    if d.car then
        return d.player:getVehicle() == d.car and d.part:getInventoryItem() == d.item
    end
    if d.world then return d.world:getSquare() and distance(d) <= 2.5 end
    return RM.carried(d.player, d.item)
end

-- DeviceData owns a separate FM emitter. Never mute the vehicle engine,
-- the character emitter or the global game volume.
local function muteTuner(s)
    local radio = s.device.radio
    local fm = radio and radio:getEmitter()
    if fm and fm ~= s.emitter then fm:setVolumeAll(0) end
end

local function stopLayers(s)
    stopHandle(s.emitter, s.near)
    if s.far then stopHandle(s.emitter, s.far) end
    if s.cabin then stopHandle(s.emitter, s.cabin) end
end

function RM.stop(d)
    local s = sessions[d.item]
    if not s then return end
    sessions[d.item] = nil
    if s.broadcast then sendClientCommand(d.player, "RadioMagic", "stop", s.broadcast) end
    stopLayers(s)
    if s.outgoing then stopLayers(s.outgoing) end
    local radio = s.device.radio
    -- Rebuild the FM loop with its own DeviceVolume and current tuning.
    if radio and radio:getEmitter() and radio:getEmitter() ~= s.emitter then
        radio:cleanSoundsAndEmitter()
    end
end

function RM.insert(d, disc)
    if not RM.access(d) or d.data.rmCD or not RM.track(disc) then return false end
    if d.radio and d.radio:hasMedia() then return false end
    if not RM.carried(d.player, disc) or d.player:isEquipped(disc) then return false end
    local id = RM.track(disc)
    if isClient() then
        for _, data in pairs(trays) do
            if data.disc == disc then return false end
        end
        d.data.disc, d.data.rmCD = disc, id
        return true
    end
    local bag = disc:getContainer()
    bag:Remove(disc)
    if bag:contains(disc) then return false end
    d.data.rmCD = id
    d.data.rmFavorite = disc:isFavorite()
    d.data.rmCondition = disc:getCondition()
    return true
end

function RM.eject(d)
    if not RM.access(d) or not RM.hasTrack(d.data.rmCD) then return false end
    if isClient() then
        RM.stop(d)
        d.data.disc, d.data.rmCD = nil, nil
        return true
    end
    local item = d.player:getInventory():AddItem(RM.typeOf(d.data.rmCD))
    if not item then return false end
    RM.stop(d)
    item:setFavorite(d.data.rmFavorite == true)
    if d.data.rmCondition then item:setCondition(d.data.rmCondition) end
    d.data.rmCD, d.data.rmFavorite, d.data.rmCondition = nil, nil, nil
    return true
end

-- Normalize distance by the volume-dependent reach, then crossfade
-- toward the filtered layer without increasing total gain.
function RM.levels(distance, volume, filtered, rangeScale)
    local range = RMAcoustics.reach(volume, rangeScale)
    if range == 0 then return 0, 0 end
    local t = math.min(1, math.max(0, (distance - 3) / (range * 0.75 - 3)))
    local mix = filtered and t * t * (3 - 2 * t) or 0
    local gain = volume * math.max(0, 1 - distance / range)
    return gain * (1 - mix), gain * mix
end

RM.seal = RMAcoustics.seal

local function mixLayers(s, gainFactor, outgoing)
    local d = s.device
    local meters = distance(d)
    local profile = s.profile or DEFAULT_PROFILE
    local volume = d.radio and d.radio:getDeviceVolume() or d.data.rmVolume / 10
    local outside = d.world ~= nil or (d.car ~= nil and d.player:getVehicle() ~= d.car)
    local now = getTimestampMs()
    local listenerCar = d.player:getVehicle()
    local seal, carInfo = Env.cabin(d.car, now, profile)
    s.seal = seal
    s.carInfo = carInfo
    if not d.car and not d.world then
        updateEmitterPos(s, d.player:getX(), d.player:getY(), d.player:getZ(), true)
    elseif d.car then
        local tx, ty, tz = RMAcoustics.emitterTarget(d.car, profile, outside and carInfo or nil)
        updateEmitterPos(s, tx, ty, tz, s.posX == nil or (outside ~= s.spatial))
    end
    if outside ~= s.spatial then
        -- Change the existing channels together; never restart on entry/exit.
        s.emitter:set3D(s.near, outside)
        if s.far then s.emitter:set3D(s.far, outside) end
        s.spatial = outside
        s.lastNear, s.lastFar = nil, nil
    end
    muteTuner(s)
    local rangeScale = d.car and (profile.range or 1) or 1
    local gainBias = d.car and (profile.gain or 1) or 1
    local near, far = RM.levels(meters, volume, s.far ~= nil, rangeScale)
    near, far = near * gainFactor * gainBias, far * gainFactor * gainBias
    local interior = 0
    local emission = seal
    if outside and near + far > 0 then
        -- Moving into the listener car or house attenuates incoming sound;
        -- source cabin, house barriers, and listener cabin are independent boundaries.
        local lProfile = listenerCar and RM.profile(listenerCar) or nil
        local receiver = Env.cabin(listenerCar, now, lProfile)
        local path, barrierMuffle, zone = Env.barriers(s, now)
        s.acousticZone = zone
        local glassLoss = profile.glass or 0.75
        local doorLoss = profile.door or 0.60
        local bleedScale = 1
        if carInfo and carInfo.doorOpen and carInfo.windowOpen then
            -- Open door + open window vents the cabin cleanly outward.
            bleedScale = 1.06
        elseif carInfo and not carInfo.doorOpen and carInfo.windowOpen then
            bleedScale = 0.94 + 0.10 * (profile.bleed or 0.85)
        end
        local srcAtten = 1 - (1 - doorLoss * 0.75) * seal
        local dstAtten = 1 - 0.55 * receiver
        local gain = math.max(0, srcAtten * dstAtten * path * bleedScale)
        local srcDirect = 1 - (0.30 + 0.55 * glassLoss) * seal
        local dstDirect = 1 - 0.72 * receiver
        local airDirect = math.max(0, srcDirect * dstDirect * (1 - barrierMuffle))
        local muffled = s.far and near * (1 - airDirect) or 0
        near, far = (near - muffled) * gain, (far + muffled) * gain
    elseif not outside and d.car then
        s.acousticZone = (carInfo and carInfo.doorOpen) and "car_open"
            or ((carInfo and carInfo.windowOpen) and "car_window" or "car_sealed")
        if s.cabin then
            interior = near * seal
            near = near - interior
        elseif s.far then
            -- Keep sedans/coupes crisp inside; add subtle rear-cavity ambient tail only in large/metal shells.
            local rv = profile.reverb
            local roomMix = (rv == "large" and 0.06) or (rv == "metal" and 0.05) or 0
            if roomMix > 0 and carInfo and (carInfo.doorOpen or carInfo.windowOpen) then
                roomMix = roomMix * 0.4
            end
            if roomMix > 0 then
                local bleed = near * roomMix * (0.4 + 0.6 * seal)
                near, far = near - bleed, far + bleed
            end
        end
    else
        s.acousticZone = "carried"
    end
    -- Clamp final per-handle volume safely so speaker gain boosts never clip past 1.0.
    near = math.max(0, math.min(1, near))
    far = math.max(0, math.min(1, far))
    interior = math.max(0, math.min(1, interior))
    if s.cabin and interior ~= s.lastCabin then
        s.emitter:setVolume(s.cabin, interior)
        s.lastCabin = interior
    end
    if not d.car and not d.world then
        local lProfile = listenerCar and RM.profile(listenerCar) or nil
        emission = Env.cabin(listenerCar, now, lProfile)
    end
    if not outgoing then
        Env.pulse(s, now, volume, emission, rangeScale)
        if Env.maybeDamage then Env.maybeDamage(s, now, volume) end
    end
    if near ~= s.lastNear then s.emitter:setVolume(s.near, near) end
    if s.far and far ~= s.lastFar then s.emitter:setVolume(s.far, far) end
    s.lastNear, s.lastFar, s.distance = near, far, meters
end

local function updateMix(s)
    local old = s.outgoing
    if old then
        local progress = math.min(1, s.elapsed / s.fadeMs)
        if progress < 1 and old.emitter:isPlaying(old.near) then
            local angle = progress * math.pi / 2
            mixLayers(old, math.cos(angle), true)
            mixLayers(s, math.sin(angle), false)
            return
        end
        stopLayers(old)
        s.outgoing = nil
    end
    mixLayers(s, 1, false)
end

function RM.session(d)
    return sessions[d.item]
end

function RM.playingCD(d)
    local s = sessions[d.item]
    return s and not s.station
end

function RM.mode(d)
    local s = sessions[d.item]
    if s then return s.mode end
    return RadioMagicPreset and RadioMagicPreset(d.car) or original
end

local function play(d, remote, station, outgoing, fadeMs, programme)
    local track = station and RadioMagicTracks[station.index] or d.data.rmCD
    if not track or not RM.hasTrack(track) or (not remote and not station and not RM.access(d)) then return false end
    if isBrokenRadio(d) then return false end
    if not remote and not RM.deckHasPower(d) then return false end
    if not outgoing and sessions[d.item] and (remote or sessions[d.item].remote) then return false end
    if d.radio and (not d.radio:getIsTurnedOn() or d.radio:hasMedia()) then return false end
    if not outgoing then RM.stop(d) end
    local profile = d.car and RM.profile(d.car) or DEFAULT_PROFILE
    local source = d.car or d.world or d.player
    -- Use a dedicated free world emitter for vehicles so directional 3D panning
    -- tracks open doors/windows without interfering with engine/siren sounds.
    local emitter = getWorld():getFreeEmitter(source:getX(), source:getY(), source:getZ())
    local mode = RM.mode(d)
    local clip = station and station.clip
    local clipBase = clip
    if clipBase and getText("UI_RadioMagic_Language") ~= "ES" then clipBase = clipBase .. "EN" end
    local sound = resolveLayerSound(clipBase, track, mode)
    -- Keep one channel in LowCPU mode without swapping to Cabin (avoids double FMOD RAM).
    local lowCPU = not (SandboxVars and SandboxVars.RadioMagic and SandboxVars.RadioMagic.LowCPU == false)
    local single = lowCPU or (station and RadioMagicFM.singleLayer == true)
    -- playSound would also broadcast each layer as an independent world
    -- sound in multiplayer. Keep all mix channels local to the listener.
    local function start(name)
        local cold = not audioCache.loaded[name]
        local t0 = (cold and debugEnabled()) and getTimestampMs() or nil
        local handle
        if isClient() then handle = emitter:playSoundImpl(name, false, nil)
        else handle = emitter:playSound(name) end
        if handle and handle ~= 0 then
            recordLoaded(name)
            if t0 then recordLoadTime(getTimestampMs() - t0, name) end
        end
        return handle
    end
    local started = station and getTimestampMs()
    local near = start(sound)
    if not near or near == 0 then
        print("Radio Magic: missing sound " .. sound)
        return false
    end
    local s = {
        device = d,
        emitter = emitter,
        near = near,
        mode = mode,
        profile = profile,
        remote = remote,
        station = station,
        lastWorldHours = getGameTime and getGameTime():getWorldAgeHours() or nil,
    }
    if (d.car or d.world) and mode.distanceEQ and not single then
        local farName = resolveFar(clipBase, track, mode, sound)
        if farName then
            local far = start(farName)
            if far and far ~= 0 then s.far = far end
        end
    end
    if d.car and mode.cabin and not single and RadioMagicFM.cabinLayer == true then
        local cabinName = sound .. "Cabin"
        if hasSound(cabinName) ~= false then
            local cabin = start(cabinName)
            if cabin and cabin ~= 0 then
                s.cabin = cabin
                emitter:set3D(cabin, false)
            end
        end
    end
    if started and getTimestampMs()-started >= 50 then
        print("Radio Magic FM: " .. sound .. " playSound " .. tostring(getTimestampMs()-started) .. " ms")
    end
    s.track = track
    s.elapsed = 0
    if outgoing and outgoing.outgoing then
        stopLayers(outgoing.outgoing)
        outgoing.outgoing = nil
    end
    s.outgoing, s.fadeMs = outgoing, fadeMs
    if outgoing then s.lastNoise = outgoing.lastNoise end
    -- No overlap in low CPU mode. Natural endings still advance FM.
    if station and not lowCPU and not clip and RadioMagicDurations then
        s.duration = RadioMagicDurations[track]
    end
    sessions[d.item] = s
    if isClient() and d.car and not remote then
        if station then station.control = true end
        s.sent = getTimestampMs()
        s.broadcast = {vehicle=d.car:getId(), track=track, token=s.sent,
            fm=station ~= nil, clip=station and station.clip}
        -- Send only the cursor after this segment, never the whole playlist.
        if programme then
            s.broadcast.seed = programme.seed
            s.broadcast.avoid = programme.avoid
            s.broadcast.left = #programme.queue - (station.clip and 0 or 1)
            s.broadcast.played = station.clip and 0 or programme.count + 1
        end
        if outgoing and outgoing.broadcast then
            s.broadcast.previous = outgoing.broadcast.token
            s.broadcast.fadeMs = fadeMs
        end
        sendClientCommand(d.player, "RadioMagic", "start", s.broadcast)
        -- Heartbeats and stop messages only identify the active session.
        s.broadcast = {vehicle=s.broadcast.vehicle, token=s.broadcast.token}
    end
    updateMix(s)
    return true
end

function RM.play(d)
    return play(d, nil)
end

local receivers, nextCheck = {}, {}
-- The broadcast day starts at 06:00 so midnight stays in the same night.
local function currentSlot()
    local clock = getGameTime()
    local hour = clock:getTimeOfDay()
    local slot = "Night"
    if hour >= 6 and hour < 12 then slot = "Morning"
    elseif hour >= 12 and hour < 15 then slot = "Noon"
    elseif hour >= 15 and hour < 20 then slot = "Afternoon" end
    local start = clock:getWorldAgeHours() - ((hour + 18) % 24)
    return slot, math.floor(start + 0.5)
end

-- A reproducible Fisher-Yates bag keeps handovers constant-size. The
-- Park-Miller product fits exactly in Kahlua's double precision numbers.
local function fillQueue(count, avoid, seed)
    local queue = {}
    for i = 1, count do queue[i] = i end
    for i = count, 2, -1 do
        seed = (seed * 48271) % 2147483647
        local j = (seed % i) + 1
        queue[i], queue[j] = queue[j], queue[i]
    end
    if count > 1 and avoid and queue[count] == avoid then
        queue[count], queue[1] = queue[1], queue[count]
    end
    return queue
end

local function resumeProgramme(msg, state)
    local slot, day = currentSlot()
    local total = #RadioMagicTracks
    local show = {slot=slot, day=day, total=total, count=state.clip and 0 or 1}
    if not state.clip then show.last = state.index end
    -- Older servers omit the cursor. A different catalog can also fail
    -- the current-track check. Fall back to a fresh bag in either case.
    if msg.seed and msg.left and msg.played and msg.left <= total then
        local queue = fillQueue(total, msg.avoid, msg.seed)
        if queue[msg.left + (state.clip and 0 or 1)] == state.index then
            for i = total, msg.left + 1, -1 do queue[i] = nil end
            show.queue, show.seed, show.avoid = queue, msg.seed, msg.avoid
            show.count = msg.played
        end
    end
    return show
end

-- Local receiver. Keep the programme cursor separate from the physical tray.
RadioMagicFM = RadioMagicFM or {channel=RMAcoustics.fmChannel, singleLayer=false, crossfadeMs=4000, gapMs=850, every=2}
if RadioMagicFM.cabinLayer == nil then RadioMagicFM.cabinLayer = false end
if RadioMagicFM.preload == nil then RadioMagicFM.preload = true end
if RadioMagicFM.maxRemoteSessions == nil then RadioMagicFM.maxRemoteSessions = 6 end

local function admitRemote(car, player)
    local cap = RadioMagicFM.maxRemoteSessions
    if not cap or cap <= 0 then return true end
    local count, farthest, farDist = 0, nil, -1
    for _, existing in pairs(sessions) do
        if existing.remote then
            count = count + 1
            local dist = distance(existing.device)
            if dist > farDist then
                farthest, farDist = existing, dist
            end
        end
    end
    if count < cap then return true end
    local incomingDist = distance({car=car, player=player})
    if farthest and incomingDist < farDist then
        RM.stop(farthest.device)
        return true
    end
    return false
end

-- Only the current owner sends controls. Other clients
-- render an already-loaded nearby vehicle, without touching its inventory.
Events.OnServerCommand.Add(function(module, cmd, msg)
    if module ~= "RadioMagic" or not isClient() or not msg then return end
    local t0 = debugEnabled() and getTimestampMs() or nil
    local car = getVehicleById(msg.vehicle)
    local part = car and car:getPartById("Radio")
    local item = part and part:getInventoryItem()
    if not item then
        if t0 then recordWork(getTimestampMs() - t0, getTimestampMs()) end
        return
    end
    local s = sessions[item]
    if cmd == "start" and s and s.station and not s.remote then
        s.broadcast = nil
        s.station.control = nil
        RM.stop(s.device)
        s = nil
    end
    local overlap = s and s.remote and s.station and msg.fm and msg.previous
        and s.remote.owner == (msg.previousOwner or msg.owner) and s.remote.token == msg.previous
    if cmd == "start" and (not s or overlap) and part:getDeviceData() then
        local listener = getSpecificPlayer(0)
        if not overlap and not admitRemote(car, listener) then
            if t0 then recordWork(getTimestampMs() - t0, getTimestampMs()) end
            return
        end
        for index,id in ipairs(RadioMagicTracks) do
            if id == msg.track then
                local d = RM.device(listener, item, part)
                local station
                if msg.fm then
                    station = {index=index, clip=msg.clip}
                else
                    d.data = {rmCD=id}
                end
                play(d, {token=msg.token, owner=msg.owner, heard=getTimestampMs()}, station, overlap and s or nil, msg.fadeMs)
                if t0 then recordWork(getTimestampMs() - t0, getTimestampMs()) end
                return
            end
        end
    elseif s and s.remote and s.remote.token == msg.token and s.remote.owner == msg.owner then
        if cmd == "takeover" and s.station and #RadioMagicTracks > 0 then
            local state = s.station
            state.device, state.control = s.device, true
            receivers[item] = state
            s.device.data.rmProgramme = resumeProgramme(msg, state)
            s.remote, s.broadcast, s.sent = nil, {vehicle=msg.vehicle, token=msg.token}, getTimestampMs()
        elseif cmd == "stop" then RM.stop(s.device)
        elseif cmd == "alive" then s.remote.heard = getTimestampMs() end
    elseif cmd == "idle" and s and s.broadcast and s.broadcast.token == msg.token then
        s.broadcast = nil
        if s.station then s.station.control = nil end
        RM.stop(s.device)
    elseif cmd == "reject" and s and s.broadcast and s.broadcast.token == msg.token then
        s.broadcast = nil
        if s.station then
            s.station.control = nil
            s.station.ready = getTimestampMs()+5000
        end
        RM.stop(s.device)
    end
    if t0 then recordWork(getTimestampMs() - t0, getTimestampMs()) end
end)

local function validQueue(queue, count)
    if type(queue) ~= "table" or #queue == 0 or #queue > count then return false end
    for i = 1, #queue do
        local idx = queue[i]
        if type(idx) ~= "number" or idx < 1 or idx > count or math.floor(idx) ~= idx then
            return false
        end
    end
    return true
end

local function playNext(player, state, device, cfg, outgoing)
    local data = device.data
    local legacy = player:getModData()
    local show = data.rmProgramme or legacy.rmProgramme or {count=0}
    local slot, day = currentSlot()
    local segment
    if show.day ~= day or show.slot ~= slot then
        segment = slot
    elseif cfg.every > 0 and show.count >= cfg.every then
        segment = "Break"
    end
    local count = #RadioMagicTracks
    if show.total ~= count or not show.seed or not validQueue(show.queue, count) then
        show.seed = ZombRand and (math.floor(ZombRand(1000000000)) + 1) or math.random(1000000000)
        show.avoid = show.last
        show.queue = fillQueue(count, show.avoid, show.seed)
        show.total = count
    end
    local index = show.queue[#show.queue]
    local fadeMs
    if outgoing then
        if segment or RadioMagicTracks[index] == outgoing.track then return true end
        local nextDuration = RadioMagicDurations[RadioMagicTracks[index]]
        if not nextDuration then return true end
        fadeMs = math.min(cfg.crossfadeMs, outgoing.duration/2, nextDuration/2)
        local remaining = outgoing.duration - outgoing.elapsed
        if remaining > fadeMs or remaining < 150 then return true end
        fadeMs = math.floor(remaining)
    end
    state.index = index
    state.clip = nil
    local variant
    if segment then
        variant = show[segment] == 1 and 2 or 1
        state.clip = "FM_" .. segment .. (variant == 1 and "1" or "2")
    end
    if not play(device, nil, state, outgoing, fadeMs, show) then
        if outgoing then outgoing.duration = nil end
        return false
    end
    if segment then
        show[segment] = variant
        show.day, show.slot, show.count = day, slot, 0
    else
        table.remove(show.queue)
        show.last = index
        show.count = show.count + 1
    end
    if legacy.rmProgramme == show then legacy.rmProgramme = nil end
    data.rmProgramme = show
    return true
end

-- Opening a radio registers only that device. No world or inventory scans.
function RM.watchRadio(player, device, radio, kind)
    if not radio or radio:getIsTelevision() or kind == "VehiclePart" then return end
    local d = receiverDevice(player, device, radio, kind)
    if not d then return end
    local previous = receivers[d.item]
    if previous and previous.device.world == d.world and previous.device.radio == radio then return end
    if previous and sessions[d.item] and sessions[d.item].station then RM.stop(previous.device) end
    receivers[d.item] = {device=d}
end

local function attached(d)
    if d.car then
        return d.car:getSquare() and d.part:getInventoryItem() == d.item
            and d.part:getDeviceData() == d.radio
    end
    if d.world then
        return d.world:getSquare() and d.world:getObjectIndex() >= 0
            and d.world:getDeviceData() == d.radio
    end
    return RM.carried(d.player, d.item)
end

local function warmSound(emitter, name)
    if not name or audioCache.loaded[name] or hasSound(name) == false then return false end
    local t0 = debugEnabled() and getTimestampMs() or nil
    local handle
    if emitter.playSoundImpl then
        handle = emitter:playSoundImpl(name, false, nil)
    else
        handle = emitter:playSound(name)
    end
    if handle and handle ~= 0 then
        emitter:setVolume(handle, 0)
        stopHandle(emitter, handle)
        recordLoaded(name)
        if t0 then recordLoadTime(getTimestampMs() - t0, name) end
        return true
    end
    return false
end

-- Pure-Lua staggered preload: warm at most 1 uncached layer per tick (>=500 ms
-- spacing) before an FM crossfade so multi-layer OGG decodes do not stack.
local function preloadNext(s, cfg, now)
    if s.remote or not s.station or s.station.clip or s.outgoing or not s.duration then return end
    if now < nextPreloadAt then return end
    local lowCPU = not (SandboxVars and SandboxVars.RadioMagic and SandboxVars.RadioMagic.LowCPU == false)
    if lowCPU or cfg.singleLayer == true then return end
    local d = s.device
    local radio = d.radio
    if not radio or distance(d) >= RMAcoustics.reach(radio:getDeviceVolume()) then return end
    local show = d.data.rmProgramme
    local count = #RadioMagicTracks
    if not show or show.total ~= count or not validQueue(show.queue, count) then return end
    local slot, day = currentSlot()
    if show.day ~= day or show.slot ~= slot then return end
    if cfg.every > 0 and show.count >= cfg.every then return end
    local nextId = RadioMagicTracks[show.queue[#show.queue]]
    if not nextId or nextId == s.track or not RadioMagicDurations then return end
    local nextDuration = RadioMagicDurations[nextId]
    if not nextDuration then return end
    local fadeMs = math.min(cfg.crossfadeMs, s.duration / 2, nextDuration / 2)
    local remaining = s.duration - s.elapsed
    if remaining <= fadeMs + 150 or remaining > fadeMs + 2400 then return end
    local mode = s.mode
    local base = resolveLayerSound(nil, nextId, mode)
    local candidates = { base }
    if (d.car or d.world) and mode.distanceEQ then
        local farName = resolveFar(nil, nextId, mode, base)
        if farName then table.insert(candidates, farName) end
    end
    if d.car and mode.cabin and cfg.cabinLayer == true then
        table.insert(candidates, base .. "Cabin")
    end
    for _, name in ipairs(candidates) do
        if not audioCache.loaded[name] and hasSound(name) ~= false then
            if warmSound(s.emitter, name) then
                nextPreloadAt = now + 500
                return
            end
        end
    end
end

local function updateReceiver(state, now)
    local d = state.device
    local radio = d.radio
    local cfg = RadioMagicFM
    local active = sessions[d.item]
    local connected = not d.player:isDead() and attached(d) and not isBrokenRadio(d)
    local tuned = connected and radio:getIsTurnedOn() and not radio:hasMedia()
        and radio:getChannel() == cfg.channel and #RadioMagicTracks > 0
    if not tuned then
        if active and active.station == state then RM.stop(d) end
        if state.muted and not active then radio:cleanSoundsAndEmitter() end
        state.muted, state.ready, state.control = nil, nil, nil
        if not connected or (d.car and d.player:getVehicle() ~= d.car)
            or (d.world and distance(d) > 35) then
            receivers[d.item] = nil
        end
        return
    end
    if active then
        if active.station ~= state or active.outgoing or not active.duration
            or not active.emitter:isPlaying(active.near) then return end
        if cfg.preload ~= false then
            preloadNext(active, cfg, now)
        end
        if cfg.crossfadeMs <= 0 or active.elapsed < active.duration - cfg.crossfadeMs then return end
    end
    if isClient() and d.car then
        local driver = d.car:getDriver()
        if not state.control and (d.player:getVehicle() ~= d.car or (driver and driver ~= d.player)) then return end
    end
    -- Let a loaded vehicle finish its song. Avoid cold loads beyond audible range.
    local rangeScale = d.car and (RM.profile(d.car).range or 1) or 1
    if distance(d) >= RMAcoustics.reach(radio:getDeviceVolume(), rangeScale) then return end
    if state.ready and now < state.ready then
        local fm = radio:getEmitter()
        if fm then
            fm:setVolumeAll(0)
            state.muted = true
        end
        return
    end
    state.muted = nil
    if not playNext(d.player, state, d, cfg, active) then state.ready = now + 5000 end
end

local function tune(player)
    local now = getTimestampMs()
    if nextCheck[player] and now < nextCheck[player] then return end
    nextCheck[player] = now + 100
    local car = player:getVehicle()
    local part = car and car:getPartById("Radio")
    local item = part and part:getInventoryItem()
    if item and not receivers[item] and part:getDeviceData() then
        receivers[item] = {device=RM.device(player, item, part)}
    end
    for _,state in pairs(receivers) do
        if state.device.player == player then updateReceiver(state, now) end
    end
end

local function countSessionChannels(s)
    local n = 0
    if s.near then n = n + 1 end
    if s.far then n = n + 1 end
    if s.cabin then n = n + 1 end
    return n
end

-- Mod-only diagnostics (active in debug mode): Radio Magic main-thread Lua+load
-- wall time and FMOD audio RAM cached by Radio Magic handles (excludes other mods).
function RM.debugStats()
    local sessCount, remoteCount, chanCount, recvCount = 0, 0, 0, 0
    for _, s in pairs(sessions) do
        sessCount = sessCount + 1
        if s.remote then remoteCount = remoteCount + 1 end
        chanCount = chanCount + countSessionChannels(s)
        if s.outgoing then chanCount = chanCount + countSessionChannels(s.outgoing) end
    end
    for _ in pairs(receivers) do recvCount = recvCount + 1 end
    return {
        luaMsPerSec = dbg.rateMsPerSec,
        luaCpuPct = dbg.rateMsPerSec / 10,
        peakTickMs = dbg.peakMs,
        lastLoadMs = dbg.lastLoadMs,
        lastLoadName = dbg.lastLoadName,
        audioRamBytes = audioCache.bytes,
        audioRamMiB = audioCache.bytes / 1048576,
        cachedSounds = audioCache.count,
        estimatedSounds = audioCache.estimated,
        sessions = sessCount,
        remoteSessions = remoteCount,
        channels = chanCount,
        receivers = recvCount,
    }
end

Events.OnPlayerUpdate.Add(function(player)
    local t0 = debugEnabled() and getTimestampMs() or nil
    for _, s in pairs(sessions) do
        local d = s.device
        if d.player == player then
            local valid = not player:isDead() and s.emitter:isPlaying(s.near)
            if s.remote then
                valid = valid and getTimestampMs()-s.remote.heard < 15000
            elseif isClient() and not s.station and (not d.data.disc or not RM.carried(player, d.data.disc)) then
                d.data.disc, d.data.rmCD = nil, nil
                valid = false
            end
            if isBrokenRadio(d) then valid = false end
            if d.radio then valid = valid and d.radio:getIsTurnedOn() and not d.radio:hasMedia() end
            if not s.remote and isPortableDeck(d) then
                local nowHours = getGameTime and getGameTime():getWorldAgeHours()
                if nowHours and s.lastWorldHours and nowHours > s.lastWorldHours then
                    local elapsedMin = (nowHours - s.lastWorldHours) * 60
                    RM.initDeckBattery(d)
                    d.data.rmBattery = math.max(0, (d.data.rmBattery or 0) - 0.0003 * elapsedMin)
                end
                s.lastWorldHours = nowHours
                valid = valid and RM.deckHasPower(d)
            end
            if d.car then
                valid = valid and d.car:getSquare() and d.part:getInventoryItem() == d.item
            elseif d.world then
                valid = valid and d.world:getSquare() and d.world:getObjectIndex() >= 0
            else
                valid = valid and RM.carried(player, d.item)
            end
            if valid then
                if s.far and not s.emitter:isPlaying(s.far) then s.far = nil end
                if s.cabin and not s.emitter:isPlaying(s.cabin) then
                    s.cabin, s.lastCabin = nil, nil
                end
                if s.broadcast and getTimestampMs()-s.sent >= 4000 then
                    s.sent = getTimestampMs()
                    sendClientCommand(player, "RadioMagic", "alive", s.broadcast)
                end
                if s.station then
                    s.elapsed = s.elapsed + getGameTime():getRealworldSecondsSinceLastUpdate() * 1000
                end
                -- Keep timing and heartbeats accurate even when mixing less often.
                local now = getTimestampMs()
                if s.remote and d.car and s.spatial then
                    local tx, ty, tz = RMAcoustics.emitterTarget(d.car, s.profile or DEFAULT_PROFILE, s.carInfo)
                    updateEmitterPos(s, tx, ty, tz, false)
                end
                if not s.remote or s.outgoing or not s.spatial or player:getVehicle() == d.car
                    or not s.nextMix or now >= s.nextMix then
                    updateMix(s)
                    if s.remote then s.nextMix = now + 50 end
                end
            else
                if s.station then s.station.ready = getTimestampMs() + RadioMagicFM.gapMs end
                RM.stop(d)
            end
        end
    end
    tune(player)
    if t0 then recordWork(getTimestampMs() - t0, getTimestampMs()) end
end)
Events.OnGameStart.Add(function()
    sessions, trays, receivers, nextCheck = {}, {}, {}, {}
    nextPreloadAt = 0
    dbg.winStart, dbg.winWorkMs, dbg.rateMsPerSec, dbg.peakMs, dbg.peakAt = 0, 0, 0, 0, 0
end)

-- The stock radio window closes at ten tiles. Keep the nearest playing
-- vehicle readable beyond that range, without keeping its controls open.
Events.OnPostUIDraw.Add(function()
    local isDbg = debugEnabled()
    local t0 = isDbg and getTimestampMs() or nil
    local nearest
    for _, s in pairs(sessions) do
        if s.device.car and s.distance > 0 and s.lastNear + s.lastFar > 0
            and (not nearest or s.distance < nearest.distance) then
            nearest = s
        end
    end
    if nearest then
        local index = nearest.device.player:getPlayerNum()
        local x = getPlayerScreenLeft(index) + getPlayerScreenWidth(index)/2
        local y = getPlayerScreenTop(index) + getPlayerScreenHeight(index) - 68
        local level = math.floor(100*(nearest.lastNear + nearest.lastFar) + 0.5)
        local text = "Radio Magic   /   " .. math.floor(nearest.distance) .. " " .. getText("UI_RadioMagic_Tiles") .. "   /   " .. level .. "%"
        getTextManager():DrawStringCentre(UIFont.Small, x+1, y+1, text, 0, 0, 0, 1)
        getTextManager():DrawStringCentre(UIFont.Small, x, y, text, 0.65, 1, 0.8, 1)
    end
    if isDbg and getSpecificPlayer and getSpecificPlayer(0) and getPlayerScreenLeft and getTextManager then
        local st = RM.debugStats()
        local ramTag = st.estimatedSounds > 0
            and string.format("AudioRAM~: %.1f MiB (%d, %d est)", st.audioRamMiB, st.cachedSounds, st.estimatedSounds)
            or string.format("AudioRAM: %.1f MiB (%d)", st.audioRamMiB, st.cachedSounds)
        local line = string.format(
            "RM DBG | Lua+Load: %.1fms/s (%.2f%%) pk %dms | Load: %dms | %s | Sess: %d | Ch: %d",
            st.luaMsPerSec, st.luaCpuPct, st.peakTickMs, st.lastLoadMs, ramTag, st.sessions, st.channels
        )
        local x = getPlayerScreenLeft(0) + getPlayerScreenWidth(0)/2
        local y = getPlayerScreenTop(0) + getPlayerScreenHeight(0) - 90
        getTextManager():DrawStringCentre(UIFont.Small, x+1, y+1, line, 0, 0, 0, 1)
        getTextManager():DrawStringCentre(UIFont.Small, x, y, line, 0.95, 0.85, 0.45, 1)
    end
    if t0 then recordWork(getTimestampMs() - t0, getTimestampMs()) end
end)
