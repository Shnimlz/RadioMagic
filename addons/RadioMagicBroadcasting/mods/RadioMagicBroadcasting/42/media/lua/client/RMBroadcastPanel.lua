if not isClient() then return end
require "RMBroadcastClient"
require "RadioCom/ISRadioWindow"
require "RadioCom/RadioWindowModules/RWMPanel"
require "RadioCom/RadioWindowModules/RWMGeneral"
require "ISUI/ISButton"

local B = RMBroadcast
local Panel = RWMPanel:derive("RMBroadcastPanel")
local height = getTextManager():getFontHeight(UIFont.Small) + 8
local function text(key)
    return getText("UI_RMBroadcast_" .. key)
end

function Panel:createChildren()
    local function button(x, callback)
        local b = ISButton:new(x, height + 4, (self.width - 24) / 2, height, "", self, callback)
        b:initialise()
        self:addChild(b)
        return b
    end
    self.toggle = button(8, Panel.transmit)
    self.toggle.tooltip = text(RMBroadcastStation and "DspHint" or "NativeHint")
    self.reserve = button(self.width / 2 + 4, Panel.manage)
    self:setHeight(2 * height + 12)
end

function Panel:readFromObject(player, device, data, kind)
    if player:getPlayerNum() ~= 0 or not B.model(device) then return false end
    RWMPanel.readFromObject(self, player, device, data, kind)
    self.nextRefresh = 0
    self:refresh()
    return true
end

function Panel:transmit()
    self:refresh()
    if self.toggle.enable then B.request(self.player, self.device, self.mine and "stop" or "start") end
end

function Panel:manage()
    self:refresh()
    if self.reserve.enable then B.request(self.player, self.device, self.permanent and "unreserve" or "reserve") end
end

function Panel:refresh()
    local channel = self.deviceData:getChannel()
    local station = B.station(channel)
    local busy = station and station.owner >= 0
    local admin = B.admin(self.player)
    self.mine = busy and station.owner == self.player:getOnlineID()
    self.permanent = station and station.permanent
    local problem = B.ready(self.deviceData, channel, true)
    if not B.synced then problem = "Connecting"
    elseif self.deviceType == "IsoObject" then
        local sq = self.device:getSquare()
        if not sq or not B.near(self.player, sq:getX(), sq:getY(), sq:getZ()) then problem = "Near" end
    end
    local message = B.message(channel)
    local canHost = not problem and not busy and message ~= "Requesting" and (admin or not self.permanent)
    self.toggle:setWidth(admin and (self.width - 24) / 2 or self.width - 16)
    self.toggle:setEnable(self.mine or canHost or false)
    self.toggle:setTitle(text(self.mine and "Stop" or "Start"))
    self.reserve:setVisible(admin)
    self.reserve:setEnable(admin and not busy and (not problem or problem == "Muted"))
    self.reserve:setTitle(text(self.permanent and "Unreserve" or "Reserve"))
    self.status = text(message or (self.mine and "OnAir") or (busy and "Busy")
        or (self.permanent and not admin and "Reserved") or problem or (self.permanent and "Admin") or "Free")
end

function Panel:update()
    RWMPanel.update(self)
    if not self.deviceData then return end
    local now = getTimestampMs()
    if now >= self.nextRefresh then
        self.nextRefresh = now + 250
        self:refresh()
    end
end

function Panel:render()
    RWMPanel.render(self)
    if self.status then
        self:drawTextCentre(self.status, self.width / 2, 5, self.mine and 0.35 or 1, 1, 0.86, 1, UIFont.Small)
    end
end

if not ISRadioWindow.rmBroadcastBase then
    ISRadioWindow.rmBroadcastBase = ISRadioWindow.createChildren
    function ISRadioWindow:createChildren()
        ISRadioWindow.rmBroadcastBase(self)
        self:addModule(Panel:new(0, 0, self.width, 0), text("Title"), true)
    end
end

-- Keep the standard channel field current on portable, vehicle and world receivers.
if not RWMGeneral.rmBroadcastInfo then
    RWMGeneral.rmBroadcastInfo = RWMGeneral.setInfoLines
    function RWMGeneral:setInfoLines()
        RWMGeneral.rmBroadcastInfo(self)
        self.rmBroadcastRevision = B.revision
        if not self.deviceData or self.isTv then return end
        local station = B.station(self.deviceData:getChannel())
        if not station then return end
        for _, row in ipairs(self.infoLines) do
            if row.prefix == getText("IGUI_RadioChannel") .. ":   " then
                row.line = text(station.owner >= 0 and "Live" or "Standby")
                break
            end
        end
    end

    RWMGeneral.rmBroadcastUpdate = RWMGeneral.update
    function RWMGeneral:update()
        RWMGeneral.rmBroadcastUpdate(self)
        if self.deviceData and self.rmBroadcastRevision ~= B.revision then self:setInfoLines() end
    end
end
