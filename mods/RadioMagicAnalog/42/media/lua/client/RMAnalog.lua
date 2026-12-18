require "PZAPI/ModOptions"
require "RMVehicleProfiles"

RadioMagicModes = {
    { label = "Radio Mode", suffix = "Radio", distanceEQ = true, cabin = true },
    { label = "Warm Tape", suffix = "Tape", distanceEQ = true, cabin = true },
    { label = "Original", suffix = "Clean" },
    { label = "Stereo", suffix = "Stereo", distanceEQ = true, cabin = true },
    { label = "Bass Boost", suffix = "Bass", distanceEQ = true, cabin = true, fallback = "Stereo" },
}

local modeBySuffix = {}
for i, mode in ipairs(RadioMagicModes) do
    modeBySuffix[mode.suffix] = i
end

local api = PZAPI.ModOptions
local menu = api:getOptions("RadioMagicAnalog")
if not menu then
    menu = api:create("RadioMagicAnalog", "UI_RadioMagic_Title")
    menu:addDescription("UI_RadioMagic_Help")
    local preset = menu:addComboBox("Preset", "UI_RadioMagic_Preset", "UI_RadioMagic_Help")
    preset:addItem("UI_RadioMagic_Radio")
    preset:addItem("UI_RadioMagic_Tape")
    preset:addItem("UI_RadioMagic_Clean")
    preset:addItem("UI_RadioMagic_Auto", true)
    preset:addItem("UI_RadioMagic_Stereo")
    preset:addItem("UI_RadioMagic_Bass")
end

RadioMagicOverrides = RadioMagicOverrides or {}

local function copyProfile(base, extra)
    local out = {}
    for k, v in pairs(base) do out[k] = v end
    if type(extra) == "table" then
        for k, v in pairs(extra) do out[k] = v end
    end
    return out
end

function RadioMagicVehicleProfile(car)
    local script = car and car.getScript and car:getScript()
    local key = script and script:getFullName()
    local base = RMVehicleProfiles.resolve(key)
    local custom = key and RadioMagicOverrides[key]
    if type(custom) == "string" then
        if modeBySuffix[custom] then
            local p = copyProfile(base)
            p.preset = custom
            return p
        end
    elseif type(custom) == "table" then
        return copyProfile(base, custom)
    end
    return base
end

local function factoryMode(car)
    local prof = RadioMagicVehicleProfile(car)
    local idx = prof and prof.preset and modeBySuffix[prof.preset]
    return idx or 1
end

function RadioMagicPreset(car)
    local selected
    if isClient() then
        local server = SandboxVars and SandboxVars.RadioMagic
        selected = server and server.Preset
    else
        selected = menu:getOption("Preset"):getValue()
    end
    selected = tonumber(selected) or 4
    if selected == 4 then
        selected = factoryMode(car)
    elseif selected == 5 then
        selected = 4
    elseif selected == 6 then
        selected = 5
    elseif selected < 1 or selected > 6 then
        selected = 1
    end
    return RadioMagicModes[selected] or RadioMagicModes[1]
end
