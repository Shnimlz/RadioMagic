-- The native radio owns power, tuning, VOIP and microphone consent.
if not isServer() and not isClient() then return end

RMBroadcast = { module = "RadioMagicBroadcasting" }
local B = RMBroadcast

function B.integer(value, low, high)
    return type(value) == "number" and value >= low and value <= high and value == math.floor(value)
end

function B.channel(value)
    return B.integer(value, 10000, 500000) and value % 200 == 0
end

function B.protected(channel)
    if channel == 99400 then return true end
    local radio = getZomboidRadio()
    return radio and radio:getChannelName(channel) ~= nil
end

function B.admin(player)
    local role = player:getRole()
    return role and string.lower(role:getName()) == "admin" or false
end

local function ham(name)
    return name == "Base.HamRadio1" or name == "Base.HamRadioMakeShift"
end

-- A dropped radio has an IsoRadio and a separate inventory item on that square.
-- A placed furniture radio uses the tile's CustomItem instead.
function B.model(device)
    if instanceof(device, "Radio") then
        if ham(device:getFullType()) then return device end
    elseif instanceof(device, "IsoRadio") and device:getSquare() then
        local id = device:getModData().RadioItemID
        if id ~= nil then
            local objects = device:getSquare():getWorldObjects()
            for i = 0, objects:size() - 1 do
                local item = objects:get(i):getItem()
                if item and item:getID() == id and instanceof(item, "Radio") and ham(item:getFullType()) then
                    return item
                end
            end
        else
            local properties = device:getProperties()
            if properties and ham(properties:get("CustomItem")) then return device end
        end
    end
end

function B.near(player, x, y, z)
    -- Stay within the four-tile roaming scan used by the native VOIP client.
    local dx, dy = math.floor(player:getX()) - x, math.floor(player:getY()) - y
    return math.floor(player:getZ()) == z and dx * dx + dy * dy <= 16
end

function B.ready(data, channel, checkLocalMic)
    if not data or not data:getIsTurnedOn() then return "Off" end
    if not data:getIsTwoWay() or data:isNoTransmit() or data:getTransmitRange() <= 0
        or data:isPlayingMedia() then return "Invalid" end
    if data:getChannel() ~= channel or not B.channel(channel)
        or channel < data:getMinChannelRange() or channel > data:getMaxChannelRange() then
        return "Tune"
    end
    if B.protected(channel) then return "Protected" end
    if checkLocalMic and data:getMicIsMuted() then return "Muted" end
    return nil
end
