-- Original 8-bar synth loops, stereo f32le at 48 kHz.
local songs = {
    {{45,52,60,64},{41,48,57,60},{48,55,59,64},{43,50,59,62}},
    {{38,45,53,60},{43,50,58,62},{41,48,57,64},{45,52,60,67}}
}
local which = tonumber(arg[1])
local step = which == 1 and 7500 or 9000
local function tone(note,t)
    return math.sin(2*math.pi*440*2^((note-69)/12)*t)
end
math.randomseed(41)
for k=0,127 do
    local chord = songs[which][1+math.floor(k/16)%4]
    local note = chord[({2,3,4,3,2,4,3,4})[k%8+1]]+12
    for i=0,step-1 do
        local t = i/48000
        local b = (i+k%4*step)/48000
        local bar = (i+k%16*step)/48000
        local env = math.min(1,i/150,(step-i)/450)
        local lead = env*0.16*tone(note,t)*math.exp(-17*t)
        local rhythm = 0.23*math.sin(310*b+8*(1-math.exp(-60*b)))*math.exp(-22*b)
        local noise = (math.random()-0.5)*env*math.exp(-55*t)
        rhythm = rhythm + noise*(k%8==4 and 0.46 or 0.12)
        local bass = tone(chord[1]-12,b)*0.19*math.exp(-6*b)*math.min(1,b*300,(4*step/48000-b)*300)
        local pad = math.sin(math.pi*bar*48000/(16*step))*0.065
        local x = rhythm+bass+pad*tone(chord[2],bar)
        io.write(string.pack("<ff",x+lead+pad*tone(chord[3],bar),x+lead*0.7+pad*tone(chord[4],bar)))
    end
end
