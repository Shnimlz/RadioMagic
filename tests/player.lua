local base = "mods/RadioMagic/42/media/lua/"
local hooks = {}
local clock, online = 0, false
function getTimestampMs() return clock end
function isClient() return online end
SandboxVars={RadioMagic={LowCPU=false}} -- exercise full DSP first
function getText(k) if k=="UI_RadioMagic_Language" then return arg[2] or "EN" end return k end
Events = setmetatable({}, {__index=function(_, event)
    return {Add=function(callback) hooks[event]=callback end}
end})
dofile(base.."shared/RMTracks.lua")
dofile(base.."shared/RMBaseDurations.lua")
dofile("mods/RadioMagicAnalog/42/media/lua/shared/RMAnalogAudio.lua")
local game=arg[1] or (os.getenv("HOME").."/.local/share/Steam/steamapps/common/ProjectZomboid/projectzomboid")
dofile(game.."/media/lua/client/PZAPI/ModOptions.lua")
package.loaded["PZAPI/ModOptions"]=true
dofile(base.."shared/RMAcoustics.lua")
package.loaded.RMAcoustics=true
dofile(base.."client/RMEnvironment.lua")
package.loaded.RMEnvironment=true
local noises, messages = {},{}
function addSound(_,x,y,z,r,v) table.insert(noises,{x=x,y=y,z=z,r=r,v=v}) end
function sendClientCommand(_,mod,cmd,msg) table.insert(messages,{cmd=cmd,msg=msg}) end
local square={}
function square:getWindowTo() return self.window end
function square:getDoorTo() return self.door end
function square:isDoorBlockedTo() return self.closed end
function square:isWallTo() return self.wall end
local cell={getGridSquare=function() return square end}
function getCell() return cell end
local env = RMEnvironment
local noiseOpt=PZAPI.ModOptions:getOptions("RadioMagic"):getOption("ZombieAttraction")
assert(noiseOpt:getValue()==true)
square.wall=true
assert(math.abs(env.trace(cell,0,0,0,2,0)-0.48^2)<0.0001)
square.wall=false
square.door=true
square.closed=true
assert(env.trace(cell,1,1,0,1,0)==0.62)
square.closed=false
assert(env.trace(cell,1,1,0,1,0)==1)
square.door=nil
square.window={isOpen=function() return true end}
assert(env.trace(cell,0,0,0,1,1)==1)
square.window={isOpen=function() return false end,isSmashed=function() return false end,isDestroyed=function() return false end}
assert(env.trace(cell,0,0,0,1,0)==0.78)
square.window=nil
dofile(base.."client/RMPlayer.lua")
package.loaded["Items/ProceduralDistributions"]=true
ProceduralDistributions={list={ElectronicStoreMusic={items={}}}}
dofile(base.."server/RMLoot.lua")
hooks.OnPreDistributionMerge()
assert(#ProceduralDistributions.list.ElectronicStoreMusic.items==2+2*#RadioMagicTracks)
local RM=RMPlayer
local bag = {}
function bag:getOutermostContainer() return self end
function bag:contains(i) return self[i] == true end
function bag:Remove(i) self[i]=nil i.container=nil end
function bag:AddItem(kind)
    local i={data={},container=self,kind=kind}
    function i:getContainer() return self.container end
    function i:getFullType() return self.kind end
    function i:getModData() return self.data end
    function i:getCondition() return 7 end
    function i:isFavorite() return true end
    function i:setCondition(v) assert(v==7) end
    function i:setFavorite(v) assert(v) end
    self[i]=true
    return i
end
function bag:getFirstTypeRecurse(kind)
    for i in pairs(self) do if type(i)=='table' and i.kind==kind then return i end end
end
local function emitter()
    local e={n=0, localStops=0, netStops=0}
    function e:playSound(name)
        self.n=self.n+1
        self[self.n]={name=name}
        return self.n
    end
    function e:playSoundImpl(name,loop,parent)
        return self:playSound(name)
    end
    function e:isPlaying(h) return self[h]~=nil end
    function e:stopSound(h) self.netStops=self.netStops+1 self[h]=nil end
    function e:stopSoundLocal(h) self.localStops=self.localStops+1 self[h]=nil end
    function e:setVolume(h,v) self[h].volume=v end
    function e:setPos(x,y,z) self.x,self.y,self.z=x,y,z end
    function e:set3D(h,v) self[h].spatial=v end
    return e
end
local function source()
    local s={audio=emitter(),x=0}
    function s:getX() return self.x end
    function s:getY() return 0 end
    function s:getZ() return 0 end
    function s:getEmitter() return self.audio end
    function s:getSquare() return true end
    function s:getVehicle() return self.car end
    return s
end
local player,car=source(),source()
local frameMs = 0
local saved, hour, day = {}, 9, 0
function player:getModData() return saved end
local function getGameTime() return {getRealworldSecondsSinceLastUpdate=function() return frameMs/1000 end,getTimeOfDay=function() return hour end, getWorldAgeHours=function() return day*24+hour end} end
_G.getGameTime = getGameTime
function getWorld() return {getFreeEmitter=function(self, x, y, z)
    if car and car.activeForMock and math.abs((x or 0) - car.x) < 3 then return car.audio end
    return player.audio
end} end
function player:getInventory() return bag end
function player:isDead() return false end
function player:isEquipped() return false end
local elevated=source()
function elevated:getZ() return 2 end
assert(math.abs(env.barriers({device={player=player,world=elevated}},0)-0.42^2)<0.00001)
local headphones={getHeadphoneType=function() return 0 end}
env.pulse({device={radio=headphones,player=player}},0,1,0)
assert(#noises==0)
local kind=RM.typeOf(RadioMagicTracks[1])
local disc=bag:AddItem(kind)
local deck=bag:AddItem('Base.RMDeck')
local d=RM.device(player,deck)
assert(RM.insert(d,disc) and not bag:contains(disc))
assert(not RM.insert(d,disc))
assert(RM.play(d))
assert(#noises==1 and noises[1].r==13)
-- Normal battery drain on Base.RMDeck over game-time hours.
assert(d.data.rmHasBattery == true and math.abs(d.data.rmBattery - 0.75) < 1e-6)
hour = hour + 10
hooks.OnPlayerUpdate(player)
assert(math.abs(d.data.rmBattery - 0.57) < 1e-6)
hour = 9
clock=clock+4000
noiseOpt:setValue(false)
hooks.OnPlayerUpdate(player)
assert(#noises==1)
noiseOpt:setValue(true)
assert(player.audio[1].volume==0.7 and player.audio[1].name:match('_Clean$'))
d.data.rmVolume=0
hooks.OnPlayerUpdate(player)
assert(player.audio[1].volume==0 and #noises==1)
bag:Remove(deck)
hooks.OnPlayerUpdate(player)
assert(not RM.session(d) and not RM.eject(d))
deck.container=bag
assert(RM.eject(d) and not RM.eject(d))
dofile("mods/RadioMagicAnalog/42/media/lua/shared/RMVehicleProfiles.lua")
package.loaded.RMVehicleProfiles = true
dofile("mods/RadioMagicAnalog/42/media/lua/client/RMAnalog.lua")
local option=PZAPI.ModOptions:getOptions("RadioMagicAnalog"):getOption("Preset")
assert(option:getValue()==4 and #option.values==6)
assert(PZAPI.ModOptions:getOptions("RadioMagic"):getOption("ZombieDestroyVehicles"):getValue()==false)
assert(PZAPI.ModOptions:getOptions("RadioMagic"):getOption("ZombieDestroyRadios"):getValue()==false)
local function glass()
    local w={delta=0}
    function w:isOpen() return self.delta==1 end
    function w:isOpenable() return true end
    function w:getOpenDelta() return self.delta end
    function w:isDestroyed() return self.broken end
    function w:getWindow() return self end
    function w:getDoor() return nil end
    function w:getId() return "WindowFrontLeft" end
    function w:getItemType() return nil end
    return w
end
local door=glass()
function door:getWindow() return nil end
function door:getDoor() return self end
function door:getId() return "DoorFrontLeft" end
car.parts={glass(),glass(),glass(),glass(),door}
function car:getPartCount() return #self.parts end
function car:getPartByIndex(i) return self.parts[i+1] end
assert(RM.seal(car)==1)
car.parts[1].broken=true
assert(RM.seal(car)==0.5)
car.parts[1].broken=false
car.parts[1].delta=0.25
assert(RM.seal(car)==0.75)
car.parts[1].delta=0
door.delta=1
assert(RM.seal(car)==0)
door.delta=0
local part=source()
part.car=car
part.item=bag:AddItem('Base.Radio')
part.radio={on=false,volume=0.8}
function part.radio:getChannel() return self.channel or 89400 end
function car:getPartById() return part end
function part.radio:getIsTurnedOn() return self.on end
function part.radio:getDeviceVolume() return self.volume end
function part.radio:getHeadphoneType() return -1 end
function car:getId() return 77 end
function car:getDriver() return player.car==car and player or nil end
function part.radio:hasMedia() return self.busy or false end
function part.radio:getEmitter() return self.fm end
function part.radio:cleanSoundsAndEmitter() self.fm=nil end
part.radio.fm={setVolumeAll=function(self,v) self.volume=v end}
function part:getInventoryItem() return self.item end
function part:getDeviceData() return self.radio end
player.car=car
-- Baseline math tests use a neutral unit profile (gain=1, seal=1, range=1).
car.model = "Base.NeutralTestCar"
RadioMagicOverrides["Base.NeutralTestCar"] = {
    preset="Radio", gain=1, seal=1, bleed=1, glass=0.763636, door=0.60, range=1, openTop=false, reverb="medium", ox=0, oy=0.5, oz=0.5
}
function car:getScript() return {getFullName=function() return car.model or "Base.NeutralTestCar" end} end
local v=RM.device(player,part.item,part)
assert(RM.insert(v,bag:getFirstTypeRecurse(kind)))
assert(not RM.play(v))
part.radio.on=true
-- Leave car when standing at x=0 -> must pick car.audio via free emitter in mock
local prevGetWorld = getWorld
car.activeForMock = true
function getWorld() return {getFreeEmitter=function() return car.audio end} end
assert(RM.play(v))
local e=car.audio
assert(#noises==2 and noises[2].r==14)
local low=RM.levels(14,0.2,false)
assert(low==0 and RM.levels(14,0.8,false)>0)
-- Default v0.2 layout: 2 layers (Near + shared Far), no Cabin layer.
assert(e[1].name:match('_Radio$') and e[2].name:match('_Far$') and not e[3])
assert(e[1].volume==0.8 and e[2].volume==0 and e.n==2)
player.car=nil
hooks.OnPlayerUpdate(player)
assert(e[2].volume>e[1].volume and math.abs(e[1].volume+e[2].volume-0.36)<1e-6)
local other=source()
function other:getPartById() return nil end
other.parts={glass(),glass()}
other.getPartCount=car.getPartCount
other.getPartByIndex=car.getPartByIndex
other.getScript=car.getScript
player.car=other
clock=clock+4000
hooks.OnPlayerUpdate(player)
assert(math.abs(e[1].volume+e[2].volume-0.162)<1e-6)
assert(#noises==3 and noises[3].r==14)
other.parts[1].delta=1
other.parts[2].delta=1
clock=clock+400
hooks.OnPlayerUpdate(player)
assert(math.abs(e[1].volume+e[2].volume-0.36)<1e-6)
assert(e.n==2)
player.car=car
door.delta=1
clock=clock+400
hooks.OnPlayerUpdate(player)
assert(e[1].volume==0.8)
assert(part.radio.fm.volume==0)
for step=1,100 do
    car.x=step*6
    hooks.OnPlayerUpdate(player)
    assert(not e[1].spatial and not e[2].spatial and e[2].volume==0 and e.n==2)
end
car.x=0
player.car=nil
assert(not RM.eject(v))
local previous=1
for x=0,50 do
    player.x=x
    hooks.OnPlayerUpdate(player)
    local a,b=e[1].volume,e[2].volume
    assert(e[1].spatial and e[2].spatial)
    assert(a>=0 and b>=0 and a+b<=previous+1e-8)
    previous=a+b
    if x>3 and x<22 then assert(a>0 and b>0) end
    if x>=23 then assert(a==0) end
    if x>=45 then assert(b==0) end
end
player.car=car
part.radio.volume=0.5
hooks.OnPlayerUpdate(player)
assert(e[1].volume==0.5 and e[2].volume==0 and e.n==2)
part.radio.on=false
hooks.OnPlayerUpdate(player)
assert(not e[1] and not e[2] and e.localStops>0 and e.netStops==0)
assert(not part.radio.fm)
local exactStats = RM.debugStats()
assert(exactStats.audioRamBytes > 0 and exactStats.cachedSounds > 0 and exactStats.estimatedSounds == 0)
-- Legacy v0.1 10-layer fallback (per-preset *Far + opt-in *Cabin)
local legacyKnown = {}
legacyKnown["RM_"..RadioMagicTracks[1].."_Radio"] = true
legacyKnown["RM_"..RadioMagicTracks[1].."_RadioFar"] = true
legacyKnown["RM_"..RadioMagicTracks[1].."_RadioCabin"] = true
GameSounds = { isKnownSound = function(name) return legacyKnown[name] == true end }
RadioMagicFM.cabinLayer = true
door.delta = 0
for i=1,4 do car.parts[i].delta=0 end
part.radio.volume = 0.8
part.radio.on = true
local beforeLegacy = e.n
assert(RM.play(v))
local leg = RM.session(v)
assert(e[leg.near].name:match("_Radio$") and e[leg.far].name:match("_RadioFar$") and e[leg.cabin].name:match("_RadioCabin$"))
assert(not e[leg.cabin].spatial)
clock = clock + 100
hooks.OnPlayerUpdate(player)
clock = clock + 400
hooks.OnPlayerUpdate(player)
assert(e[leg.cabin].volume == 0.8 and e[leg.near].volume == 0)
for i=1,4 do car.parts[i].delta=1 end
for i=1,4 do
    clock=clock+100
    hooks.OnPlayerUpdate(player)
    assert(math.abs(e[leg.cabin].volume-0.8*(1-i/4))<1e-6)
    assert(math.abs(e[leg.cabin].volume+e[leg.near].volume-0.8)<1e-6 and e.n==beforeLegacy+3)
end
for i=1,4 do car.parts[i].delta=0 end
clock=clock+400
hooks.OnPlayerUpdate(player)
assert(e[leg.cabin].volume==0.8)
-- LowCPU must NOT switch to Cabin even inside a closed car (no double FMOD RAM)
SandboxVars.RadioMagic.LowCPU = true
RM.stop(v)
assert(RM.play(v))
local liteCar = RM.session(v)
assert(e[liteCar.near].name == "RM_"..RadioMagicTracks[1].."_Radio" and not liteCar.far and not liteCar.cabin)
SandboxVars.RadioMagic.LowCPU = false
RadioMagicFM.cabinLayer = false
GameSounds = nil
part.radio.on = false
hooks.OnPlayerUpdate(player)
assert(RM.eject(v) and not RM.eject(v))
assert(#noises==5)
print("OK two cabins, 5-layer shared Far, legacy 10-layer fallback, LowCPU no-Cabin")
print("OK loot, CD slot, power, volume, 3D mix, return, eject")
RadioMagicOverrides["Base.NeutralTestCar"] = nil
car.model = nil

-- Run actual controls against lightweight PZ widgets.
for _,name in ipairs({"RMPlayer","RadioCom/ISRadioWindow","RadioCom/RadioWindowModules/RWMPanel","ISUI/ISComboBox","ISUI/ISButton"}) do
    package.loaded[name]=true
end
local Widget={}
function Widget:derive() return setmetatable({},{__index=self}) end
function Widget:new(x,y,w,h,label,target,click)
    return setmetatable({width=w,height=h,label=label,target=target,click=click},{__index=self})
end
function Widget:initialise() end
function Widget:instantiate() self:createChildren() end
function Widget:createChildren() end
function Widget:update() end
function Widget:render() end
function Widget:drawRect() end
function Widget:drawTextCentre() end
function Widget:readFromObject() end
function Widget:setResizable() end
function Widget:bringToTop() end
function Widget:addChild(w) w.parent=self w:instantiate() end
function Widget:setHeight(h) self.height=h end
function Widget:getHeight() return self.height end
function Widget:setTitle(t) self.label=t end
function Widget:titleBarHeight() return 20 end
function Widget:setEnable(v) self.enabled=v end
Widget.setEnabled=Widget.setEnable
function Widget:clear() self.options={} end
function Widget:isEmpty() return #self.options==0 end
function Widget:addOptionWithData(text,data) table.insert(self.options,{text=text,data=data}) self.selected=1 end
function Widget:addOption(t) self:addOptionWithData(t,nil) end
function Widget:getOptionData(i) return self.options[i].data end
function Widget:isVisible() return self.visible end
function Widget:setVisible(v) self.visible=v end
local opened
function Widget:addToUIManager() opened=self end
function Widget:addModule(p) self.module=p self:addChild(p) end
function Widget:press() assert(self.enabled~=false) self.click(self.target,self) end

function getItemNameFromFullType(k) return k end
function getTextManager() return {getFontHeight=function() return 16 end} end
function getSpecificPlayer() return player end
function player:getPlayerNum() return 0 end
function car:getPartById() return part end
ISInventoryPane={getActualItems=function(items) return items end}
UIFont={Small=1}
ISRadioWindow=Widget:derive()
ISCollapsableWindow=Widget:derive()
RWMPanel=Widget:derive()
ISComboBox=Widget:derive()
ISButton=Widget:derive()
package.loaded["RadioCom/RadioWindowModules/RWMGeneral"]=true
RWMGeneral={readFromObject=function() return true end,setInfoLines=function(self) self.infoLines={{prefix="IGUI_RadioChannel:   ",line="IGUI_RadioUknownChannel"}} end}
dofile(base.."client/RMWindow.lua")
local context={}
function context:addOption(label,obj,fn,arg)
    self[label]=function() fn(obj,arg) end
end
hooks.OnFillInventoryObjectContextMenu(0,context,{deck})
context["UI_RadioMagic_Open"]()
local controls=opened.controls
controls.slot:press()
controls.more:press()
controls.play:press()
controls:render()
assert(RM.session(d) and d.data.rmVolume==1)
controls.slot:press()
assert(not RM.session(d))
local window=ISRadioWindow:new(0,0,350,400)
window:instantiate()
local panel=window.module
assert(not panel:readFromObject(player,part,part.radio,"InventoryItem"))
assert(panel:readFromObject(player,part,part.radio,"VehiclePart"))
panel.slot:press()
assert(not panel.play.enabled)
part.radio.on=true
panel:update()
panel.play:press()
assert(panel.play.label=="UI_RadioMagic_Return")
panel.play:press()
assert(not RM.session(v) and panel.play.label=="UI_RadioMagic_PlayCD")
panel.play:press()
assert(not panel.preset)
option:setValue(2)
assert(RM.mode(v).suffix=="Radio")
panel.play:press()
panel.play:press()
assert(RM.mode(v).suffix=="Tape" and RM.session(v))
panel:render()
panel.slot:press()
assert(not RM.session(v) and bag:getFirstTypeRecurse(kind))
print("OK portable window and vehicle radio controls")
option:setValue(4)
car.model="Base.ModernCar"
assert(RM.mode(v).suffix=="Stereo")
car.model="Base.SportsCar"
assert(RM.mode(v).suffix=="Bass")
car.model="Base.04vwTouran"
assert(RM.mode(v).suffix=="Bass")
car.model="Base.92nissanGTR"
assert(RM.mode(v).suffix=="Bass")
car.model="Base.91lexusLS400"
assert(RM.mode(v).suffix=="Bass")
car.model="Base.63beetle"
assert(RM.mode(v).suffix=="Radio")
car.model="Base.85clubMan"
assert(RM.mode(v).suffix=="Radio" and RM.profile(car).openTop==true)
car.model="Base.85unknownSedan"
assert(RM.mode(v).suffix=="Radio")
DAMN={vehicleIsManaged=function(_,key) return key==car.model end}
assert(RM.mode(v).suffix=="Tape")
car.model="Base.92example"
assert(RM.mode(v).suffix=="Stereo")
car.model="Base.04futureCoupe"
assert(RM.mode(v).suffix=="Bass")
RadioMagicOverrides[car.model]="Clean"
assert(RM.mode(v).suffix=="Clean")
RadioMagicOverrides["Base.ModernCar"]={ preset="Bass", gain=1.12, range=1.20 }
car.model="Base.ModernCar"
assert(RM.mode(v).suffix=="Bass" and RM.profile(car).gain==1.12)
RadioMagicOverrides["Base.ModernCar"]=nil
DAMN=nil
car.model="Base.ModernCarCustom"
assert(RM.mode(v).suffix=="Radio")
car.model="Base.ModernCar"
-- Verify all 152 base + 343 KI5 entries resolve cleanly.
local baseCount, ki5Count = 0, 0
for k, p in pairs(RMVehicleProfiles.BASE) do
    assert(p.preset=="Radio" or p.preset=="Tape" or p.preset=="Stereo" or p.preset=="Bass", k)
    assert(p.gain >= 0.7 and p.gain <= 1.3 and p.range >= 0.7 and p.range <= 1.35, k)
    baseCount = baseCount + 1
end
for k, p in pairs(RMVehicleProfiles.KI5) do
    assert(p.preset=="Radio" or p.preset=="Tape" or p.preset=="Stereo" or p.preset=="Bass", k)
    assert(p.gain >= 0.7 and p.gain <= 1.3 and p.range >= 0.7 and p.range <= 1.35, k)
    ki5Count = ki5Count + 1
end
assert(baseCount==152 and ki5Count>=340)
local function tick(ms)
    frameMs=ms
    clock=clock+ms
    hooks.OnPlayerUpdate(player)
end
local general=setmetatable({deviceType="VehiclePart",deviceData=part.radio},{__index=RWMGeneral})
assert((RadioMagicFM.channel-88000)%200==0)
part.radio.channel=99600
tick(150)
general:setInfoLines()
assert(not RM.session(v) and general.infoLines[1].line=="IGUI_RadioUknownChannel")
part.radio.channel=99400
local originalTracks=RadioMagicTracks
RadioMagicTracks={}
local silentStarts=e.n
tick(200)
general:setInfoLines()
assert(general.infoLines[1].line=="UI_RadioMagic_NoMusic")
assert(not RM.session(v) and e.n==silentStarts)
v.data.rmCD=originalTracks[1]
panel:scan()
assert(not panel.play.enabled and not panel.slot.enabled)
assert(not RM.eject(v) and not RM.play(v) and v.data.rmCD==originalTracks[1])
RadioMagicTracks=originalTracks
assert(RM.hasTrack(v.data.rmCD))
v.data.rmCD=nil
panel:scan()
print("OK empty catalog, missing CD preserved, pack restored")
general:setInfoLines()
assert(general.infoLines[1].line=="Radio Magic")
tick(150)
local function expectSound(name)
    local baseName = name
    if name:match("^FM_") then name=name.."_Stereo" end
    local s=RM.session(v)
    assert(s and s.station and e[s.near].name==name,name)
    local expectedFar = baseName:match("^FM_") and (baseName.."_Far") or ("RM_"..s.track.."_Far")
    assert(s.far and not s.cabin and e[s.far].name==expectedFar)
    assert(not v.data.rmCD and not RM.playingCD(v))
    e:stopSound(s.near)
    tick(110)
    tick(500)
    assert(not RM.session(v))
    tick(400)
end
local voice = arg[2]=="ES" and "" or "EN"
expectSound("FM_Morning1"..voice)
door.delta=0
local outgoing=RM.session(v)
local firstTrack=outgoing.track
assert(RM.hasTrack(firstTrack) and e[outgoing.near].name=="RM_"..firstTrack.."_Stereo")
-- Step into staggered preload window (remaining ~5800 ms, then ~5200 ms) -> warms 1 layer per tick
local preStarts = e.n
local preStops = e.localStops
tick(RadioMagicDurations[firstTrack]-5800)
assert(RM.session(v)==outgoing)
assert(e.n == preStarts + 1 and e.localStops == preStops + 1, "expected 1 staggered preload layer")
tick(600)
assert(RM.session(v)==outgoing)
-- 2nd layer (shared Far) warmed if not already cached
assert(e.n <= preStarts + 2)
tick(1100)
assert(RM.session(v)==outgoing)
tick(100)
local incoming=RM.session(v)
local secondTrack=incoming.track
assert(RM.hasTrack(secondTrack) and secondTrack~=firstTrack)
assert(incoming.outgoing==outgoing and incoming.fadeMs==4000)
assert(incoming.lastNear==0 and not incoming.cabin)
tick(2000)
local function gain(s) return s.lastNear+s.lastFar+(s.lastCabin or 0) end
assert(math.abs(gain(incoming)-gain(outgoing))<0.001)
local effVol = part.radio.volume * RM.profile(car).gain
assert(math.abs(gain(incoming)^2+gain(outgoing)^2-effVol^2)<0.001)
tick(2000)
assert(not incoming.outgoing and not e[outgoing.near] and not e[outgoing.far])
tick(16000)
assert(RM.session(v)==incoming and not incoming.outgoing)
print("OK FM staggered preload, equal-power crossfade, layer cleanup, speech priority")
door.delta=1
expectSound("RM_"..secondTrack.."_Stereo")
expectSound("FM_Break1"..voice)
assert(RM.insert(v,bag:getFirstTypeRecurse(kind)) and RM.play(v))
tick(200)
assert(RM.playingCD(v))
assert(RM.eject(v))
tick(200)
assert(RM.session(v).station)
assert(not RM.session(v).station.clip)
local function advanceTo(h, expected)
    hour=h
    local s=RM.session(v)
    tick(120)
    assert(RM.session(v)==s)
    e:stopSound(s.near)
    tick(110)
    tick(900)
    expectSound("FM_"..expected..voice)
end
advanceTo(12,"Noon1")
advanceTo(15,"Afternoon1")
advanceTo(20,"Night1")
day, hour=1, 0
part.radio.channel=99600
tick(200)
part.radio.channel=99400
tick(200)
assert(not RM.session(v).station.clip)
advanceTo(6,"Morning2")
-- Leaving, re-entering and continuing through a track boundary while outside.
local previousX = player.x
player.x=car.x+4
local playing=RM.session(v)
assert(playing.far and not playing.cabin)
door.delta=0
tick(500)
tick(500)
assert(playing.lastNear>0)
door.delta=1
tick(500)
tick(500)
assert(playing.lastNear>0)
local starts=e.n
player.car=nil
tick(200)
assert(RM.session(v)==playing and playing.spatial and playing.lastNear>0)
player.car=car
tick(200)
assert(RM.session(v)==playing and not playing.spatial and e.n==starts)
player.car=nil
e:stopSound(playing.near)
tick(150)
tick(900)
assert(RM.session(v).spatial and RM.session(v).station)
part.radio.channel=89400
tick(200)
assert(not RM.session(v))

getWorld = prevGetWorld
local desk=source()
desk.x=player.x
desk.data={}
function desk:getModData() return self.data end
function desk:getObjectIndex() return 0 end
local tuner=setmetatable({channel=99400,on=true},{__index=part.radio})
function tuner:getIsTelevision() return false end
function desk:getDeviceData() return tuner end
local panelFM=setmetatable({deviceType="IsoObject",deviceData=tuner},{__index=RWMGeneral})
assert(panelFM:readFromObject(player,desk,tuner,"IsoObject"))
panelFM:setInfoLines()
assert(panelFM.infoLines[1].line=="Radio Magic")
tick(200)
local placed={item=desk}
assert(RM.session(placed).spatial and RM.session(placed).far and not RM.session(placed).cabin)
local first=RM.session(placed)
player.audio:stopSound(first.near)
tick(150)
tick(900)
assert(RM.session(placed).station and not RM.session(placed).station.clip)
tuner.on=false
tick(200)
assert(not RM.session(placed))
local portable=bag:AddItem("Base.Radio")
tuner.on=true
panelFM:readFromObject(player,portable,tuner,"InventoryItem")
tick(200)
assert(RM.session({item=portable}).station)
bag:Remove(portable)
tick(200)
assert(not RM.session({item=portable}))
player.x=previousX
player.car=car
print("OK FM exit, same handle on return, next track outside, desk and portable")
part.radio.channel=89400
tick(200)
assert(not RM.session(v))
car.model=nil
option:setValue(2)
print("OK vehicle profiles, DAMN, overrides, FM intro, gap, order, ID, CD priority, retune")

-- Multiplayer configuration overrides the local selection, without issuing
-- world sound packets or deleting items from a remote inventory.
online=true
SandboxVars={RadioMagic={Preset=3}}
local mp=RM.device(player,part.item,part)
local held=bag:getFirstTypeRecurse(kind)
assert(RM.insert(mp,held) and bag:contains(held))
assert(not RM.insert(RM.device(player,deck),held))
function e:playSoundImpl(name,loop,parent)
    assert(not loop and not parent)
    return self:playSound(name)
end
assert(RM.play(mp) and RM.mode(mp).suffix=="Clean" and not RM.session(mp).cabin)
assert(messages[#messages].cmd=="start")
assert(RM.eject(mp) and bag:contains(held))
assert(messages[#messages].cmd=="stop")
SandboxVars.RadioMagic.Preset=99
assert(RM.mode(mp).suffix=="Radio")
SandboxVars.RadioMagic.LowCPU=nil
assert(RM.insert(mp,held) and RM.play(mp))
assert(not RM.session(mp).far and not RM.session(mp).cabin)
SandboxVars.RadioMagic.LowCPU=false
bag:Remove(held)
hooks.OnPlayerUpdate(player)
assert(not RM.session(mp) and not mp.data.rmCD)
bag:AddItem(kind)
SandboxVars.RadioMagic.ZombieAttraction=false
assert(not env.noiseEnabled())
SandboxVars.RadioMagic.ZombieAttraction=true
assert(env.noiseEnabled())
function getVehicleById(id) if id==77 then return car end end
part.radio.channel=99400
local listenersBefore=#messages
tick(200)
local live=RM.session(mp)
assert(live and live.station and live.broadcast and live.far and not live.cabin)
assert(#messages==listenersBefore+1 and messages[#messages].msg.fm)
tick(200)
assert(RM.session(mp)==live)
part.radio.channel=89400
tick(200)
assert(not RM.session(mp) and messages[#messages].cmd=="stop")
local fmRemote={vehicle=77,owner=5,token=104,track=RadioMagicTracks[1],fm=true,clip="FM_Noon1"}
player.car=other
hooks.OnServerCommand("RadioMagic","start",fmRemote)
local received=RM.session(mp)
assert(received and received.remote and received.station and received.spatial)
assert(e[received.near].name=="FM_Noon1"..voice.."_Radio")
hooks.OnServerCommand("RadioMagic","stop",fmRemote)
local listenerX=player.x
player.x=car.x+2
SandboxVars.RadioMagic.LowCPU=true
hooks.OnServerCommand("RadioMagic","start",fmRemote)
local lite=RM.session(mp)
assert(lite and lite.remote and not lite.far and not lite.cabin and not lite.duration)
hooks.OnServerCommand("RadioMagic","stop",fmRemote)
SandboxVars.RadioMagic.LowCPU=false
print("OK low CPU CD and remote FM")
local a={vehicle=77,owner=5,token=601,track=RadioMagicTracks[1],fm=true}
local b={vehicle=77,owner=5,token=602,track=RadioMagicTracks[2],fm=true,previous=601,fadeMs=4000}
hooks.OnServerCommand("RadioMagic","start",a)
local oldFM=RM.session(mp)
hooks.OnServerCommand("RadioMagic","start",b)
hooks.OnServerCommand("RadioMagic","stop",a)
local newFM=RM.session(mp)
assert(newFM.outgoing==oldFM)
tick(2000)
assert(newFM.lastNear>0 and oldFM.lastNear>0)
hooks.OnServerCommand("RadioMagic","stop",b)
assert(not RM.session(mp) and not e[oldFM.near] and not e[newFM.near])
part.radio.channel=99400
hooks.OnServerCommand("RadioMagic","start",a)
local originalSession=RM.session(mp)
local startsBefore=e.n
hooks.OnServerCommand("RadioMagic","takeover",a)
assert(RM.session(mp)==originalSession and not originalSession.remote and originalSession.broadcast)
tick(120)
assert(e.n==startsBefore)
hooks.OnServerCommand("RadioMagic","idle",a)
assert(not RM.session(mp))
part.radio.channel=89400
tick(120)
player.x=listenerX
assert(not RM.session(mp))
player.car=car
SandboxVars.RadioMagic.LowCPU=true
part.radio.channel=99400
tick(1200)
for j=1,3 do
    local one=RM.session(mp)
    assert(one and one.station and not one.far and not one.cabin and not one.outgoing and not one.duration)
    e:stopSound(one.near)
    tick(150)
    tick(1100)
end
part.radio.channel=89400
tick(150)
SandboxVars.RadioMagic.LowCPU=false
print("OK low CPU automatic FM progression")
-- Transfer the same broadcast to a second simulated client. Lose all
-- local programme data first so the receiver must reconstruct the bag.
local function handoff()
    local msg=messages[#messages].msg
    local expected=mp.data.rmProgramme
    assert(msg.seed and msg.left==#expected.queue and msg.played==expected.count)
    assert(msg.queue==nil)
    msg.owner=5
    RM.stop(mp)
    mp.data.rmProgramme=nil
    hooks.OnServerCommand("RadioMagic","start",msg)
    hooks.OnServerCommand("RadioMagic","takeover",msg)
    local resumed=mp.data.rmProgramme
    assert(resumed and resumed.seed==expected.seed and resumed.count==expected.count)
    assert(#resumed.queue==#expected.queue)
    for i,id in ipairs(expected.queue) do assert(resumed.queue[i]==id) end
end
local savedEvery=RadioMagicFM.every
RadioMagicFM.every=0
function ZombRand(n) return math.random(n)-1 end
mp.data.rmProgramme=nil
local seenCycle,prevTrack={},nil
part.radio.channel=99400
tick(1200)
if RM.session(mp) and RM.session(mp).station.clip then
    handoff()
    e:stopSound(RM.session(mp).near)
    tick(150)
    tick(1100)
end
for cycle=1,2 do
    seenCycle={}
    for step=1,#RadioMagicTracks do
        local cur=RM.session(mp)
        assert(cur and cur.station and not cur.station.clip)
        assert(cur.track~=prevTrack, "FM repeated track back-to-back")
        assert(not seenCycle[cur.track], "FM repeated track in same shuffle cycle")
        seenCycle[cur.track]=true
        prevTrack=cur.track
        handoff()
        cur=RM.session(mp)
        e:stopSound(cur.near)
        tick(150)
        tick(1100)
    end
end
part.radio.channel=89400
tick(150)
ZombRand=nil
RadioMagicFM.every=savedEvery
print("OK FM shuffle bag covers full catalog without immediate repeats")
local remote={owner=5,token=100,vehicle=77,track=RadioMagicTracks[1]}
local count=#noises
player.car=other
hooks.OnServerCommand("RadioMagic","start",remote)
assert(RM.session(v).remote and not RM.session(v).broadcast)
assert(not RM.access(v))
panel:update()
assert(not panel.play.enabled and not panel.slot.enabled)
local n=e.n
hooks.OnServerCommand("RadioMagic","start",remote)
assert(e.n==n and #noises==count)
hooks.OnServerCommand("RadioMagic","stop",remote)
assert(not RM.session(v))
-- Remote session cap: keep nearest cars, ignore farther, evict farthest when closer arrives
local savedCap = RadioMagicFM.maxRemoteSessions
RadioMagicFM.maxRemoteSessions = 2
local fleet = {}
local origGetVeh = getVehicleById
local function makeRemoteCar(id, xPos)
    local rc = source()
    rc.x = xPos
    local rpart = source()
    rpart.car = rc
    rpart.item = bag:AddItem("Base.Radio")
    rpart.radio = setmetatable({on=true, volume=0.8, channel=99400}, {__index=part.radio})
    function rpart:getInventoryItem() return self.item end
    function rpart:getDeviceData() return self.radio end
    function rc:getId() return id end
    function rc:getPartById() return rpart end
    function rc:getScript() return {getFullName=function() return "Base.CarNormal" end} end
    rc.parts = {}
    function rc:getPartCount() return 0 end
    function rc.audio:playSoundImpl(name, loop, parent) return self:playSound(name) end
    fleet[id] = {car=rc, part=rpart, dev=RM.device(player, rpart.item, rpart)}
    return fleet[id]
end
function getVehicleById(id) return (fleet[id] and fleet[id].car) or origGetVeh(id) end
player.x = 0
local c1 = makeRemoteCar(501, 10)
local c2 = makeRemoteCar(502, 20)
local c3 = makeRemoteCar(503, 25) -- farther than c1 & c2 -> rejected
local c4 = makeRemoteCar(504, 5)  -- closer than c2 -> evicts c2
hooks.OnServerCommand("RadioMagic","start",{owner=9,token=1,vehicle=501,track=RadioMagicTracks[1],fm=true})
hooks.OnServerCommand("RadioMagic","start",{owner=9,token=2,vehicle=502,track=RadioMagicTracks[1],fm=true})
assert(RM.session(c1.dev) and RM.session(c2.dev))
hooks.OnServerCommand("RadioMagic","start",{owner=9,token=3,vehicle=503,track=RadioMagicTracks[1],fm=true})
assert(not RM.session(c3.dev))
hooks.OnServerCommand("RadioMagic","start",{owner=9,token=4,vehicle=504,track=RadioMagicTracks[1],fm=true})
assert(RM.session(c1.dev) and not RM.session(c2.dev) and RM.session(c4.dev))
RM.stop(c1.dev)
RM.stop(c4.dev)
getVehicleById = origGetVeh
RadioMagicFM.maxRemoteSessions = savedCap

-- Debug-only mod CPU/RAM telemetry: off draws nothing; on reports mod-only metrics
local drawn = {}
local origTextMgr = getTextManager
function getTextManager()
    local baseMgr = origTextMgr()
    baseMgr.DrawStringCentre = function(_, _, _, _, txt) table.insert(drawn, txt) end
    return baseMgr
end
function getPlayerScreenLeft() return 0 end
function getPlayerScreenWidth() return 1920 end
function getPlayerScreenTop() return 0 end
function getPlayerScreenHeight() return 1080 end
local dbgFlag = false
function getDebug() return dbgFlag end
hooks.OnPostUIDraw()
assert(#drawn == 0)
dbgFlag = true
local st = RM.debugStats()
assert(st.audioRamBytes > exactStats.audioRamBytes and st.cachedSounds > exactStats.cachedSounds and st.estimatedSounds == 2)
hooks.OnPostUIDraw()
assert(#drawn >= 1 and drawn[#drawn]:match("^RM DBG %| Lua%+Load:") and drawn[#drawn]:match("AudioRAM~:"))
dbgFlag = false
getTextManager = origTextMgr

player.car=car
online=false
assert(RM.mode(v).suffix=="Tape")
print("OK remote cap, debug telemetry, PZAPI combo, server precedence, MP disc ownership")

-- Optional: exercise the real Build 42.23 drag-and-drop implementation.
if arg[1] then
    local path=arg[1].."/media/lua/client/RadioCom/"
    package.loaded["RadioCom/RadioWindowModules/RWMPanel"]=true
    package.loaded["RadioCom/RadioWindowModules/RWMMedia"]=true
    package.loaded["ISUI/ISPanel"]=true
    ISPanel=Widget:derive()
    ISPanelJoypad=ISPanel
    function RWMPanel:readFromObject(p,obj,data,kind)
        self.player,self.device,self.deviceData,self.deviceType=p,obj,data,kind
        return true
    end
    function ISPanel:getIsVisible() return true end
    function instanceof(i,k) return i.kind and k=="InventoryItem" end
    function player:getJoypadBind() return -1 end
    JoypadState={players={}}
    dofile(path.."RadioWindowModules/RWMMedia.lua")
    dofile(path.."ISUIRadio/ISItemDropBox.lua")
    dofile(base.."client/RMReader.lua")
    local reader=bag:AddItem("Base.Radio")
    local radio=part.radio
    radio.mediaType=0
    function radio:getMediaType() return self.mediaType end
    local slot=setmetatable({mouseEnabled=true, onVerifyItem=RWMMedia.verifyItem,
        onItemDropped=RWMMedia.addMedia, onItemRemove=RWMMedia.removeMedia,
        setBackDropTex=function() end,setToolTip=function() end},{__index=ISItemDropBox})
    local media=setmetatable({itemDropBox=slot,cdTex=true,lcdBlue={},lcdGreen={},
        lcd={toggleOn=function() end,setText=function() end,setDoScroll=function() end},
        toggleOnOffButton=Widget:new(),textPlay="Play",textStop="Stop"},{__index=RWMMedia})
    slot.functionTarget=media
    function getText(k) if k=="UI_RadioMagic_Language" then return arg[2] or "EN" end return k end
    assert(media:readFromObject(player,reader,radio,"InventoryItem"))
    local cd=bag:getFirstTypeRecurse(kind)
    ISMouseDrag={dragging={cd}}
    radio.busy=true
    slot:onMouseUp()
    assert(bag:contains(cd))
    radio.busy=false
    slot:onMouseUp()
    media:update()
    assert(slot.boxOccupied and not bag:contains(cd))
    media:togglePlayMedia()
    media:update()
    assert(media.toggleOnOffButton.label=="Stop")
    slot:onRightMouseUp()
    assert(not reader.data.rmCD and bag:getFirstTypeRecurse(kind))
    radio.mediaType=1
    assert(media:readFromObject(player,reader,radio,"InventoryItem"))
    assert(not media:verifyItem(bag:getFirstTypeRecurse(kind)))
    local vanilla={getFullType=function() return "Base.VHS_Retail" end,
        isRecordedMedia=function() return true end,getMediaType=function() return 1 end}
    assert(media:verifyItem(vanilla))
    print("OK vanilla drop box, occupied slot, Play, right-click eject and VHS")
end

-- Server relay: one powered car, one listener in range and one too far.
function isServer() return true end
local delivered={}
local function observer(id,x)
    return {x=x, getOnlineID=function() return id end, getX=function(self) return self.x end,
        getY=function() return 0 end, getZ=function() return 0 end,
        getVehicle=function() return nil end, isDead=function() return false end}
end
local nearby=observer(11,12)
local distant=observer(12,100)
local players={player,nearby,distant}
function player:getOnlineID() return 10 end
function players:size() return #self end
function players:get(i) return self[i+1] end
function getOnlinePlayers() return players end
function getPlayerByOnlineID(id) return players[id-9] end
function sendServerCommand(to,mod,cmd,args)
    assert(mod=="RadioMagic")
    table.insert(delivered,{to=to,cmd=cmd,msg=args})
end
dofile(base.."server/RMConvoy.lua")
local function command(cmd,args,who)
    hooks.OnClientCommand("RadioMagic",cmd,who or player,args)
end
car.x=7
part.radio.on=true
part.radio.volume=1
part.radio.mediaType=0
player.car=car
local packet={vehicle=77,track=RadioMagicTracks[1],token=200}
local before=#noises
command("start",{vehicle=77,track="unknown",token=199})
assert(delivered[1].cmd=="reject" and #noises==before)
command("start",packet)
assert(#delivered==2 and delivered[2].to==nearby and delivered[2].cmd=="start")
assert(#noises==before+1 and noises[#noises].x==7 and noises[#noises].r==60)
command("start",packet)
command("stop",packet,nearby)
hooks.OnTick()
assert(#delivered==2 and #noises==before+1)
clock=clock+4100
car.x=15
door.delta=0
command("alive",packet)
hooks.OnTick()
assert(delivered[3].cmd=="alive" and noises[#noises].x==15 and noises[#noises].r==18)
assert(#noises==before+2)
clock=clock+4100
SandboxVars.RadioMagic.ZombieAttraction=false
command("alive",packet)
hooks.OnTick()
assert(#noises==before+2)
clock=clock+13000
hooks.OnTick()
assert(delivered[#delivered].cmd=="stop")
packet.token=201
command("start",packet)
assert(delivered[#delivered].cmd=="start" and #noises==before+2)
players[1]=nil
clock=clock+1200
hooks.OnTick()
assert(delivered[#delivered].cmd=="stop" and #noises==before+2)
print("OK convoy validation, distance, duplicate start, moving car, sandbox toggle, timeout and disconnect")
players[1]=player
local fm={vehicle=77,track=RadioMagicTracks[1],token=250,fm=true,clip="FM_Morning1"}
command("start",fm)
assert(delivered[#delivered].cmd=="reject")
part.radio.channel=99400
fm.clip="invalid"
command("start",fm)
assert(delivered[#delivered].cmd=="reject")
fm.clip="FM_Morning1"
command("start",fm)
assert(delivered[#delivered].cmd=="start" and delivered[#delivered].msg.fm)
part.radio.channel=89400
clock=clock+1100
hooks.OnTick()
assert(delivered[#delivered].cmd=="stop")
print("OK FM convoy, tuning and clip allowlist")
part.radio.channel=99400
local firstSong={vehicle=77,track=RadioMagicTracks[1],token=301,fm=true}
command("start",firstSong)
local nextSong={vehicle=77,track=RadioMagicTracks[2],token=302,fm=true,previous=300,fadeMs=4000}
command("start",nextSong)
assert(delivered[#delivered].cmd=="reject")
nextSong.previous=301
command("start",nextSong)
assert(delivered[#delivered-1].cmd=="start" and delivered[#delivered-1].msg.previous==301)
assert(delivered[#delivered].cmd=="stop" and delivered[#delivered].msg.token==301)
print("OK FM convoy crossfade and stale token rejection")

-- Two cars, distance based on actual radio volume, and a brief departure.
command("stop",nextSong)
local parked=source()
parked.x=100
local secondRadio=setmetatable({volume=0.2,channel=99400,on=true},{__index=part.radio})
local secondPart={getInventoryItem=function() return parked end,getDeviceData=function() return secondRadio end}
function parked:getId() return 78 end
function parked:getPartById() return secondPart end
function distant:getVehicle() return parked end
function getVehicleById(id)
    if id==77 then return car end
    if id==78 then return parked end
end
nearby.x=115
local second={vehicle=78,track=RadioMagicTracks[1],token=350,fm=true}
local baseCount=#delivered
command("start",second,distant)
assert(#delivered==baseCount)
nearby.x=car.x+3
firstSong.seed,firstSong.left,firstSong.played,firstSong.avoid=12345,2,3,1
command("start",firstSong)
assert(delivered[#delivered].msg.seed==nil)
assert(delivered[#delivered].to==nearby)
player.car=nil
player.x=100
local function checkAfter(ms)
    clock=clock+ms
    hooks.OnTick()
end
checkAfter(1100)
checkAfter(2100)
assert(#delivered==baseCount+1)
checkAfter(1100)
assert(delivered[#delivered-1].cmd=="idle" and delivered[#delivered-1].to==player)
assert(delivered[#delivered].cmd=="takeover" and delivered[#delivered].to==nearby)
local cursor=delivered[#delivered].msg
assert(cursor.seed==12345 and cursor.left==2 and cursor.played==3 and cursor.avoid==1)
command("stop",firstSong,nearby)
command("start",firstSong,nearby)
nearby.x=100
checkAfter(1100)
checkAfter(3100)
assert(delivered[#delivered].cmd=="idle" and delivered[#delivered].to==nearby)
command("alive",second,distant)
assert(delivered[#delivered].cmd=="idle")
command("stop",second,distant)
dbgFlag = true
clock = clock + 1100
hooks.OnTick()
local srvStats = RadioMagicServerStats()
assert(srvStats and srvStats.sessions == 0 and srvStats.listeners == 0 and srvStats.peakMs >= 0)
dbgFlag = false
print("OK two cars, audible radius, grace, handover, idle release and server debug stats")

-- New test suite: directional 3D emitter target, house vs car acoustics,
-- opt-in zombie damage (vehicles & world radios), and portable deck battery swap.
local areaMap = {
    SeatFrontLeft = { getX=function() return 10 - 0.8 end, getY=function() return 0 end },
    SeatFrontRight = { getX=function() return 10 + 0.8 end, getY=function() return 0 end },
}
local dirCar = source()
dirCar.x = 10
function dirCar:getAreaCenter(name) return areaMap[name] end
local tx, ty = RMAcoustics.emitterTarget(dirCar, { oy=0.5 }, { openAreas={"SeatFrontLeft"} })
assert(math.abs(tx - 9.2) < 1e-6 and ty == 0)
local tx2 = RMAcoustics.emitterTarget(dirCar, { oy=0.5 }, { openAreas={"SeatFrontRight"} })
assert(math.abs(tx2 - 10.8) < 1e-6)
local tx3 = RMAcoustics.emitterTarget(dirCar, { oy=0.5 }, { openAreas={} })
assert(tx3 == 10)

-- House vs outside detailed trace: wall < closed door < closed window < closed door + open window < open window < open door
square.wall, square.door, square.closed, square.window = true, nil, nil, nil
local dWall = env.traceDetailed(cell, 0, 0, 0, 1, 0)
square.wall, square.door, square.closed = false, true, true
local dCDoor = env.traceDetailed(cell, 0, 0, 0, 1, 0)
square.door, square.closed, square.window = nil, nil, { isOpen=function() return false end, isSmashed=function() return false end, isDestroyed=function() return false end }
local dCWin = env.traceDetailed(cell, 0, 0, 0, 1, 0)
square.window = { isOpen=function() return true end }
local dOWin = env.traceDetailed(cell, 0, 0, 0, 1, 0)
square.window, square.door, square.closed = nil, true, false
local dODoor = env.traceDetailed(cell, 0, 0, 0, 1, 0)
square.door, square.closed, square.window = nil, nil, nil
assert(dWall.gain < dCDoor.gain and dCDoor.gain < dCWin.gain and dCWin.gain < dOWin.gain and dOWin.gain < dODoor.gain)
assert(dWall.muffle > dCDoor.muffle and dCDoor.muffle > dCWin.muffle and dCWin.muffle > dOWin.muffle)

-- Regression: same_room must use RoomDef:getArea() and never dot-index Vector.size on getTileList() (Kahlua2 crash in B42.23).
local fakeBld = {}
local fakeRoom = {
    getBuilding = function() return fakeBld end,
    getTileList = function() error("must not call getTileList (java.util.Vector)") end,
    getRoomDef = function() return { getArea = function() return 36 end } end,
}
local prevCellRoom = getCell
function getCell()
    return {
        getGridSquare = function()
            return {
                getRoom = function() return fakeRoom end,
                isWallTo = function() return false end,
                getDoorTo = function() return nil end,
                getWindowTo = function() return nil end,
            }
        end
    }
end
local roomSess = { device = { world = source(), player = player } }
local rGain, rMuffle, rZone = env.barriers(roomSess, 900000)
assert(rZone == "same_room" and rGain == 1 and rMuffle == 0.10)

-- Regression: open house window 1 tile beside a closed door must vent sound via diffraction,
-- while an open window belonging to a different room must NOT leak through.
local houseRoom, otherRoom = {}, {}
local function makeSq(x, y, room)
    return {
        x = x, y = y,
        getRoom = function() return room end,
        isWallTo = function(s, o) return s.x == 0 and o.x == 1 and s.y ~= 1 and s.y ~= 2 end,
        getDoorTo = function(s, o) return (s.x == 0 and o.x == 1 and s.y == 0) and true or nil end,
        isDoorBlockedTo = function() return true end,
        getWindowTo = function(s, o)
            if s.x == 0 and o.x == 1 and s.y == 1 and o.y == 1 then
                return { isOpen = function() return true end }
            end
            if s.x == 0 and o.x == 1 and s.y == 2 and o.y == 2 then
                return { isOpen = function() return true end }
            end
            return nil
        end,
    }
end
local grid = {}
for gx = -3, 4 do
    for gy = -4, 5 do
        local r = (gx <= 0) and ((gy == 2 and otherRoom) or houseRoom) or nil
        grid[gx..","..gy] = makeSq(gx, gy, r)
    end
end
function getCell() return { getGridSquare = function(_, x, y) return grid[x..","..y] end } end
local sealedWall = env.traceDetailed(getCell(), 0, -4, 0, 1, -4) -- >3 tiles from any open window
local nearOpenWin = env.traceDetailed(getCell(), 0, 0, 0, 1, 0) -- closed door, houseRoom open window at y=1
assert(sealedWall.bypass == false and sealedWall.gain < 0.45 and sealedWall.muffle > 0.60)
assert(nearOpenWin.bypass == true and nearOpenWin.gain > 0.72 and nearOpenWin.muffle < 0.30)
assert(sealedWall.gain < nearOpenWin.gain and sealedWall.muffle > nearOpenWin.muffle)
-- Room isolation: wall at y=5 belongs to houseRoom; only otherRoom (y=2) has an open window within 3 tiles.
local isoCell = {
    getGridSquare = function(_, x, y)
        return {
            x = x, y = y,
            getRoom = function() return x <= 0 and (y == 2 and otherRoom or houseRoom) or nil end,
            isWallTo = function(s, o) return s.x == 0 and o.x == 1 and s.y ~= 2 end,
            getDoorTo = function() return nil end,
            getWindowTo = function(s, o)
                if s.x == 0 and o.x == 1 and s.y == 2 and o.y == 2 then
                    return { isOpen = function() return true end }
                end
                return nil
            end,
        }
    end
}
local isolatedWin = env.traceDetailed(isoCell, 0, 4, 0, 1, 4)
assert(isolatedWin.bypass == false and isolatedWin.gain < 0.45)
getCell = prevCellRoom

-- Car window escape progression: 4-window car closed < 1 open window < door open (unmistakable jump)
local wCar = source()
local wDoor = { open=false, isOpen=function(s) return s.open end }
local wDoorPart = { getId=function() return "DoorFrontLeft" end, getDoor=function() return wDoor end, getWindow=function() return nil end, getItemType=function() return nil end }
local function wGlass()
    return {
        delta=0,
        getId=function() return "WindowFrontLeft" end,
        getDoor=function() return nil end,
        getItemType=function() return nil end,
        getWindow=function(s)
            return {
                isDestroyed=function() return false end,
                isOpenable=function() return true end,
                getOpenDelta=function() return s.delta end,
                isOpen=function() return s.delta >= 1 end,
            }
        end,
    }
end
local wParts = { wDoorPart, wGlass(), wGlass(), wGlass(), wGlass() }
wCar.getPartCount = function() return #wParts end
wCar.getPartByIndex = function(_, i) return wParts[i + 1] end
local prof69 = { seal=0.81, bleed=0.86, glass=0.72, door=0.58 }
local sClosed = RMAcoustics.seal(wCar, prof69)
wParts[2].delta = 1
local sOneWin = RMAcoustics.seal(wCar, prof69)
wDoor.open = true
local sOpenDoor = RMAcoustics.seal(wCar, prof69)
assert(sClosed > 0.75 and sOneWin < 0.40 and sOpenDoor == 0)

-- Material classification: wood vs metal vs masonry walls, window curtains (open/closed), and floor surfaces.
local function mockPropObj(props, spriteName)
    return {
        getSprite = function()
            return {
                getName = function() return spriteName end,
                getProperties = function()
                    return { get = function(_, k) return props and props[k] or nil end }
                end,
            }
        end,
    }
end
assert(env.classifyMaterial(mockPropObj({ Material = "Wood" })) == "wood")
assert(env.classifyMaterial(mockPropObj({ Material = "Metal" })) == "metal")
assert(env.classifyMaterial(mockPropObj({ Material = "Brick" })) == "masonry")
assert(env.classifyMaterial(mockPropObj({ FootstepMaterial = "Carpet" })) == "carpet")
assert(env.classifyMaterial(mockPropObj({ FootstepMaterial = "Wood" }, "floors_interior_tilesandwood_01")) == "wood")
assert(env.classifyMaterial(mockPropObj({}, "walls_garage_01_0")) == "metal")
local matCell = function(wallObj, winObj, floorObj)
    local sqA = {
        getX = function() return 0 end, getY = function() return 0 end,
        getRoom = function() return nil end,
        getFloor = function() return floorObj end,
        isWallTo = function() return wallObj ~= nil end,
        getDoorTo = function() return nil end,
        getWindowTo = function() return winObj end,
        getWall = function() return nil end,
    }
    local sqB = {
        getX = function() return 1 end, getY = function() return 0 end,
        getRoom = function() return nil end,
        getFloor = function() return floorObj end,
        isWallTo = function() return wallObj ~= nil end,
        getDoorTo = function() return nil end,
        getWindowTo = function() return winObj end,
        getWall = function(_, north) return (not north) and wallObj or nil end,
    }
    return { getGridSquare = function(_, x) return x == 0 and sqA or sqB end }
end
local tWood = env.traceDetailed(matCell(mockPropObj({ Material = "Wood" }), nil, nil), 0, 0, 0, 1, 0)
local tMetal = env.traceDetailed(matCell(mockPropObj({ Material = "Metal" }), nil, nil), 0, 0, 0, 1, 0)
local tBrick = env.traceDetailed(matCell(mockPropObj({ Material = "Brick" }), nil, nil), 0, 0, 0, 1, 0)
assert(tWood.gain > tMetal.gain and tMetal.gain > tBrick.gain)
assert(tWood.muffle < tMetal.muffle and tMetal.muffle < tBrick.muffle)
local wBare = env.traceDetailed(matCell(nil, { isOpen=function() return true end }, nil), 0, 0, 0, 1, 0)
local wCurtainOpen = env.traceDetailed(matCell(nil, { isOpen=function() return true end, HasCurtains=function() return { IsOpen=function() return true end } end }, nil), 0, 0, 0, 1, 0)
local wCurtainClosed = env.traceDetailed(matCell(nil, { isOpen=function() return true end, HasCurtains=function() return { IsOpen=function() return false end } end }, nil), 0, 0, 0, 1, 0)
local wClosedBare = env.traceDetailed(matCell(nil, { isOpen=function() return false end, isSmashed=function() return false end, isDestroyed=function() return false end }, nil), 0, 0, 0, 1, 0)
local wClosedCurtain = env.traceDetailed(matCell(nil, { isOpen=function() return false end, isSmashed=function() return false end, isDestroyed=function() return false end, HasCurtains=function() return { IsOpen=function() return false end } end }, nil), 0, 0, 0, 1, 0)
assert(wBare.gain == wCurtainOpen.gain and wCurtainClosed.gain < wBare.gain and wCurtainClosed.muffle > wBare.muffle)
assert(wClosedCurtain.gain < wClosedBare.gain and wClosedCurtain.muffle > wClosedBare.muffle)
-- Floor reflection/absorption in same_room (metal vs wood vs carpet)
local flRoom = { getBuilding=function() return fakeBld end, getRoomDef=function() return { getArea=function() return 12 end } end }
local function testFloor(matName)
    local fl = mockPropObj({ FootstepMaterial = matName })
    function getCell()
        return { getGridSquare=function() return { getRoom=function() return flRoom end, getFloor=function() return fl end, isWallTo=function() return false end, getDoorTo=function() return nil end, getWindowTo=function() return nil end } end }
    end
    return env.barriers({ device = { world = source(), player = player } }, 950000)
end
local fgMetal, fmMetal = testFloor("Metal")
local fgWood, fmWood = testFloor("Wood")
local fgCarpet, fmCarpet = testFloor("Carpet")
assert(fgMetal >= fgWood and fgWood > fgCarpet)
assert(fmMetal < fmWood and fmWood < fmCarpet)
getCell = prevCellRoom

-- Zombie damage: opt-in only, damages outer car part & world radio until shut off/broken.
local fakeZombie = { x=10.5, y=0.5, isZombie=function() return true end, isDead=function() return false end, getX=function(s) return s.x end, getY=function(s) return s.y end }
local zList = { size=function() return 1 end, get=function() return fakeZombie end }
local origGetCell = getCell
function getCell() return { getGridSquare=function() return { getMovingObjects=function() return zList end } end } end
local dmgPart = { cond=50, getCondition=function(s) return s.cond end, setCondition=function(s,v) s.cond=v end, getWindow=function() return { setIsDestroyed=function(s,b) s.broken=b end, isDestroyed=function(s) return s.broken==true end } end }
local dmgCar = source()
dmgCar.x = 10
function dmgCar:getPartById(id) if id=="WindowFrontLeft" then return dmgPart end end
local dmgMap = {}
assert(RMAcoustics.damageNearbyVehicle(dmgCar, 5000, dmgMap, "car1", 0.1) == false) -- too quiet
assert(RMAcoustics.damageNearbyVehicle(dmgCar, 5000, dmgMap, "car1", 0.8) == true)
assert(dmgPart.cond < 50)
local afterFirst = dmgPart.cond
assert(RMAcoustics.damageNearbyVehicle(dmgCar, 6000, dmgMap, "car1", 0.8) == false) -- cooldown
assert(dmgPart.cond == afterFirst)
local worldObj = source()
worldObj.x = 10
worldObj.md = {}
function worldObj:getModData() return self.md end
local wRadio = { on=true, setIsTurnedOn=function(s,b) s.on=b end }
local wItem = { md=worldObj.md, cond=10, getModData=function(s) return s.md end, setCondition=function(s,c) s.cond=c end }
local wt = 5000
for _ = 1, 20 do
    RMAcoustics.damageNearbyWorldRadio(worldObj, wItem, wRadio, wt, dmgMap, "w1", 0.9)
    wt = wt + 5000
end
assert(wRadio.on == false and worldObj.md.rmBroken == true and worldObj.md.rmDeviceHP == 0 and wItem.cond == 0)
getCell = origGetCell
-- Portable deck battery eject/insert round trip
local swapDeck = bag:AddItem("Base.RMDeck")
local sd = RM.device(player, swapDeck)
RM.initDeckBattery(sd)
sd.data.rmBattery = 0.42
assert(RM.ejectBattery(sd) and sd.data.rmHasBattery == false and not RM.deckHasPower(sd))
local batItem = bag:getFirstTypeRecurse("Base.Battery")
assert(batItem)
function batItem:getCurrentUsesFloat() return 0.9 end
assert(RM.insertBattery(sd, batItem) and math.abs(sd.data.rmBattery - 0.9) < 1e-6 and RM.deckHasPower(sd))
print("OK 3D emitter openings, house-vs-car acoustics, zombie damage opt-in, deck battery swap")
-- Test Bass -> Stereo fallback for legacy album packs missing _Bass.
local prevOnline = online
online = false
car.activeForMock = true
local prevGW2 = getWorld
function getWorld() return {getFreeEmitter=function() return car.audio end} end
option:setValue(6)
assert(RM.mode(v).suffix=="Bass")
local oldSounds = { ["RM_"..RadioMagicTracks[1].."_Stereo"]=true, ["RM_"..RadioMagicTracks[1].."_Far"]=true }
GameSounds = { isKnownSound = function(name) return oldSounds[name]==true end }
part.radio.on=true
player.car=car
local fbDisc = bag:getFirstTypeRecurse(kind) or bag:AddItem(kind)
assert(RM.insert(v, fbDisc))
assert(RM.play(v))
assert(car.audio[RM.session(v).near].name=="RM_"..RadioMagicTracks[1].."_Stereo")
assert(RM.eject(v))
GameSounds = nil
option:setValue(4)
getWorld = prevGW2
online = prevOnline
print("OK Bass -> Stereo fallback for legacy album packs")
