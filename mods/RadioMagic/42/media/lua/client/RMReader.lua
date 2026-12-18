require "RMPlayer"
require "RadioCom/RadioWindowModules/RWMMedia"

-- ISItemDropBox binds these functions during createChildren. Delegate all
-- ordinary CDs and VHS to PZ and only intercept our own catalog.
local RM = RMPlayer
local M = RWMMedia
if not M.rmOriginal then
    M.rmOriginal = {
        read=M.readFromObject, clear=M.clear, verify=M.verifyItem,
        add=M.addMediaAux, remove=M.removeMedia, toggle=M.togglePlayMedia, update=M.update
    }
end
local base = M.rmOriginal

function M:clear()
    self.rmReader = nil
    return base.clear(self)
end

function M:readFromObject(player, device, radio, kind)
    local ok = base.read(self, player, device, radio, kind)
    self.rmReader = nil
    if ok then
        self.rmReader = RM.reader(player, device, radio, kind)
    end
    return ok
end

function M:verifyItem(item)
    local current = self.rmReader and RM.session(self.rmReader)
    if current and current.remote then return false end
    local d = self.rmReader
    if d and d.data.rmCD then return false end
    if RM.track(item) then
        return d ~= nil and not d.radio:hasMedia() and RM.access(d) and RM.carried(d.player, item)
    end
    return base.verify(self, item)
end

function M:addMediaAux(item)
    local d = self.rmReader
    if d and d.data.rmCD then return end
    if RM.track(item) then
        if d then RM.insert(d, item) end
        return
    end
    return base.add(self, item)
end

function M:removeMedia()
    local d = self.rmReader
    if d and d.data.rmCD then
        if RM.eject(d) then self.mediaIndex = -9999 end
        return
    end
    return base.remove(self)
end

function M:togglePlayMedia()
    local d = self.rmReader
    if d and d.data.rmCD then
        if RM.access(d) then
            if RM.playingCD(d) then RM.stop(d) else RM.play(d) end
        end
        return
    end
    return base.toggle(self)
end

function M:update()
    local d = self.rmReader
    if not d then return base.update(self) end
    local session = RM.session(d)
    if not d.data.rmCD then
        base.update(self)
        if session and session.station then
            if not session.title then
                session.title = session.station.clip and "Luna" or string.gsub(getItemNameFromFullType(RM.typeOf(session.track)), "^Radio Magic CD %- ", "")
            end
            self.lcd:setText("FM / " .. session.title .. " *** ")
            self.lcd:setDoScroll(true)
        end
        return
    end
    ISPanel.update(self)
    local powered = d.radio:getIsTurnedOn()
    self.lcd:toggleOn(powered)
    self.itemDropBox:setStoredItemFake(self.cdTex)
    if self.rmTitleID ~= d.data.rmCD and not RM.hasTrack(d.data.rmCD) then
        self.toggleOnOffButton:setEnable(false)
        self.lcd:setText(getText("UI_RadioMagic_Missing"))
        self.lcd:setDoScroll(true)
        return
    end
    self.toggleOnOffButton:setEnable(powered and RM.access(d))
    self.toggleOnOffButton:setTitle(RM.playingCD(d) and self.textStop or self.textPlay)
    if self.rmTitleID ~= d.data.rmCD then
        self.rmTitleID = d.data.rmCD
        self.rmTitle = string.gsub(getItemNameFromFullType(RM.typeOf(self.rmTitleID)), "^Radio Magic CD %- ", "")
    end
    self.lcd:setText(self.rmTitle .. " *** ")
    self.lcd:setDoScroll(true)
end
