require "PZAPI/ModOptions"

RadioMagicModes = {
    { label = "Radio Mode", suffix = "Radio", distanceEQ = true, cabin = true },
    { label = "Warm Tape", suffix = "Tape", distanceEQ = true, cabin = true },
    { label = "Original", suffix = "Clean" },
    { label = "Stereo", suffix = "Stereo", distanceEQ = true, cabin = true }
}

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
end

-- Exact names from 42.23. Indices refer to RadioMagicModes, not menu positions.
local factory = {
    ["Base.CarLightsBulletinSheriff"] = 1,
    ["Base.CarLightsKST"] = 1,
    ["Base.CarLightsLouisvilleCounty"] = 1,
    ["Base.CarLightsMuldraughPolice"] = 1,
    ["Base.CarLightsPolice"] = 1,
    ["Base.CarLightsRanger"] = 1,
    ["Base.CarLuxury"] = 4,
    ["Base.CarNormal"] = 1,
    ["Base.CarStationWagon"] = 2,
    ["Base.CarStationWagon2"] = 2,
    ["Base.CarTaxi"] = 1,
    ["Base.CarTaxi2"] = 1,
    ["Base.ModernCar"] = 4,
    ["Base.ModernCar02"] = 4,
    ["Base.ModernCarLightsCityLouisvillePD"] = 4,
    ["Base.ModernCarLightsMeadeSheriff"] = 4,
    ["Base.ModernCarLightsWestPoint"] = 4,
    ["Base.ModernCar_Martin"] = 4,
    ["Base.OffRoad"] = 2,
    ["Base.PickUpTruck"] = 1,
    ["Base.PickUpTruckJPLandscaping"] = 1,
    ["Base.PickUpTruckLightsAirport"] = 1,
    ["Base.PickUpTruckLightsAirportSecurity"] = 1,
    ["Base.PickUpTruckLightsFire"] = 1,
    ["Base.PickUpTruckLightsFossoil"] = 1,
    ["Base.PickUpTruckLightsRanger"] = 1,
    ["Base.PickUpTruckMccoy"] = 1,
    ["Base.PickUpTruck_Camo"] = 1,
    ["Base.PickUpVan"] = 1,
    ["Base.PickUpVanBrickingIt"] = 1,
    ["Base.PickUpVanBuilder"] = 1,
    ["Base.PickUpVanCallowayLandscaping"] = 1,
    ["Base.PickUpVanHeltonMetalWorking"] = 1,
    ["Base.PickUpVanKimbleKonstruction"] = 1,
    ["Base.PickUpVanLightsCarpenter"] = 1,
    ["Base.PickUpVanLightsFire"] = 1,
    ["Base.PickUpVanLightsFossoil"] = 1,
    ["Base.PickUpVanLightsKentuckyLumber"] = 1,
    ["Base.PickUpVanLightsLouisvilleCounty"] = 1,
    ["Base.PickUpVanLightsPolice"] = 1,
    ["Base.PickUpVanLightsRanger"] = 1,
    ["Base.PickUpVanLightsStatePolice"] = 1,
    ["Base.PickUpVanMarchRidgeConstruction"] = 1,
    ["Base.PickUpVanMccoy"] = 1,
    ["Base.PickUpVanMetalworker"] = 1,
    ["Base.PickUpVanWeldingbyCamille"] = 1,
    ["Base.PickUpVanYingsWood"] = 1,
    ["Base.PickUpVan_Camo"] = 1,
    ["Base.RaceCar12"] = 4,
    ["Base.RaceCar34"] = 4,
    ["Base.RaceCar58"] = 4,
    ["Base.SUV"] = 4,
    ["Base.SmallCar"] = 1,
    ["Base.SmallCar02"] = 2,
    ["Base.SportsCar"] = 4,
    ["Base.SportsCar_ez"] = 4,
    ["Base.StepVan"] = 1,
    ["Base.StepVanAirportCatering"] = 1,
    ["Base.StepVanMail"] = 1,
    ["Base.StepVan_Blacksmith"] = 1,
    ["Base.StepVan_Butchers"] = 1,
    ["Base.StepVan_Cereal"] = 1,
    ["Base.StepVan_Citr8"] = 1,
    ["Base.StepVan_CompleteRepairShop"] = 1,
    ["Base.StepVan_Florist"] = 1,
    ["Base.StepVan_Genuine_Beer"] = 1,
    ["Base.StepVan_Glass"] = 1,
    ["Base.StepVan_Heralds"] = 1,
    ["Base.StepVan_HuangsLaundry"] = 1,
    ["Base.StepVan_Jorgensen"] = 1,
    ["Base.StepVan_LouisvilleMotorShop"] = 1,
    ["Base.StepVan_LouisvilleSWAT"] = 1,
    ["Base.StepVan_MarineBites"] = 1,
    ["Base.StepVan_Masonry"] = 1,
    ["Base.StepVan_Mechanic"] = 1,
    ["Base.StepVan_MobileLibrary"] = 1,
    ["Base.StepVan_Plonkies"] = 1,
    ["Base.StepVan_Propane"] = 1,
    ["Base.StepVan_RandisPlants"] = 1,
    ["Base.StepVan_Scarlet"] = 1,
    ["Base.StepVan_SmartKut"] = 1,
    ["Base.StepVan_SouthEasternHosp"] = 1,
    ["Base.StepVan_SouthEasternPaint"] = 1,
    ["Base.StepVan_USL"] = 1,
    ["Base.StepVan_Zippee"] = 1,
    ["Base.Van"] = 1,
    ["Base.VanAmbulance"] = 1,
    ["Base.VanBeckmans"] = 1,
    ["Base.VanBrewsterHarbin"] = 1,
    ["Base.VanBuilder"] = 1,
    ["Base.VanCarpenter"] = 1,
    ["Base.VanCoastToCoast"] = 1,
    ["Base.VanDeerValley"] = 1,
    ["Base.VanFossoil"] = 1,
    ["Base.VanGardenGods"] = 1,
    ["Base.VanGardener"] = 1,
    ["Base.VanGreenes"] = 1,
    ["Base.VanJohnMcCoy"] = 1,
    ["Base.VanJonesFabrication"] = 1,
    ["Base.VanKerrHomes"] = 1,
    ["Base.VanKnobCreekGas"] = 1,
    ["Base.VanKnoxCom"] = 1,
    ["Base.VanKorshunovs"] = 1,
    ["Base.VanLouisvilleLandscaping"] = 1,
    ["Base.VanMail"] = 1,
    ["Base.VanMccoy"] = 1,
    ["Base.VanMechanic"] = 1,
    ["Base.VanMeltingPointMetal"] = 1,
    ["Base.VanMetalheads"] = 1,
    ["Base.VanMetalworker"] = 1,
    ["Base.VanMicheles"] = 1,
    ["Base.VanMobileMechanics"] = 1,
    ["Base.VanMooreMechanics"] = 1,
    ["Base.VanOldMill"] = 1,
    ["Base.VanOvoFarm"] = 1,
    ["Base.VanPennSHam"] = 1,
    ["Base.VanPlattAuto"] = 1,
    ["Base.VanPluggedInElectrics"] = 1,
    ["Base.VanRadio"] = 2,
    ["Base.VanRadio_3N"] = 2,
    ["Base.VanRiversideFabrication"] = 1,
    ["Base.VanRosewoodworking"] = 1,
    ["Base.VanSchwabSheetMetal"] = 1,
    ["Base.VanSeats"] = 2,
    ["Base.VanSeatsAirportShuttle"] = 2,
    ["Base.VanSeats_Creature"] = 2,
    ["Base.VanSeats_LadyDelighter"] = 2,
    ["Base.VanSeats_Mural"] = 2,
    ["Base.VanSeats_Prison"] = 2,
    ["Base.VanSeats_Space"] = 2,
    ["Base.VanSeats_Trippy"] = 2,
    ["Base.VanSeats_Valkyrie"] = 2,
    ["Base.VanSpiffo"] = 1,
    ["Base.VanTreyBaines"] = 1,
    ["Base.VanUncloggers"] = 1,
    ["Base.VanUtility"] = 1,
    ["Base.VanWPCarpentry"] = 1,
    ["Base.Van_Blacksmith"] = 1,
    ["Base.Van_BugWipers"] = 1,
    ["Base.Van_Charlemange_Beer"] = 1,
    ["Base.Van_CraftSupplies"] = 1,
    ["Base.Van_Glass"] = 1,
    ["Base.Van_HeritageTailors"] = 1,
    ["Base.Van_KnoxDisti"] = 1,
    ["Base.Van_Leather"] = 1,
    ["Base.Van_LectroMax"] = 1,
    ["Base.Van_Locksmith"] = 1,
    ["Base.Van_Masonry"] = 1,
    ["Base.Van_MassGenFac"] = 1,
    ["Base.Van_Perfick_Potato"] = 1,
    ["Base.Van_Transit"] = 1,
    ["Base.Van_VoltMojo"] = 1,
}

RadioMagicOverrides = RadioMagicOverrides or {}

local function factoryMode(car)
    local script = car and car:getScript()
    local key = script and script:getFullName()
    if not key then return 1 end
    local custom = RadioMagicOverrides[key]
    for i,mode in ipairs(RadioMagicModes) do
        if mode.suffix == custom then return i end
    end
    if factory[key] then return factory[key] end
    if DAMN and DAMN.vehicleIsManaged and DAMN:vehicleIsManaged(key) then
        local year = tonumber(string.match(key, "^Base%.(%d%d)%a"))
        if year then
            if year < 30 or year >= 90 then return 4 end
            if year >= 80 then return 2 end
        end
    end
    return 1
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
    if selected == 4 then selected = factoryMode(car)
    elseif selected == 5 then selected = 4 end
    return RadioMagicModes[selected] or RadioMagicModes[1]
end
