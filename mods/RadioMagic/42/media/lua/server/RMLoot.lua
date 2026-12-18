require "Items/ProceduralDistributions"
Events.OnPreDistributionMerge.Add(function()
    for _, name in ipairs({"ElectronicStoreMusic", "CrateCompactDiscs", "BedroomSidetable", "BandPracticeInstruments"}) do
        local pool = ProceduralDistributions.list[name]
        if pool then
            local function add(item, weight)
                table.insert(pool.items, item)
                table.insert(pool.items, weight)
            end
            add("Base.RMDeck", 3)
            for _, id in ipairs(RadioMagicTracks) do
                add("Base.RMTape_" .. id, 8 / #RadioMagicTracks)
            end
        end
    end
end)
