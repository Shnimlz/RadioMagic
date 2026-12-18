-- PZ objects and transports are simulated. Under BroadcastTest the VM and wire format are real.
if not loadMod then
    function loadMod(name) dofile("mods/RadioMagicBroadcasting/42/media/lua/" .. name) end
    function wire(args) return args end
end
local module = "RadioMagicBroadcasting"
local function eq(actual, expected, label)
    if actual ~= expected then error(label .. " expected " .. tostring(expected) .. " got " .. tostring(actual)) end
end
local server, client, enabled, now = false, false, true, 10000
function isServer() return server end
function isClient() return client end
function require() end
function getTimestampMs() return now end
function instanceof(o, t) return o and o.class == t end
function getServerOptions() return {getBoolean=function(_, key) return enabled and key == "VoiceEnable" end} end
function getZomboidRadio()
    return {getChannelName=function(_, channel) if channel == 90000 then return "Emergency" end end}
end
local function vector(...)
    local t = {...}
    function t:size() return #self end
    function t:get(index) return self[index + 1] end
    return t
end
local function events()
    local e = {}
    for _, name in ipairs({"OnClientCommand","OnServerCommand","OnInitGlobalModData","OnGameStart","OnDisconnect","OnTick"}) do
        e[name] = {Add=function(f) e[name].call = f end}
    end
    return e
end
Events = events()
for _,name in ipairs({"shared/RMBroadcast.lua","server/RMBroadcastServer.lua","client/RMBroadcastClient.lua","client/RMBroadcastPanel.lua"}) do
    loadMod(name)
end
eq(RMBroadcast, nil, "single player does not install API")
eq(Events.OnTick.call, nil, "single player has no update loop")
local saved, players, squares, network, last = {}, {}, {}, {}, nil
ModData = {getOrCreate=function(name) eq(name, module .. ".Permanent", "save namespace") return saved end}
function getPlayerByOnlineID(id) return players[id] end
function getCell()
    return {getGridSquare=function(_, x, y, z)
        if y == 10 and z == 0 then return squares[x] end
    end}
end
local function makePlayer(id, role)
    local p = {id=id, role=role, x=10, inventory={}}
    players[id] = p
    function p:getOnlineID() return self.id end
    function p:getPlayerNum() return 0 end
    function p:getRole() return {getName=function() return self.role end} end
    function p:isDead() return self.dead == true end
    function p:getInventory() return self.inventory end
    function p.inventory:getItemById(n) return self[n] end
    function p:getX() return self.x end
    function p:getY() return 10 end
    function p:getZ() return 0 end
    return p
end
local function radio(p, id, name)
    local d = {class="Radio", id=id, owner=p, fullType="Base." .. name, channel=95200, on=true, mute=false}
    if p then p.inventory[id] = d end
    function d:getID() return self.id end
    function d:getFullType() return self.fullType end
    function d:getContainer() return self.owner and self.owner.inventory end
    function d:getEquipWornOrHotbarParent() return self.owner end
    function d:getDeviceData() return self end
    function d:getChannel() return self.channel end
    function d:getIsTurnedOn() return self.on end
    function d:getIsTwoWay() return true end
    function d:getTransmitRange() return 6000 end
    function d:getMinChannelRange() return 10000 end
    function d:getMaxChannelRange() return 500000 end
    function d:isNoTransmit() return false end
    function d:isPlayingMedia() return false end
    function d:getMicIsMuted() return self.mute end
    function d:setMicIsMuted(value) self.mute = value end
    return d
end
local function place(x, dropped)
    local d = radio(nil, 63, "HamRadioMakeShift")
    d.class, d.index = "IsoRadio", 0
    local sq = {objects=vector(d), world=vector()}
    if dropped then
        local item = radio(nil, d.id, "HamRadioMakeShift")
        sq.world = vector({getItem=function() return item end})
    end
    function sq:getX() return x end
    function sq:getY() return 10 end
    function sq:getZ() return 0 end
    function sq:getObjects() return self.objects end
    function sq:getWorldObjects() return self.world end
    function d:getSquare() return sq end
    function d:getObjectIndex() return self.index end
    function d:getModData() return {RadioItemID=dropped and self.id or nil} end
    function d:getProperties() return {get=function(_, key) if key == "CustomItem" then return d.fullType end end} end
    squares[x] = sq
    return d
end
local srv, ui
local function restart()
    Events = events()
    server, client = true, false
    loadMod("shared/RMBroadcast.lua")
    loadMod("server/RMBroadcastServer.lua")
    srv = Events
    srv.OnInitGlobalModData.call(false)
end
function sendServerCommand(a, b, c, d)
    local target, command, data
    if d then target, command, data = a, c, d else command, data = b, c end
    last = {command=command, data=wire(data), target=target}
    table.insert(network, last)
    if ui and (not target or target == getSpecificPlayer(0)) then
        ui.OnServerCommand.call(module, command, last.data)
    end
end
local function call(p, cmd, args)
    last = nil
    now = now + 300
    srv.OnClientCommand.call(module, cmd, p, wire(args))
    return last and (last.data.code or last.command)
end
local function tick()
    last = nil
    now = now + 1100
    srv.OnTick.call()
    return last and last.data.owner
end
restart()
local a, b = makePlayer(1,"user"), makePlayer(2,"user")
local admin, admin2 = makePlayer(3,"Admin"), makePlayer(4,"admin")
local a1 = radio(a, -75, "HamRadio1")
local a2 = radio(a, 9, "HamRadio2")
local b1 = radio(b, 4, "HamRadioMakeShift")
local h1 = radio(admin, 4, "HamRadio1")
local h2 = radio(admin2, 4, "HamRadio1")
local first, second = {item=-75, channel=95200}, {item=4, channel=95200}
eq(call(a, "start", {item=9, channel=95200}), "Invalid", "military HAM excluded")
eq(call(a, "start", second), "Invalid", "other inventory")
eq(call(a, "start", {item=-75, channel=95600}), "Tune", "wrong channel")
eq(call(a, "start", {item=-75, channel=99500}), nil, "wrong tuning step")
eq(call(a, "reserve", {item=-75, channel=95200, admin=true}), "Denied", "forged role")
enabled = false
eq(call(a, "start", first), "Disabled", "server VOIP disabled")
enabled = true
for _, f in ipairs({99400,90000}) do
    a1.channel = f
    eq(call(a, "start", {item=-75,channel=f}), "Protected", "protected station")
end
a1.channel = 95200
eq(call(a, "start", first), "station", "hold frequency")
eq(last.data.owner, 1, "first owner")
srv.OnClientCommand.call(module, "start", b, wire(second))
eq(last.data.code, "Busy", "same instant race")
eq(call(admin, "reserve", second), "Busy", "admin cannot steal")
eq(call(b, "stop", second), nil, "non-owner stop ignored")
eq(call(b, "start", second), "Busy", "still occupied")
local spare = radio(a, 10, "HamRadio1")
spare.channel = 96200
eq(call(a, "start", {item=10, channel=96200}), "Hosting", "one active station per player")
a1.on = false
eq(call(b, "start", second), "station", "immediate takeover after power off")
eq(last.data.owner, 2, "next owner")
b1.channel = 95400
eq(tick(), -1, "retuned")
b1.channel = 95200
for _, reason in ipairs({"death", "disconnect", "drop", "power", "voice"}) do
    eq(call(b,"start",second), "station", reason .. " start")
    if reason == "death" then b.dead = true
    elseif reason == "disconnect" then players[2] = makePlayer(2,"user")
    elseif reason == "drop" then b.inventory[4] = nil
    elseif reason == "power" then b1.on = false
    else enabled = false end
    eq(tick(), -1, reason .. " release")
    b.dead, players[2], b.inventory[4], b1.on, enabled = false, b, b1, true, true
end
for _, x in ipairs({12,13}) do
    local d = place(x, x == 12)
    local args = {x=x, y=10, z=0, index=0, channel=95200}
    eq(call(a, "start", args), "station", "placed or dropped")
    a.x = 18
    eq(tick(), -1, "out of reach")
    eq(call(a, "start", args), "Invalid", "distant square")
    a.x = 10
    eq(call(a, "start", args), "station", "back in reach")
    d.index = -1
    eq(tick(), -1, "object removed")
    d.index = 0
    if x == 12 then d.id = 34 else d.fullType = "Base.HamRadio2" end
    eq(call(a, "start", args), "Invalid", "wrong object or radio item")
end
eq(call(admin, "reserve", second), "station", "permanent reservation")
eq(last.data.permanent, true, "reserved")
eq(call(b, "start", second), "Reserved", "reserved while idle")
eq(call(admin, "start", second), "station", "admin on air")
eq(call(admin2, "start", second), "Busy", "other admin cannot interrupt")
eq(call(admin2, "unreserve", second), "Busy", "cannot delete active reservation")
admin.role = "user"
eq(tick(), -1, "revoked role stops broadcasting")
eq(last.data.permanent, true, "staff reservation survives privilege loss")
admin.role = "admin"
eq(call(admin2, "start", second), "station", "another admin can host")
if reloadData then saved = reloadData(saved) end
restart()
eq(call(b, "sync", {}), "snapshot", "late join")
eq(last.data.rows[95200].permanent, true, "persistent across restart")
eq(last.data.rows[95200].owner, -1, "no persisted host")
eq(call(b, "unreserve", second), "Denied", "staff channel protected")
eq(call(admin, "unreserve", second), "station", "release permanent")
eq(last.data.permanent, false, "free again")
eq(call(b, "start", second), "station", "guest reclaim")
eq(call(b, "stop", second), "station", "explicit stop")
eq(call(b, "sync", {}), nil, "snapshot throttled")

-- Client receives the same data that would be sent to a listener.
local receiver = {}
function RMBroadcastStation(channel, owner) receiver[channel] = owner end
function RMBroadcastReset() receiver = {} end
function getSpecificPlayer(index) if index == 0 then return b end end
function sendClientCommand(p, mod, cmd, args) srv.OnClientCommand.call(mod, cmd, p, wire(args)) end
for ch=20000, 35200, 200 do saved[ch] = true end
Events = events()
server, client = false, true
loadMod("shared/RMBroadcast.lua")
loadMod("client/RMBroadcastClient.lua")
local B = RMBroadcast
ui = Events
ui.OnGameStart.call()
now = now + 5100
ui.OnTick.call()
eq(B.synced, true, "multi-packet snapshot")
eq(receiver[20000], -1, "first idle")
eq(receiver[35200], -1, "last idle")
eq(B.station(95200), nil, "free on client")
local active = #network
for i=1,600 do now = now + 17 ui.OnTick.call() end
eq(#network, active, "idle listeners send no heartbeats")
b1.mute = true
B.request(b,b1,"start")
eq(B.station(95200), nil, "refuse muted")
eq(b1.mute, true, "no automatic unmute")
b1.mute = false
B.request(b,b1,"start")
eq(receiver[95200], 2, "voice bridge owner")
b1.mute = true
now = now + 550
ui.OnTick.call()
eq(B.station(95200), nil, "local mute releases")
eq(receiver[95200], -2, "remove receiver restriction")
b1.mute = false
B.request(b,b1,"start")
B.request(b,b1,"stop")
eq(b1.mute, true, "stop mutes")
eq(B.station(95200), nil, "stop not blocked by start rate limit")
local listener = ui
ui = nil
b1.mute = false
now = now + 1000
B.request(b,b1,"start")
eq(B.message(95200), "Requesting", "await acknowledgement")
ui = listener
now = now + 5500
ui.OnTick.call()
eq(receiver[95200], 2, "recover from missed confirmation")
b1.mute = true
now = now + 550
ui.OnTick.call()
eq(B.station(95200), nil, "local mute after resync")
ui.OnDisconnect.call()
eq(B.synced, false, "reset client on disconnect")
eq(receiver[20000], nil, "clear stale channels")

-- Run the native RWMPanel and RWMGeneral with only the visual widgets stubbed.
if loadGame then
    UIFont = {Small=1}
    function getText(s) return s end
    function getTextManager()
        return {getFontHeight=function() return 16 end, MeasureStringX=function() return 100 end,
            MeasureStringY=function() return 16 end}
    end
    ISPanel = {}
    function ISPanel:derive(name)
        local o = {Type=name}
        self.__index = self
        return setmetatable(o, self)
    end
    function ISPanel:new() return self:derive("Panel") end
    function ISPanel:initialise() end
    function ISPanel:setHeight(h) self.height = h end
    function ISPanel:setWidth(w) self.width = w end
    function ISPanel:setTitle(t) self.title = t end
    function ISPanel:setEnable(v) self.enable = v end
    function ISPanel:setVisible(v) self.visible = v end
    function ISPanel:update() end
    function ISPanel:addChild() end
    ISPanelJoypad = ISPanel
    ISButton = ISPanel
    ISRadioWindow = {width=350}
    function ISRadioWindow:createChildren() self.base = true end
    function ISRadioWindow:addModule(panel) self.panel = panel panel:createChildren() end
    function b1:getIsTelevision() return false end
    loadGame("RWMPanel.lua")
    loadGame("RWMGeneral.lua")
    loadMod("client/RMBroadcastPanel.lua")
    ISRadioWindow:createChildren()
    eq(ISRadioWindow.base, true, "radio module chained")
    local panel = ISRadioWindow.panel
    now = now + 6000
    ui.OnTick.call()
    eq(panel:readFromObject(b,a2,a2,"InventoryItem"), false, "no UI for military radio")
    eq(panel:readFromObject(b,b1,b1,"InventoryItem"), true, "supported HAM window")
    eq(panel.toggle.enable, false, "button disabled while muted")
    eq(panel.reserve.visible, false, "normal user")
    b1.mute = false
    panel:transmit()
    panel:refresh()
    eq(panel.toggle.title, "UI_RMBroadcast_Stop", "stop action while live")
    local general = RWMGeneral:new(0,0,350,0)
    general:readFromObject(b,b1,b1,"InventoryItem")
    general:update()
    eq(general.infoLines[1].line, "UI_RMBroadcast_Live", "ordinary receiver label")
    panel:transmit()
    general:update()
    eq(general.infoLines[1].line, "IGUI_RadioUknownChannel", "restore vanilla label")
    panel:clear()
    panel:readFromObject(admin,h1,h1,"InventoryItem")
    eq(panel.reserve.visible, true, "staff controls")
    panel:manage()
    general:update()
    eq(general.infoLines[1].line, "UI_RMBroadcast_Standby", "reserved station label")
    panel:refresh()
    eq(panel.reserve.title, "UI_RMBroadcast_Unreserve", "staff release action")
end

-- Many simultaneous shows end on the same server tick. Each must be released once.
ui = nil
saved = {}
restart()
local group = {}
for index=1,128 do
    local player = makePlayer(100 + index, "user")
    local transmitter = radio(player, 101, "HamRadio1")
    transmitter.channel = 150000 + index * 200
    group[index] = player
    eq(call(player, "start", {item=101,channel=transmitter.channel}), "station", "concurrent stations")
end
local sent = #network
for i=1,300 do tick() end
eq(#network, sent, "no repeated state for stable shows over 330 simulated seconds")
for _, player in ipairs(group) do players[player.id] = nil end
tick()
eq(#network - sent, 128, "simultaneous cleanup")
for index=sent+1,#network do eq(network[index].data.owner, -1, "cleaned up") end
eq(call(admin,"sync",{}), "snapshot", "post-cleanup snapshot")
local stale = 0
for _ in pairs(last.data.rows) do stale = stale + 1 end
eq(stale, 0, "no stale channels")
