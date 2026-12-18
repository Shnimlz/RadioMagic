import java.io.ByteArrayInputStream;
import java.io.FileInputStream;
import java.nio.ByteBuffer;
import java.nio.charset.StandardCharsets;
import se.krka.kahlua.j2se.J2SEPlatform;
import se.krka.kahlua.luaj.compiler.LuaCompiler;
import se.krka.kahlua.vm.JavaFunction;
import se.krka.kahlua.vm.KahluaTable;
import se.krka.kahlua.vm.KahluaThread;
import se.krka.kahlua.vm.LuaCallFrame;
import se.krka.kahlua.vm.LuaClosure;
import zombie.core.network.ByteBufferReader;
import zombie.core.network.ByteBufferWriter;
import zombie.network.TableNetworkUtils;

class KahluaStress {
    private static void execFile(KahluaThread thread, KahluaTable env, String path) throws Exception {
        try (var stream = new FileInputStream(path)) {
            LuaClosure closure = LuaCompiler.loadis(stream, path, env);
            Object[] res = thread.pcall(closure, new Object[0]);
            if (!Boolean.TRUE.equals(res[0])) {
                throw new RuntimeException("Lua error in " + path + ": " + res[1] + "\n" + res[2]);
            }
        }
    }

    private static void execCode(KahluaThread thread, KahluaTable env, String name, String code) throws Exception {
        var stream = new ByteArrayInputStream(code.getBytes(StandardCharsets.UTF_8));
        LuaClosure closure = LuaCompiler.loadis(stream, name, env);
        Object[] res = thread.pcall(closure, new Object[0]);
        if (!Boolean.TRUE.equals(res[0])) {
            throw new RuntimeException("Lua error in " + name + ": " + res[1] + "\n" + res[2]);
        }
    }

    public static void main(String[] args) throws Exception {
        String repoDir = args.length > 0 ? args[0] : ".";

        J2SEPlatform platform = J2SEPlatform.getInstance();
        KahluaTable env = platform.newEnvironment();
        KahluaThread thread = new KahluaThread(System.out, platform, env);

        env.rawset("REPO_DIR", repoDir);

        // Expose real PZ TableNetworkUtils wire roundtrip (ByteBuffer save -> load)
        // so every attack payload goes through PZ's actual B42.23 network serializer.
        final ByteBuffer wireBuf = ByteBuffer.allocate(1024 * 1024);
        env.rawset("pzWireRoundtrip", new JavaFunction() {
            @Override
            public int call(LuaCallFrame frame, int nArgs) {
                Object arg = frame.get(0);
                if (!(arg instanceof KahluaTable inTable)) {
                    frame.push(arg);
                    return 1;
                }
                try {
                    wireBuf.clear();
                    TableNetworkUtils.save(inTable, new ByteBufferWriter(wireBuf));
                    wireBuf.flip();
                    KahluaTable outTable = platform.newTable();
                    TableNetworkUtils.load(outTable, new ByteBufferReader(wireBuf));
                    frame.push(outTable);
                    return 1;
                } catch (Exception e) {
                    throw new RuntimeException("Wire roundtrip failed: " + e.getMessage(), e);
                }
            }
        });

        // Expose System.nanoTime() for real Kahlua2 wall-clock timing
        env.rawset("nanoTime", new JavaFunction() {
            @Override
            public int call(LuaCallFrame frame, int nArgs) {
                frame.push((double) System.nanoTime());
                return 1;
            }
        });

        // Provide loadLuaFile inside Kahlua2 pointing to real files
        env.rawset("loadLuaFile", new JavaFunction() {
            @Override
            public int call(LuaCallFrame frame, int nArgs) {
                String path = (String) frame.get(0);
                try {
                    execFile(thread, env, path);
                    return 0;
                } catch (Exception e) {
                    throw new RuntimeException(e);
                }
            }
        });

        String suite = """
            local base = REPO_DIR .. "/mods/RadioMagic/42/media/lua/"
            local hooks = {}
            local clock = 1000000

            function getTimestampMs() return clock end
            function isServer() return true end
            function isClient() return false end
            SandboxVars = { RadioMagic = { ZombieAttraction = true, LowCPU = true } }
            Events = setmetatable({}, {
                __index = function(_, event)
                    return { Add = function(cb) hooks[event] = cb end }
                end
            })
            function require(name)
                if name == "RMAcoustics" and not RMAcoustics then
                    loadLuaFile(base .. "shared/RMAcoustics.lua")
                elseif name == "RMTracks" and not RadioMagicTracks then
                    loadLuaFile(base .. "shared/RMTracks.lua")
                end
            end

            loadLuaFile(base .. "shared/RMTracks.lua")
            loadLuaFile(base .. "shared/RMAlbums.lua")
            loadLuaFile(base .. "shared/RMAcoustics.lua")
            -- Register a large custom album (200 tracks) to stress track validation too
            local bigPack = {}
            for i = 1, 200 do bigPack[i] = "Heavy" .. i end
            RadioMagicRegisterAlbum("HeavyPack", bigPack)

            local noises = 0
            function addSound() noises = noises + 1 end

            local playersById = {}
            local playerList = {}
            local onlineCalls = 0
            local onlineProxy = {}
            function onlineProxy:size() return #playerList end
            function onlineProxy:get(i) return playerList[i + 1] end
            function getOnlinePlayers()
                onlineCalls = onlineCalls + 1
                return onlineProxy
            end
            function getPlayerByOnlineID(id) return playersById[id] end

            local vehicles = {}
            function getVehicleById(id) return vehicles[id] end

            local sentByCmd = { start = 0, stop = 0, alive = 0, reject = 0, idle = 0, takeover = 0 }
            local sentTotal = 0
            function sendServerCommand(to, mod, cmd, args)
                assert(mod == "RadioMagic")
                sentTotal = sentTotal + 1
                sentByCmd[cmd] = (sentByCmd[cmd] or 0) + 1
            end

            local function makeRadio(ch, vol)
                return {
                    on = true, volume = vol or 1.0, channel = ch or RMAcoustics.fmChannel, media = false,
                    getIsTurnedOn = function(self) return self.on end,
                    hasMedia = function(self) return self.media end,
                    getChannel = function(self) return self.channel end,
                    getDeviceVolume = function(self) return self.volume end,
                }
            end

            local function makeCar(id, x, radio)
                local unit = { id = id }
                local part = {
                    getInventoryItem = function() return unit end,
                    getDeviceData = function() return radio end,
                }
                local car = {
                    x = x or 0,
                    driver = nil,
                    getId = function() return id end,
                    getX = function(self) return self.x end,
                    getY = function() return 0 end,
                    getZ = function() return 0 end,
                    getSquare = function() return true end,
                    getPartCount = function() return 0 end,
                    getDriver = function(self) return self.driver end,
                    getPartById = function(_, name) if name == "Radio" then return part end end,
                }
                vehicles[id] = car
                return car, unit
            end

            local function makePlayer(id, x, car)
                local inv = { getFirstTypeRecurse = function() return true end }
                local p = {
                    id = id, x = x or 0, car = car,
                    getOnlineID = function(self) return self.id end,
                    getX = function(self) return self.x end,
                    getY = function() return 0 end,
                    getZ = function() return 0 end,
                    getVehicle = function(self) return self.car end,
                    getInventory = function() return inv end,
                    isDead = function() return false end,
                }
                playersById[id] = p
                table.insert(playerList, p)
                return p
            end

            loadLuaFile(base .. "server/RMConvoy.lua")

            local function resetCounters()
                sentTotal = 0
                for k in pairs(sentByCmd) do sentByCmd[k] = 0 end
                onlineCalls = 0
                noises = 0
            end

            local function wireCmd(cmdName, p, tbl)
                local decoded = pzWireRoundtrip(tbl)
                hooks.OnClientCommand("RadioMagic", cmdName, p, decoded)
            end

            -- World: 200 online players, 30 listeners around attackerCar, 30 convoys, 10 attackers
            local attackerCar = makeCar(1000, 0, makeRadio(RMAcoustics.fmChannel, 1.0))
            local attacker = makePlayer(1, 0, attackerCar)
            attackerCar.driver = attacker
            local passenger = makePlayer(2, 0, attackerCar)
            for i = 3, 32 do makePlayer(i, 5, nil) end

            local convoys = {}
            for i = 1, 30 do
                local cid = 2000 + i
                local c = makeCar(cid, 500 + i * 100, makeRadio(RMAcoustics.fmChannel, 1.0))
                local d = makePlayer(100 + i, 500 + i * 100, c)
                c.driver = d
                makePlayer(200 + i, 500 + i * 100 + 3, nil)
                table.insert(convoys, { driver = d, car = c, id = cid })
            end

            local attackers = {}
            for i = 1, 10 do
                local cid = 3000 + i
                local c = makeCar(cid, 6000 + i * 100, makeRadio(RMAcoustics.fmChannel, 1.0))
                local a = makePlayer(500 + i, 6000 + i * 100, c)
                c.driver = a
                makePlayer(600 + i, 6000 + i * 100 + 2, nil)
                makePlayer(620 + i, 6000 + i * 100 + 3, nil)
                table.insert(attackers, { player = a, id = cid })
            end
            while #playerList < 200 do
                makePlayer(1000 + #playerList, 15000, nil)
            end

            -- Test A: Real PZ TableNetworkUtils wire roundtrip of hostile payloads inside Kahlua2
            resetCounters()
            local hostile = {
                { "start", { vehicle = 0/0, token = 1, track = RadioMagicTracks[1] } },
                { "start", { vehicle = 1000, token = 0/0, track = RadioMagicTracks[1] } },
                { "start", { vehicle = 1e15, token = 1, track = RadioMagicTracks[1] } },
                { "start", { vehicle = 1000, token = 1e16, track = RadioMagicTracks[1] } },
                { "start", { vehicle = 1000.5, token = 1, track = RadioMagicTracks[1] } },
                { "start", { vehicle = 1000, token = 1, track = RadioMagicTracks[1], fm = "yes" } },
                { "start", { vehicle = 1000, token = 1, track = RadioMagicTracks[1], fm = true, clip = 0/0 } },
                { "start", { vehicle = 1000, token = 1, track = string.rep("A", 500) } },
                { "alive", { vehicle = 0/0, token = 1 } },
                { "stop",  { vehicle = 1000, token = 0/0 } },
            }
            for idx, item in ipairs(hostile) do
                wireCmd(item[1], attacker, item[2])
            end
            assert(sentTotal == 0, "Hostile wire payload produced outbound packets: " .. sentTotal)
            print(string.format("[Kahlua2 A] Wire-serialized hostile payloads (%d cases): sent=%d (PASS)", #hostile, sentTotal))

            -- Test B: Passenger FM hijack prevention + remote vehicle bucket isolation
            clock = clock + 10000
            hooks.OnTick()
            resetCounters()
            wireCmd("start", passenger, { vehicle = 1000, token = 555, track = RadioMagicTracks[1], fm = true })
            assert(sentByCmd.start == 0 and sentByCmd.reject == 1, "Passenger hijacked FM while driver seated!")
            -- Remote attacker targeting vehicle 1000 cannot drain driver's vehicle bucket
            for i = 1, 20 do
                wireCmd("start", attackers[1].player, { vehicle = 1000, token = 9000 + i, track = RadioMagicTracks[1], fm = true })
            end
            resetCounters()
            wireCmd("start", attacker, { vehicle = 1000, token = 557, track = RadioMagicTracks[1], fm = true })
            assert(sentByCmd.start == 31, "Driver vehicle bucket was drained by remote attacker: " .. sentByCmd.start)
            wireCmd("stop", attacker, { vehicle = 1000, token = 557 })
            -- When driver exits (driver = nil), passenger CAN start FM
            attackerCar.driver = nil
            resetCounters()
            wireCmd("start", passenger, { vehicle = 1000, token = 556, track = RadioMagicTracks[1], fm = true })
            assert(sentByCmd.start == 31, "Passenger could not start FM with empty driver seat: " .. sentByCmd.start)
            wireCmd("stop", passenger, { vehicle = 1000, token = 556 })
            attackerCar.driver = attacker
            print("[Kahlua2 B] Driver/passenger FM authority + remote bucket isolation verified (PASS)")

            -- Test C: 50,000 real wire-serialized unauth alive flood inside Kahlua2
            clock = clock + 10000
            hooks.OnTick()
            resetCounters()
            local pktAlive = pzWireRoundtrip({ vehicle = 999999, token = 12345 })
            local t0 = nanoTime()
            for i = 1, 50000 do
                hooks.OnClientCommand("RadioMagic", "alive", attacker, pktAlive)
            end
            local msC = (nanoTime() - t0) / 1e6
            assert(sentByCmd.reject <= 4 and sentTotal == sentByCmd.reject)
            print(string.format("[Kahlua2 C] 50,000 unauth alive flood: rejects=%d cpu=%.2fms", sentByCmd.reject, msC))

            -- Test D: 50,000 bogus vehicle ID start commands (ensure no vehicleState memory bloat)
            clock = clock + 10000
            hooks.OnTick()
            resetCounters()
            local tD = nanoTime()
            for i = 1, 50000 do
                hooks.OnClientCommand("RadioMagic", "start", attacker, {
                    vehicle = 9000000 + i, token = i, track = "Heavy200", fm = true
                })
            end
            local msD = (nanoTime() - tD) / 1e6
            assert(sentByCmd.reject <= 4 and sentByCmd.start == 0)
            print(string.format("[Kahlua2 D] 50,000 bogus-vehicle starts: rejects=%d cpu=%.2fms", sentByCmd.reject, msD))

            -- Test E: 50,000 auth start+stop cycling commands with 30 listeners
            clock = clock + 10000
            hooks.OnTick()
            resetCounters()
            local tE = nanoTime()
            for i = 1, 25000 do
                hooks.OnClientCommand("RadioMagic", "start", attacker, {
                    vehicle = 1000, token = i, track = "Heavy200", fm = true
                })
                hooks.OnClientCommand("RadioMagic", "stop", attacker, {
                    vehicle = 1000, token = i
                })
            end
            local msE = (nanoTime() - tE) / 1e6
            assert(onlineCalls <= 6 and sentTotal <= 380,
                string.format("Amplification leak: scans=%d sent=%d", onlineCalls, sentTotal))
            print(string.format("[Kahlua2 E] 50,000 auth start+stop (30 listeners): scans=%d total_sent=%d cpu=%.2fms",
                onlineCalls, sentTotal, msE))

            -- Test F: 10s sustained mixed high-concurrency: 200 players, 30 legit convoys + 10 attackers (100,000 flood cmds)
            clock = clock + 15000
            hooks.OnTick()
            resetCounters()
            for i, c in ipairs(convoys) do
                wireCmd("start", c.driver, { vehicle = c.id, token = 70000 + i, track = "Heavy" .. i, fm = true })
            end
            assert(sentByCmd.start == 30, "Initial 30 convoys failed: " .. sentByCmd.start)
            resetCounters()

            local expectedAlives = 0
            local tF = nanoTime()
            for sec = 1, 10 do
                clock = clock + 1000
                -- 10 attackers send 1000 commands each per second (100,000 flood cmds over 10s)
                for j = 1, 500 do
                    for _, a in ipairs(attackers) do
                        hooks.OnClientCommand("RadioMagic", "start", a.player, {
                            vehicle = a.id, token = sec * 10000 + j, track = "Heavy1", fm = true
                        })
                        hooks.OnClientCommand("RadioMagic", "stop", a.player, {
                            vehicle = a.id, token = sec * 10000 + j
                        })
                    end
                end
                -- 30 legit convoys send heartbeat every 4s (staggered)
                for i, c in ipairs(convoys) do
                    if (i + sec) % 4 == 0 then
                        wireCmd("alive", c.driver, { vehicle = c.id, token = 70000 + i })
                        expectedAlives = expectedAlives + 1
                    end
                end
                hooks.OnTick()
            end
            local msF = (nanoTime() - tF) / 1e6
            assert(sentByCmd.alive == expectedAlives,
                string.format("Legit alives dropped! expected=%d got=%d", expectedAlives, sentByCmd.alive))
            print(string.format("[Kahlua2 F] 10s mixed 200p/30convoys + 100k flood: legit_alives=%d/%d flood_starts=%d cpu=%.2fms",
                sentByCmd.alive, expectedAlives, sentByCmd.start, msF))

            -- Stop convoys cleanly
            for i, c in ipairs(convoys) do
                wireCmd("stop", c.driver, { vehicle = c.id, token = 70000 + i })
            end

            -- Test G: 5,000 transient players + bogus vehicle IDs + TTL prune under Kahlua2
            for i = 1, 5000 do
                local tp = {
                    getOnlineID = function() return 50000 + i end,
                    getVehicle = function() return nil end,
                    isDead = function() return false end,
                }
                playersById[50000 + i] = tp
                hooks.OnClientCommand("RadioMagic", "start", tp, {
                    vehicle = 8000000 + i, token = i, track = "Heavy1", fm = true
                })
                playersById[50000 + i] = nil
            end
            clock = clock + 70000
            local tTick = nanoTime()
            hooks.OnTick()
            local msTick = (nanoTime() - tTick) / 1e6
            print(string.format("[Kahlua2 G] 5,000 transient attackers + TTL prune tick: cpu=%.2fms", msTick))
            print("ALL KAHLUA2 HEAVY TESTS PASSED")
        """;

        execCode(thread, env, "KahluaStress.lua", suite);
    }
}
