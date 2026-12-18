require "RadioCom/RadioWindowModules/RWMGeneral"
require "RMPlayer"
require "RadioCom/ISRadioWindow"
require "RadioCom/RadioWindowModules/RWMPanel"
require "ISUI/ISComboBox"
require "ISUI/ISButton"

local RM = RMPlayer
local Panel = RWMPanel:derive("RMDiscPanel")
local Deck = ISCollapsableWindow:derive("RMDeckWindow")
local row = getTextManager():getFontHeight(UIFont.Small) + 14
local windows = {}

function Panel:createChildren()
    local w = self.width - 20
    local function button(x, y, width, text, action)
        local b = ISButton:new(x+10, y*row+8, width, row-4, text, self, action)
        b:initialise()
        self:addChild(b)
        return b
    end
    self.list = ISComboBox:new(10, 8, w-36, row-4, self, nil)
    self.list:initialise()
    self:addChild(self.list)
    self.refresh = button(w-32, 0, 32, "...", Panel.scan)
    self.slot = button(0, 1, w/2-2, getText("UI_RadioMagic_Insert"), Panel.changeDisc)
    self.play = button(w/2+2, 1, w/2-2, getText("UI_RadioMagic_Play"), Panel.toggle)
    if self.portable then
        self.less = button(0, 3, 36, "-", Panel.volume)
        self.more = button(w-36, 3, 36, "+", Panel.volume)
        self.battery = button(0, 5, w, getText("UI_RadioMagic_EjectBattery"), Panel.toggleBattery)
    end
    self:setHeight(14 + row*(self.portable and 6 or 4))
end

function Panel:clear()
    RWMPanel.clear(self)
    self.source = nil
end

function Panel:readFromObject(player, part, radio, kind)
    if kind ~= "VehiclePart" or not part:getInventoryItem() then return false end
    RWMPanel.readFromObject(self, player, part, radio, kind)
    self.source = RM.device(player, part:getInventoryItem(), part)
    self:scan()
    return true
end

function Panel:scan()
    local d = self.source
    if not d then return end
    self.list:clear()
    local active = RM.session(d)
    local loaded = active and active.remote and active.device.data.rmCD or d.data.rmCD
    self.list.selected = 0
    for _, id in ipairs(RadioMagicTracks) do
        local kind = RM.typeOf(id)
        if loaded == id or (not loaded and d.player:getInventory():getFirstTypeRecurse(kind)) then
            local title = string.gsub(getItemNameFromFullType(kind), "^Radio Magic CD %- ", "")
            self.list:addOptionWithData(title, kind)
        end
    end
    if self.list:isEmpty() then self.list:addOption(getText((loaded and "UI_RadioMagic_Missing") or "UI_RadioMagic_Empty")) end
    self.missing = loaded and not RM.hasTrack(loaded)
    self.loaded = loaded
    self.list:setEnabled(not self.loaded)
    self.refresh:setEnable(not self.loaded)
    self:sync()
end

function Panel:changeDisc()
    local d = self.source
    if d.data.rmCD then
        RM.eject(d)
    else
        local kind = self.list:getOptionData(self.list.selected)
        if kind then RM.insert(d, d.player:getInventory():getFirstTypeRecurse(kind)) end
    end
    self:scan()
end

function Panel:toggle()
    local d = self.source
    if not RM.access(d) then return end
    if RM.playingCD(d) then RM.stop(d) else RM.play(d) end
    self:sync()
end

function Panel:volume(button)
    local d = self.source
    if not RM.access(d) then return end
    local delta = button == self.more and 1 or -1
    d.data.rmVolume = math.max(0, math.min(10, d.data.rmVolume + delta))
end

function Panel:toggleBattery()
    local d = self.source
    if not d or not self.portable or not RM.access(d) then return end
    RM.initDeckBattery(d)
    if d.data.rmHasBattery then
        RM.ejectBattery(d)
    else
        local bat = d.player:getInventory():getFirstTypeRecurse("Base.Battery")
        if bat then RM.insertBattery(d, bat) end
    end
    self:sync()
end

function Panel:sync()
    local d = self.source
    local access = RM.access(d)
    local active = RM.session(d)
    if active and active.remote then
        self.slot:setEnable(false)
        self.slot:setTitle(active.station and "99.4 FM" or getText("UI_RadioMagic_Shared"))
        self.play:setEnable(false)
        self.play:setTitle(getText("UI_RadioMagic_Convoy"))
        return
    end
    if self.missing then
        self.slot:setTitle(getText("UI_RadioMagic_Missing"))
        self.slot:setEnable(false)
        self.play:setEnable(false)
        return
    end
    local power = not d.radio or d.radio:getIsTurnedOn()
    local deckPowered = not self.portable or RM.deckHasPower(d)
    local broken = (d.data and d.data.rmBroken) or (d.world and d.world.getModData and d.world:getModData().rmBroken)
    if self.portable and self.battery then
        RM.initDeckBattery(d)
        if d.data.rmHasBattery then
            local pct = math.floor((d.data.rmBattery or 0) * 100 + 0.5)
            self.battery:setTitle(getText("UI_RadioMagic_EjectBattery") .. " (" .. pct .. "%)")
            self.battery:setEnable(access)
        else
            local hasSpare = d.player:getInventory():getFirstTypeRecurse("Base.Battery") ~= nil
            self.battery:setTitle(getText("UI_RadioMagic_InsertBattery"))
            self.battery:setEnable(access and hasSpare)
        end
    end
    self.slot:setTitle(self.loaded and getText("UI_RadioMagic_Eject") or getText("UI_RadioMagic_Insert"))
    self.slot:setEnable(access and (self.loaded ~= nil or self.list:getOptionData(self.list.selected) ~= nil))
    local occupied = d.radio and d.radio:hasMedia()
    if occupied then self.slot:setEnable(false) end
    self.play:setEnable(access and power and deckPowered and not broken and self.loaded ~= nil and not occupied)
    if d.car then
        self.play:setTitle(RM.playingCD(d) and getText("UI_RadioMagic_Return") or getText("UI_RadioMagic_PlayCD"))
    else
        self.play:setTitle(RM.playingCD(d) and getText("UI_RadioMagic_Stop") or getText("UI_RadioMagic_Play"))
    end
end

function Panel:update()
    RWMPanel.update(self)
    local d = self.source
    if not d then return end
    if self.portable and not RM.access(d) then self.parent:close() return end
    local active = RM.session(d)
    local loaded = active and active.remote and active.device.data.rmCD or d.data.rmCD
    if self.loaded ~= loaded then self:scan() else self:sync() end
end

function Panel:render()
    RWMPanel.render(self)
    local d = self.source
    if not d then return end
    local eq = "EQ   /   " .. RM.mode(d).label
    local current = RM.session(d)
    if d.car and RM.profile then
        local prof = RM.profile(d.car)
        if prof and prof.era and prof.era ~= "default" then
            eq = eq .. " (" .. prof.era .. ")"
        end
    end
    if current and current.seal and d.car and not current.spatial then
        eq = eq .. "   /   " .. getText("UI_RadioMagic_Cabin") .. " " .. math.floor(current.seal*100+0.5) .. "%"
    end
    self:drawTextCentre(eq, self.width/2, 10+row*2, 0.86, 0.86, 0.86, 1, UIFont.Small)
    local y = 8 + row*3
    if self.portable then
        local step = (self.width - 110)/10
        for i=1,10 do
            local lit = i <= d.data.rmVolume
            self:drawRect(56 + (i-1)*step, y+8, step-3, row-20, lit and 1 or 0.18, 0.4, 0.95, 0.55)
        end
        y = y + row
    end
    local s = RM.session(d)
    local broken = (d.data and d.data.rmBroken) or (d.world and d.world.getModData and d.world:getModData().rmBroken)
    local status = self.loaded and getText("UI_RadioMagic_Ready") or getText("UI_RadioMagic_Select")
    if broken then
        status = getText("UI_RadioMagic_Broken")
    elseif self.portable and not RM.deckHasPower(d) then
        status = getText("UI_RadioMagic_NoBattery")
    elseif s and s.station then
        status = string.format("%.1f FM   /   %d%%   /   %d %s", RadioMagicFM.channel/1000, math.floor(100*(s.lastNear+s.lastFar+(s.lastCabin or 0))+0.5), math.floor(s.distance), getText("UI_RadioMagic_Tiles"))
    elseif s then
        status = string.format("CD   /   %d%%   /   %d %s", math.floor(100*(s.lastNear+s.lastFar+(s.lastCabin or 0))+0.5), math.floor(s.distance), getText("UI_RadioMagic_Tiles"))
    elseif self.missing then
        status = getText("UI_RadioMagic_Missing")
    elseif #RadioMagicTracks == 0 then
        status = getText("UI_RadioMagic_NoMusic")
    elseif d.radio and d.radio:hasMedia() then
        status = getText("UI_RadioMagic_Busy")
    elseif d.radio and not d.radio:getIsTurnedOn() then
        status = getText("UI_RadioMagic_Power")
    elseif d.car then
        status = "FM   /   " .. status
    end
    self:drawTextCentre(status, self.width/2, y+3, 0.55, 0.95, 0.7, 1, UIFont.Small)
end

function Deck:createChildren()
    ISCollapsableWindow.createChildren(self)
    local panel = Panel:new(0, self:titleBarHeight(), self.width, 0)
    panel.portable = true
    panel:initialise()
    self:addChild(panel)
    self.controls = panel
    self:setHeight(self:titleBarHeight() + panel:getHeight() + 4)
end

local function open(player, item)
    if not RM.carried(player, item) then return end
    local index = player:getPlayerNum()
    local window = windows[index]
    if not window then
        window = Deck:new(140, 170, math.max(360, row*11), 250)
        window:initialise()
        window:instantiate()
        window:setResizable(false)
        window:setTitle("Radio Magic   /   CD")
        windows[index] = window
    end
    window.controls.source = RM.device(player, item)
    window.controls:scan()
    if not window:isVisible() or not window.added then
        if not window.added then window:addToUIManager() end
        window.added = true
        window:setVisible(true)
    end
    window:bringToTop()
end

local function insertFromInventory(d, item)
    if not RM.insert(d, item) then return end
    if d.car then ISRadioWindow.activate(d.player, d.part) else open(d.player, d.item) end
end

Events.OnFillInventoryObjectContextMenu.Add(function(index, context, items)
    local player = getSpecificPlayer(index)
    if not player then return end
    for _, item in ipairs(ISInventoryPane.getActualItems(items)) do
        if RM.carried(player, item) then
            if item:getFullType() == "Base.RMDeck" then
                context:addOption(getText("UI_RadioMagic_Open"), player, open, item)
                return
            elseif RM.track(item) then
                local deck = player:getInventory():getFirstTypeRecurse("Base.RMDeck")
                if deck and not RM.data(player, deck).rmCD then
                    context:addOption(getText("UI_RadioMagic_Deck"), RM.device(player, deck), insertFromInventory, item)
                end
                local car = player:getVehicle()
                local part = car and car:getPartById("Radio")
                local radio = part and part:getInventoryItem()
                if radio and not RM.playingCD({item=radio}) and part:getDeviceData() and not part:getDeviceData():hasMedia() and not RM.data(player, radio).rmCD then
                    context:addOption(getText("UI_RadioMagic_Car"), RM.device(player, radio, part), insertFromInventory, item)
                end
                return
            end
        end
    end
end)

-- Append a separate module; vanilla Power and Volume remain authoritative.
ISRadioWindow.rmCreateBase = ISRadioWindow.rmCreateBase or ISRadioWindow.createChildren
function ISRadioWindow:createChildren()
    ISRadioWindow.rmCreateBase(self)
    self:addModule(Panel:new(0, 0, self.width, 0), "Radio Magic   /   CD", true)
end

-- The vanilla channel list only knows about native radio broadcasts.
if RWMGeneral then
    RWMGeneral.rmReadBase = RWMGeneral.rmReadBase or RWMGeneral.readFromObject
    function RWMGeneral:readFromObject(player, device, radio, kind)
        local enabled = RWMGeneral.rmReadBase(self, player, device, radio, kind)
        RM.watchRadio(player, device, radio, kind)
        return enabled
    end
    RWMGeneral.rmInfoBase = RWMGeneral.rmInfoBase or RWMGeneral.setInfoLines
    function RWMGeneral:setInfoLines()
        RWMGeneral.rmInfoBase(self)
        if self.deviceData and self.infoLines
            and not self.isTv and self.deviceData:getChannel() == RadioMagicFM.channel then
            for _,rowInfo in ipairs(self.infoLines) do
                if rowInfo.prefix == getText("IGUI_RadioChannel") .. ":   "
                    and rowInfo.line == getText("IGUI_RadioUknownChannel") then
                    rowInfo.line = #RadioMagicTracks > 0 and "Radio Magic" or getText("UI_RadioMagic_NoMusic")
                end
            end
        end
    end
end
